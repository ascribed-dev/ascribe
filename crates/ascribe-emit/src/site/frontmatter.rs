//! A page's frontmatter in the site output (SPEC §9.4, §9.6).
//!
//! The page's own frontmatter passes through, with phrases already
//! substituted where the content model says. The one field Ascribe rewrites is
//! the reserved `available`: it is the spec as the author wrote it, which a
//! layout would have to parse, so it becomes a list of targets a layout can
//! pass straight to `<ascribe-availability scope="page">` (element contract
//! §4).
//!
//! ```yaml
//! available:
//!   - target: cloud
//!     dimension: deployment
//!     states: [ga]
//!     text: Quill Cloud (GA)
//!   - target: self-managed
//!     dimension: deployment
//!     states: [preview]
//!     versions: ['3.3']
//!     text: Self-managed (preview, 3.3+)
//! ```
//!
//! Each entry has the attributes of a `<ascribe-availability-target>` and its
//! text. `variant` passes through as written. `listing` is left out: the
//! page's record in `_ascribe/pages.json` holds it, as every output reads
//! it. So is `replaces`, a source path a layout can't use:
//! `_ascribe/versions.json` says which page replaces which, and `nav-label`:
//! `_ascribe/nav.json` has it as the page's label. So is `draft`: a page in
//! the output is published, so it's `false` wherever it's written.
//!
//! A field that sets `inline = "code"` is written as its plain text, for a
//! layout's `<title>`, search, and sorting, and its formatted form goes under
//! the reserved `formatted`, as HTML, for its heading and navigation:
//!
//! ```yaml
//! title: ascribe.toml reference
//! formatted:
//!   title: <code>ascribe.toml</code> reference
//! ```
//!
//! A page that names no type but is of one by the type's `paths` (SPEC
//! §7.2) starts with `type`, as if it named it, so the Zod schema's union
//! reads it as a page that does.
//!
//! Every page ends with the reserved `source`: its path from the content
//! root, with `/`, as `_ascribe/permalinks.json` writes it, so a layout's
//! edit link needn't take apart the path its collection loaded the page from.
//!
//! ```yaml
//! title: Install
//! source: guides/install.md
//! ```

use ascribe_core::yaml::{Mapping, Value};
use ascribe_model::{Listing, Segment, TYPE_KEY};
use ascribe_resolve::{DRAFT, NAV_LABEL, REPLACES, ResolvedPage};

use super::blocks::availability_target;
use super::element::escape;
use crate::emitter::PageContext;
use crate::error::EmitError;

/// The page's frontmatter block, `---` lines included and a blank line after.
/// Every page has one, since every page has its `source`.
pub(crate) fn render(cx: &PageContext<'_>, page: &ResolvedPage) -> Result<String, EmitError> {
    let mut map = match &page.frontmatter {
        Some(Value::Mapping(map)) => map.clone(),
        _ => Mapping::new(),
    };
    let type_key = Value::String(TYPE_KEY.to_owned());
    if !map.contains_key(&type_key)
        && let Some(ty) = cx.emit.model.type_at(page.path.as_str()).found()
        && !ty.implicit
    {
        let mut typed = Mapping::new();
        typed.insert(type_key, Value::String(ty.name.clone()));
        typed.extend(map);
        map = typed;
    }
    let key = Value::String("available".to_owned());
    match &page.availability {
        Some(availability) => {
            let targets: Vec<Value> = availability
                .spec
                .entries
                .iter()
                .map(|entry| target_value(&availability_target(cx.emit.model, entry)))
                .collect();
            map.insert(key, Value::Sequence(targets));
        }
        None => {
            map.remove(&key);
        }
    }
    map.remove(Listing::KEY);
    map.remove(REPLACES);
    map.remove(NAV_LABEL);
    map.remove(DRAFT);
    let key = Value::String("formatted".to_owned());
    map.remove(&key);
    if !page.formatted.is_empty() {
        let mut formatted = Mapping::new();
        for field in &page.formatted {
            formatted.insert(
                Value::String(field.name.clone()),
                Value::String(html(&field.segments)),
            );
        }
        map.insert(key, Value::Mapping(formatted));
    }
    map.insert(
        Value::String("source".to_owned()),
        Value::String(page.path.to_string()),
    );
    let yaml =
        ascribe_core::yaml::to_string(&Value::Mapping(map)).map_err(|e| EmitError::Render {
            page: page.path.to_string(),
            message: format!("can't write the frontmatter: {e}"),
        })?;
    Ok(format!("---\n{yaml}---\n\n"))
}

/// Splits the site output's frontmatter (`---`, YAML, `---`, a blank line)
/// from the markdown after it: the YAML, and the page's body. Text that
/// doesn't start with a block is all body.
pub fn split_frontmatter(text: &str) -> (&str, &str) {
    let Some(rest) = text.strip_prefix("---\n") else {
        return ("", text);
    };
    // The YAML serializer indents every continuation line, so a line that is
    // exactly `---` closes the block.
    let close = if rest.starts_with("---\n") {
        Some(0)
    } else {
        rest.find("\n---\n").map(|i| i + 1)
    };
    match close {
        Some(at) => (&rest[..at], rest[at + 4..].trim_start_matches('\n')),
        None => ("", text),
    }
}

/// A formatted value as HTML: its text escaped, and each code span a
/// `<code>`.
pub(crate) fn html(segments: &[Segment]) -> String {
    segments
        .iter()
        .map(|segment| match segment {
            Segment::Text(text) => escape(text),
            Segment::Code(code) => format!("<code>{}</code>", escape(code)),
        })
        .collect()
}

fn target_value(view: &super::blocks::TargetView) -> Value {
    let strings =
        |list: &[String]| Value::Sequence(list.iter().cloned().map(Value::String).collect());
    let mut map = Mapping::new();
    map.insert("target".into(), Value::String(view.target.clone()));
    map.insert("dimension".into(), Value::String(view.dimension.clone()));
    map.insert("states".into(), strings(&view.states));
    if !view.versions.is_empty() {
        map.insert("versions".into(), strings(&view.versions));
    }
    if view.planned {
        map.insert("planned".into(), Value::Bool(true));
    }
    map.insert("text".into(), Value::String(view.text.clone()));
    Value::Mapping(map)
}

#[cfg(test)]
mod tests {
    use super::split_frontmatter;

    #[test]
    fn frontmatter_is_split_from_the_body() {
        assert_eq!(
            split_frontmatter("---\ntitle: A\n---\n\n# Body\n"),
            ("title: A\n", "# Body\n")
        );
        assert_eq!(split_frontmatter("# Body\n"), ("", "# Body\n"));
        assert_eq!(split_frontmatter("---\n---\n\ntext\n"), ("", "text\n"));
    }
}
