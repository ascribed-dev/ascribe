//! Display text that both outputs share: availability lines, the label of a
//! group's arm, and inline content as plain text; and why a build leaves
//! content out, which the editor's build lens and `ascribe report` show.

use ascribe_core::Span;
use ascribe_core::availability::{AvailabilitySpec, Detail, Entry, parse_availability};
use ascribe_model::{AvailabilityMode, Build, ContentModel, VariantMode};
use ascribe_resolve::{Removal, Removed};
use ascribe_syntax::{DirectiveLine, Inline, InlineKind};

/// An availability spec as a person reads it, with the content model's
/// display labels: `Quill Cloud (GA); self-managed (preview, 3.4+)` (SPEC
/// §9.4).
///
/// Each entry is its target's label, then in parentheses its state and the
/// version where it begins (`3.4+`). A target with no state is generally
/// available (`GA`); a bare version is `GA` from that version; a history
/// lists each state and the version it begins at (`preview 3.3, GA 3.5,
/// deprecated 4.0`). A dimension name standing for all its values shows the
/// dimension's label. This is the element contract's text for each target
/// (`packages/elements/CONTRACT.md` §4).
pub fn availability_display(model: &ContentModel, spec: &AvailabilitySpec) -> String {
    spec.entries
        .iter()
        .map(|entry| availability_target_text(model, entry))
        .collect::<Vec<_>>()
        .join("; ")
}

/// Why `build` leaves `removed` out, for the author, with the content
/// model's display labels: `Shows only edition=self-hosted`, or `Scheduled
/// rollouts: available on Lantern Cloud (preview), not Self-hosted 2.5`.
pub fn removal_detail(model: &ContentModel, build: &Build, removed: &Removed) -> String {
    match &removed.cause {
        Removal::Variant { dimensions } => {
            let VariantMode::Select(selection) = &build.variants else {
                return String::new();
            };
            let shown: Vec<String> = selection
                .iter()
                .filter(|(dimension, _)| dimensions.contains(dimension))
                .map(|(dimension, values)| format!("{dimension}={}", values.join("|")))
                .collect();
            format!("Shows only {}", shown.join(", "))
        }
        Removal::Availability(spec) => {
            // The build's target as a person reads it: `Self-hosted 2.5`, or
            // for a line of a versioned build, its target at that line.
            let target = match (&build.availability, &build.versions, &build.line) {
                (AvailabilityMode::Filter { target, version }, ..) => {
                    Some((target, version.as_ref()))
                }
                (AvailabilityMode::Badge, Some(target), Some(line)) => {
                    Some((target, Some(&line.line)))
                }
                (AvailabilityMode::Badge, ..) => None,
            };
            let not = target.map_or(String::new(), |(target, version)| {
                let label = model.value_label(target).unwrap_or(target);
                match version {
                    Some(version) => format!(", not {label} {}", version.text),
                    None => format!(", not {label}"),
                }
            });
            let shown = availability_display(model, &spec.spec);
            let feature = spec
                .feature
                .as_deref()
                .and_then(|key| model.feature(key))
                .map(|f| f.name.clone());
            match feature {
                Some(name) => format!("{name}: available on {shown}{not}"),
                None => format!("Available on {shown}{not}"),
            }
        }
    }
}

/// One target of an availability spec as a person reads it: its label, and in
/// parentheses its state and version (`Self-managed (preview, 3.4+)`). The
/// text of a `<ascribe-availability-target>` (element contract §4).
///
/// A target whose last version is in a planned line (`[releases]`) reads
/// the planned label in place of that version's state, and the version
/// without `+`: `Self-managed (planned, 3.6)`, or `Self-managed (preview
/// 3.3, planned 3.6)` for a history.
pub fn availability_target_text(model: &ContentModel, entry: &Entry) -> String {
    let ga = model
        .lifecycle_state("ga")
        .map_or("GA", |s| s.label.as_str());
    let state = |name: &str| {
        model
            .lifecycle_state(name)
            .map_or(name.to_owned(), |s| s.label.clone())
    };
    let target = entry.target.text.as_str();
    let label = model
        .value_label(target)
        .or_else(|| model.dimension(target).map(|d| d.label.as_str()))
        .unwrap_or(target);
    let planned = model.planned_label.as_str();
    let detail = match &entry.detail {
        Detail::None => ga.to_owned(),
        Detail::Version(v)
        | Detail::State {
            version: Some(v), ..
        } if is_planned(model, entry) => format!("{planned}, {}", v.text),
        Detail::Version(v) => format!("{ga}, {}+", v.text),
        Detail::State {
            state: s,
            version: None,
        } => state(&s.text),
        Detail::State {
            state: s,
            version: Some(v),
        } => format!("{}, {}+", state(&s.text), v.text),
        Detail::History(steps) => {
            let last = steps.len().saturating_sub(1);
            let planned_last = is_planned(model, entry);
            steps
                .iter()
                .enumerate()
                .map(|(i, step)| {
                    let shown = if i == last && planned_last {
                        planned.to_owned()
                    } else {
                        state(&step.state.text)
                    };
                    format!("{shown} {}", step.version.text)
                })
                .collect::<Vec<_>>()
                .join(", ")
        }
    };
    format!("{label} ({detail})")
}

/// Whether an entry is planned: its target lists its lines in
/// `[releases]`, and the last version it names is in a planned line.
pub fn is_planned(model: &ContentModel, entry: &Entry) -> bool {
    let last = match &entry.detail {
        Detail::Version(v)
        | Detail::State {
            version: Some(v), ..
        } => v,
        Detail::History(steps) => match steps.last() {
            Some(step) => &step.version,
            None => return false,
        },
        Detail::None | Detail::State { version: None, .. } => return false,
    };
    model
        .releases_of(&entry.target.text)
        .is_some_and(|r| r.is_planned(last))
}

/// [`availability_display`] for a spec written as text, such as an
/// annotation's or one written in a page, with `planned` read as the line
/// it names. `None` when the text isn't a valid spec.
pub fn availability_display_of_text(model: &ContentModel, text: &str) -> Option<String> {
    let spec = parse_availability(text, 0).ok()?;
    Some(availability_display(
        model,
        &model.resolve_planned(&spec).spec,
    ))
}

/// The label of a dimensional arm, from the display labels of the values its
/// attributes name (SPEC §9.4): the labels of one attribute's values are
/// joined with ` / `, and several attributes with `, `. `None` for an arm
/// with no attributes (a labeled arm's label is its title).
pub fn dimensional_label(model: &ContentModel, opener: &DirectiveLine) -> Option<String> {
    let block = opener.attributes.as_ref()?;
    let parts: Vec<String> = block
        .attributes
        .iter()
        .filter_map(|a| a.value.as_ref())
        .map(|value| {
            value
                .members()
                .into_iter()
                .map(|v| model.value_label(v).unwrap_or(v).to_owned())
                .collect::<Vec<_>>()
                .join(" / ")
        })
        .collect();
    (!parts.is_empty()).then(|| parts.join(", "))
}

/// Inline content as plain text: the text of everything, with no markup.
/// A soft break is a space.
pub fn plain_text(inlines: &[Inline]) -> String {
    let mut out = String::new();
    push_plain(inlines, &mut out);
    out
}

fn push_plain(inlines: &[Inline], out: &mut String) {
    for inline in inlines {
        match &inline.kind {
            InlineKind::Text(t) | InlineKind::Code(t) => out.push_str(t),
            InlineKind::SoftBreak | InlineKind::HardBreak => out.push(' '),
            InlineKind::Html(_) => {}
            InlineKind::Emphasis(c) | InlineKind::Strong(c) => push_plain(c, out),
            InlineKind::Link(l) => push_plain(&l.children, out),
            InlineKind::Image(i) => push_plain(&i.children, out),
            InlineKind::Phrase(p) => {
                out.push('{');
                out.push_str(&p.key);
                out.push('}');
            }
        }
    }
}

/// The values of an attribute block, as `(key, values)` pairs in source order:
/// a token or quoted string has one value, a set several, and a bare key none.
pub fn attribute_values(
    block: Option<&ascribe_core::AttributeBlock>,
) -> Vec<(String, Vec<String>)> {
    block
        .map(|b| {
            b.attributes
                .iter()
                .map(|a| {
                    let values = a
                        .value
                        .as_ref()
                        .map(|v| v.members().into_iter().map(str::to_owned).collect())
                        .unwrap_or_default();
                    (a.key.clone(), values)
                })
                .collect()
        })
        .unwrap_or_default()
}

/// What an operation's link says, in every output (SPEC §4.13): its method
/// in capitals and its path, then `: ` and its summary when it has one, on
/// one line: a summary's line breaks are spaces.
pub(crate) fn operation_text(operation: &ascribe_resolve::EmbeddedOperation) -> String {
    let head = format!("{} {}", operation.method.to_uppercase(), operation.path);
    let summary = operation
        .summary
        .as_deref()
        .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
        .unwrap_or_default();
    if summary.is_empty() {
        head
    } else {
        format!("{head}: {summary}")
    }
}

/// What a link to a file through a source shows in every output (SPEC
/// §5.2): its text, then the file's path as code in parentheses, or the path
/// alone when the link has no text. No output links to the file.
pub(crate) fn sourced_inlines(children: &[Inline], span: Span, path: &str) -> Vec<Inline> {
    let code = Inline {
        span,
        kind: InlineKind::Code(path.to_owned()),
    };
    if children.is_empty() {
        return vec![code];
    }
    let text = |t: &str| Inline {
        span,
        kind: InlineKind::Text(t.to_owned()),
    };
    let mut out = children.to_vec();
    out.extend([text(" ("), code, text(")")]);
    out
}
