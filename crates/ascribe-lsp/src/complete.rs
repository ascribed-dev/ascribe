//! Completion (SPEC §10), from the cursor's context.
//!
//! The context comes from the text of the line up to the cursor: a file being
//! typed rarely parses into the construct the author is in the middle of, and
//! an unclosed `{` or `](` is exactly what the line holds. What each context
//! completes comes from the content model and the project index; the targets
//! of includes and links are read with `ascribe_resolve::references`, the one
//! implementation of the reference rules.
//!
//! Long lists (every page and heading of a large project) are searched by what
//! was typed, ranked, and cut at [`LIMIT`], with the list marked incomplete so
//! the client asks again as the author types.

use ascribe_core::intended::Place;
use ascribe_core::schema::{AttributeSchema, AttributeType, Attributes, Origin, SetMember};
use ascribe_core::{LineIndex, RelPath, percent_decode};
use ascribe_model::Listing;
use ascribe_resolve::fs::FileSystem;
use ascribe_resolve::openapi::Operation;
use ascribe_resolve::references::{declared_spec, include_target, reference_target};
use ascribe_resolve::{
    FileIndex, RefKind, SourcedFile, Target, Usable, UseKind, markdown_file, source_paths,
    sourced_file,
};
use ascribe_syntax::{Block, BlockKind, CodeBlock, Inline, InlineKind};
use lsp_types::{
    CompletionItem, CompletionItemKind, CompletionItemLabelDetails, CompletionItemTag,
    CompletionList, CompletionResponse, CompletionTextEdit, Documentation, MarkupContent,
    MarkupKind, Position, Range, TextEdit,
};

use crate::hover::{attribute_line, describe_directive, type_name};
use crate::nav::{
    Ctx, encode_destination, line_prefix, link_headings, named_headings, relative_path,
};

/// The most items a search returns.
pub(crate) const LIMIT: usize = 100;

/// The completions at a position of the requested file.
pub(crate) fn complete(ctx: &Ctx, position: Position) -> Option<CompletionResponse> {
    let file = ctx.file()?;
    let index = LineIndex::new(&file.source);
    let offset = ctx.encoding.offset_lenient(&index, &file.source, position);
    let source: &str = &file.source;
    let prefix = line_prefix(source, offset);
    let cx = Cx {
        ctx,
        file,
        index: &index,
        offset,
        position,
    };

    if let Some(frontmatter) = &file.document.frontmatter
        && frontmatter.content.start() <= offset
        && offset <= frontmatter.content.end()
    {
        if let Some(value) = prefix.strip_prefix("listing:") {
            let typed = value.trim_start().trim_start_matches(['"', '\'']);
            return Some(list(cx.listing(typed), false));
        }
        if let Some(value) = prefix.strip_prefix("type:") {
            let typed = value.trim_start().trim_start_matches(['"', '\'']);
            return Some(list(cx.page_types(typed), false));
        }
        let value = prefix.strip_prefix("available:")?;
        let typed = value.trim_start().trim_start_matches(['"', '\'']);
        return Some(list(cx.availability(typed), false));
    }

    let code = code_block_at(&file.document.blocks, offset);
    if let Some(code) = code
        && code.phrases.is_none()
    {
        return None;
    }
    let rest = strip_container(prefix);
    if code.is_none() && rest.starts_with('@') {
        return cx.directive_line(&rest[1..]);
    }
    cx.prose(rest, code.is_none())
}

fn list(items: Vec<CompletionItem>, incomplete: bool) -> CompletionResponse {
    CompletionResponse::List(CompletionList {
        is_incomplete: incomplete,
        items,
    })
}

struct Cx<'a> {
    ctx: &'a Ctx,
    file: &'a FileIndex,
    index: &'a LineIndex,
    offset: usize,
    position: Position,
}

impl Cx<'_> {
    /// The range from `typed` bytes before the cursor to the cursor.
    fn back(&self, typed: usize) -> Range {
        let start = self
            .ctx
            .encoding
            .position(self.index, self.offset - typed)
            .unwrap_or(self.position);
        Range {
            start,
            end: self.position,
        }
    }

    fn item(
        &self,
        label: &str,
        kind: CompletionItemKind,
        typed: usize,
        insert: &str,
    ) -> CompletionItem {
        CompletionItem {
            label: label.to_owned(),
            kind: Some(kind),
            text_edit: Some(CompletionTextEdit::Edit(TextEdit {
                range: self.back(typed),
                new_text: insert.to_owned(),
            })),
            ..CompletionItem::default()
        }
    }

    /// The values of a page's `listing`, from open to closed, after
    /// `listing:` with `typed` typed. A value looser than the rule of
    /// `[listing]` the page is under isn't offered.
    fn listing(&self, typed: &str) -> Vec<CompletionItem> {
        let floor = self
            .ctx
            .model
            .listing_rule(self.ctx.path.as_str(), self.ctx.page_type_name())
            .map(|rule| rule.listing)
            .unwrap_or_default();
        Listing::ALL
            .into_iter()
            .filter(|l| *l >= floor && l.name().starts_with(typed))
            .enumerate()
            .map(|(n, l)| {
                let mut item = self.item(l.name(), CompletionItemKind::ENUM_MEMBER, typed.len(), l.name());
                item.sort_text = Some(n.to_string());
                item.documentation = Some(markdown(
                    match l {
                        Listing::Listed => "Listed by search engines, and offered to agents in `llms.txt`.",
                        Listing::Unquoted => "Listed, and asks not to be quoted (`nosnippet`).",
                        Listing::Unlisted => "Asks not to be listed (`noindex`), and is out of the sitemap and `llms.txt`.",
                    }
                    .to_owned(),
                ));
                item
            })
            .collect()
    }

    /// The content types a page's `type` can name, after `type:` with
    /// `typed` typed, in declaration order, each with its `purpose`. None in
    /// a project that declares no types, or in a fragment.
    fn page_types(&self, typed: &str) -> Vec<CompletionItem> {
        let model = &self.ctx.model;
        if !model.declares_types() || model.is_fragment(self.ctx.path.as_str()) {
            return Vec::new();
        }
        model
            .types
            .iter()
            .filter(|t| t.name.starts_with(typed))
            .enumerate()
            .map(|(n, t)| {
                let mut item = self.item(
                    &t.name,
                    CompletionItemKind::ENUM_MEMBER,
                    typed.len(),
                    &t.name,
                );
                item.sort_text = Some(format!("{n:04}"));
                item.documentation = t.purpose.clone().map(markdown);
                item
            })
            .collect()
    }

    // -- Directive lines ------------------------------------------------------

    /// The line is `@…`, and `after_at` is what follows the `@` up to the cursor.
    fn directive_line(&self, after_at: &str) -> Option<CompletionResponse> {
        let name_len = after_at
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
            .unwrap_or(after_at.len());
        if name_len == after_at.len() {
            return Some(list(self.directive_names(after_at), false));
        }
        let name = &after_at[..name_len];
        let tail = &after_at[name_len..];
        match scan_head(tail) {
            Head::Attributes(inner) => {
                let schemas = self.ctx.model.directive_schemas();
                let schema = schemas.iter().find(|s| s.name == name)?;
                let items = match &schema.attributes {
                    // `check` takes the name of a check whose problems may be
                    // acknowledged above a block (SPEC §4.9), which isn't
                    // an attribute type: offered as if it were an enum.
                    Attributes::Declared(keys) if name == "intended" => {
                        let keys: Vec<AttributeSchema> = keys
                            .iter()
                            .cloned()
                            .map(|mut k| {
                                if k.key == "check" {
                                    k.ty = AttributeType::Enum(acknowledgeable(Place::Block));
                                }
                                k
                            })
                            .collect();
                        self.attributes(Some(&keys), inner)
                    }
                    Attributes::Declared(keys) => self.attributes(Some(keys), inner),
                    Attributes::Dimensions => self.attributes(None, inner),
                };
                Some(list(items, false))
            }
            Head::Primary(primary) => match name {
                "include" => Some(self.include(primary)),
                "operation" => Some(self.operation(primary)),
                "available" => Some(list(self.availability(primary), false)),
                _ => {
                    let schemas = self.ctx.model.directive_schemas();
                    let schema = schemas.iter().find(|s| s.name == name)?;
                    match schema.primary {
                        ascribe_core::schema::Primary::Text { .. } => self.prose(primary, true),
                        _ => None,
                    }
                }
            },
            Head::None => None,
        }
    }

    fn directive_names(&self, typed: &str) -> Vec<CompletionItem> {
        let mut items = Vec::new();
        let term = self.offers_term(typed);
        for (i, schema) in self.ctx.model.directive_schemas().iter().enumerate() {
            if schema.name == "term" && !term {
                continue;
            }
            let widget = matches!(schema.origin, Origin::Widget);
            let mut item = self.item(
                &schema.name,
                if widget {
                    CompletionItemKind::CLASS
                } else {
                    CompletionItemKind::KEYWORD
                },
                typed.len(),
                &schema.name,
            );
            item.detail = Some(
                schema
                    .description
                    .clone()
                    .unwrap_or_else(|| "Project widget".to_owned()),
            );
            item.documentation = Some(markdown(describe_directive(schema)));
            item.sort_text = Some(format!("{:03}", i));
            items.push(item);
        }
        let mut end = self.item("end", CompletionItemKind::KEYWORD, typed.len(), "end");
        end.detail = Some("Close a container.".to_owned());
        end.sort_text = Some("999".to_owned());
        items.push(end);
        items
    }

    /// Whether `@term` is offered on the line, `@` and `typed` so far: at the
    /// top of a section whose heading isn't a term yet, under the heading
    /// and the directives that bind it, on a glossary page or a fragment one
    /// includes (SPEC §5.4).
    fn offers_term(&self, typed: &str) -> bool {
        let source: &str = &self.file.source;
        let line_start = self.offset - typed.len() - 1;
        if source
            .get(line_start..self.offset)
            .is_none_or(|l| !l.starts_with('@'))
            || line_prefix(source, self.offset).len() != typed.len() + 1
        {
            return false;
        }
        let Some(heading) = self
            .file
            .headings
            .iter()
            .filter(|h| h.span.end() <= line_start)
            .max_by_key(|h| h.span.end())
        else {
            return false;
        };
        if heading
            .term
            .as_ref()
            .is_some_and(|t| t.span.start() != line_start)
        {
            return false;
        }
        // The lines between the heading and this one, each a directive.
        let between = source.get(heading.span.end()..line_start).unwrap_or("@");
        let between = between
            .strip_prefix("\r\n")
            .or_else(|| between.strip_prefix('\n'))
            .unwrap_or(between);
        let under_heading = (between.is_empty() || between.ends_with('\n'))
            && between
                .split_inclusive('\n')
                .all(|line| line.starts_with('@'));
        under_heading && self.on_glossary_page()
    }

    /// Whether the file is a page `[glossary] pages` lists, or a fragment
    /// one of them includes.
    fn on_glossary_page(&self) -> bool {
        let pages: Vec<RelPath> = self
            .ctx
            .model
            .glossary
            .pages
            .iter()
            .filter_map(|p| RelPath::parse(&p.path).ok())
            .collect();
        if pages.contains(&self.ctx.path) {
            return true;
        }
        self.ctx.model.is_fragment(self.ctx.path.as_str())
            && self
                .ctx
                .snapshot
                .uses(&Usable::File(self.ctx.path.clone()))
                .iter()
                .any(|u| u.kind == UseKind::Include && pages.contains(&u.file))
    }

    // -- Attribute blocks -----------------------------------------------------

    /// Keys or values in `{…}`. `keys` is a schema's declared attributes;
    /// `None` is `@variant`, whose keys are the model's dimensions.
    fn attributes(&self, keys: Option<&[AttributeSchema]>, inner: &str) -> Vec<CompletionItem> {
        let model = &self.ctx.model;
        let (used, current) = split_pairs(inner);
        let Some(current) = current else {
            return Vec::new();
        };
        let Some((key, value)) = current.split_once('=') else {
            // A key.
            let typed = current.trim_start();
            let mut items = Vec::new();
            match keys {
                Some(keys) => {
                    for (i, k) in keys.iter().enumerate() {
                        if used.iter().any(|u| u == &k.key) {
                            continue;
                        }
                        let mut item = self.item(
                            &k.key,
                            CompletionItemKind::PROPERTY,
                            typed.len(),
                            &format!("{}=", k.key),
                        );
                        item.detail = Some(type_name(&k.ty));
                        item.documentation = Some(markdown(attribute_line(k)));
                        item.sort_text = Some(format!("{i:03}"));
                        items.push(item);
                    }
                }
                None => {
                    for (i, d) in model.dimensions.iter().enumerate() {
                        if used.iter().any(|u| u == &d.name) {
                            continue;
                        }
                        let mut item = self.item(
                            &d.name,
                            CompletionItemKind::PROPERTY,
                            typed.len(),
                            &format!("{}=", d.name),
                        );
                        item.detail = Some(d.label.clone());
                        item.sort_text = Some(format!("{i:03}"));
                        items.push(item);
                    }
                }
            }
            return items;
        };
        // A value, or a member of a value set.
        let key = key.trim();
        let value = value.trim_start();
        if value.matches('"').count() % 2 == 1 {
            return Vec::new();
        }
        let (chosen, typed) = match value.rsplit_once('|') {
            Some((before, after)) => (
                before.split('|').map(str::trim).collect::<Vec<_>>(),
                after.trim_start(),
            ),
            None => (Vec::new(), value),
        };
        let is_set = value.contains('|');
        let choices: Vec<(String, Option<String>)> = match keys {
            None => model.dimension_values(key).map_or(Vec::new(), |values| {
                values
                    .iter()
                    .map(|v| (v.value.clone(), Some(v.label.clone())))
                    .collect()
            }),
            Some(keys) => match keys.iter().find(|k| k.key == key).map(|k| &k.ty) {
                Some(AttributeType::Boolean) if !is_set => {
                    vec![("true".to_owned(), None), ("false".to_owned(), None)]
                }
                Some(AttributeType::Enum(values)) if !is_set => {
                    values.iter().map(|v| (v.clone(), None)).collect()
                }
                Some(AttributeType::Set(SetMember::Enum(values))) => {
                    values.iter().map(|v| (v.clone(), None)).collect()
                }
                Some(AttributeType::NoteType) if !is_set => model
                    .notes
                    .iter()
                    .map(|n| (n.name.clone(), Some(n.label.clone())))
                    .collect(),
                _ => Vec::new(),
            },
        };
        choices
            .into_iter()
            .enumerate()
            .filter(|(_, (value, _))| !chosen.contains(&value.as_str()))
            .map(|(i, (value, label))| {
                let mut item =
                    self.item(&value, CompletionItemKind::ENUM_MEMBER, typed.len(), &value);
                item.detail = label;
                item.sort_text = Some(format!("{i:03}"));
                item
            })
            .collect()
    }

    // -- Availability ---------------------------------------------------------

    /// Targets, dimension names, lifecycle states, and feature keys, by where
    /// in the spec the cursor is. `typed` is the spec so far.
    fn availability(&self, typed: &str) -> Vec<CompletionItem> {
        let model = &self.ctx.model;
        let depth = typed.matches('(').count() as i64 - typed.matches(')').count() as i64;
        let entry_start = if depth > 0 {
            // A history: the states inside the parentheses.
            typed.rfind(['(', ',']).map_or(0, |i| i + 1)
        } else {
            typed.rfind(',').map_or(0, |i| i + 1)
        };
        let entry = &typed[entry_start..];
        let ends_blank = entry.ends_with(char::is_whitespace);
        let words: Vec<&str> = entry.split_whitespace().collect();
        let (complete, word) = if ends_blank || words.is_empty() {
            (words.len(), "")
        } else {
            (words.len() - 1, words[words.len() - 1])
        };
        let mut items = Vec::new();
        let states = |items: &mut Vec<CompletionItem>| {
            for (i, s) in model.lifecycle.iter().enumerate() {
                let mut item = self.item(
                    &s.name,
                    CompletionItemKind::ENUM_MEMBER,
                    word.len(),
                    &s.name,
                );
                item.detail = Some(s.label.clone());
                item.sort_text = Some(format!("{i:03}"));
                items.push(item);
            }
        };
        // `planned`, where a version goes, for a target whose one planned
        // line it names (SPEC §4.4).
        let planned = |items: &mut Vec<CompletionItem>, target: &str| {
            if let Some(line) = model.planned_line(target) {
                let mut item = self.item(
                    ascribe_core::availability::PLANNED,
                    CompletionItemKind::KEYWORD,
                    word.len(),
                    ascribe_core::availability::PLANNED,
                );
                item.detail = Some(format!("The planned line, {}", line.text));
                item.sort_text = Some("!planned".to_owned());
                items.push(item);
            }
        };
        if depth > 0 {
            match complete {
                0 => states(&mut items),
                1 if !word.starts_with(|c: char| c.is_ascii_digit()) => {
                    // The target is the word before the history's `(`.
                    let before = typed.rfind('(').map_or("", |i| &typed[..i]);
                    let entry = &before[before.rfind(',').map_or(0, |i| i + 1)..];
                    if let Some(target) = entry.split_whitespace().next() {
                        planned(&mut items, target);
                    }
                }
                _ => {}
            }
            return items;
        }
        match complete {
            0 => {
                let first_entry = !typed.contains(',');
                for d in &model.dimensions {
                    let mut item =
                        self.item(&d.name, CompletionItemKind::MODULE, word.len(), &d.name);
                    item.detail = Some(format!("{}: every value", d.label));
                    item.sort_text = Some(format!("1{}", d.name));
                    items.push(item);
                    for v in &d.values {
                        let mut item = self.item(
                            &v.value,
                            CompletionItemKind::ENUM_MEMBER,
                            word.len(),
                            &v.value,
                        );
                        item.detail = Some(if v.versionless {
                            v.label.clone()
                        } else {
                            format!("{} (versioned)", v.label)
                        });
                        item.sort_text = Some(format!("0{}", v.value));
                        items.push(item);
                    }
                }
                if first_entry {
                    for f in &model.features {
                        let mut item =
                            self.item(&f.key, CompletionItemKind::CONSTANT, word.len(), &f.key);
                        item.detail = Some(format!("Feature: {}", f.name));
                        item.documentation = Some(markdown(format!(
                            "Available: {}",
                            ascribe_emit::labels::availability_display(model, &f.available)
                        )));
                        item.sort_text = Some(format!("2{}", f.key));
                        items.push(item);
                    }
                }
            }
            1 if !word.starts_with(|c: char| c.is_ascii_digit())
                && words.first().is_some_and(|t| model.is_target(t)) =>
            {
                planned(&mut items, words[0]);
                states(&mut items);
            }
            2 if !word.starts_with(|c: char| c.is_ascii_digit())
                && model.lifecycle_state(words[1]).is_some() =>
            {
                planned(&mut items, words[0]);
            }
            _ => {}
        }
        items
    }

    // -- Phrases, links --------------------------------------------------------

    /// Prose: `{` starts a phrase (or an image's attribute block), `](` a link
    /// destination. `text` is the line up to the cursor.
    fn prose(&self, text: &str, allow_links: bool) -> Option<CompletionResponse> {
        if code_span_at(&self.file.document.blocks, self.offset) || code_span_open(text) {
            return None;
        }
        let brace = text.rfind('{').filter(|&i| !text[i..].contains('}'));
        let link = if allow_links {
            link_destination(text)
        } else {
            None
        };
        match (brace, link) {
            (Some(b), Some((l, _))) if b > l => Some(self.brace(text, b)?),
            (Some(b), None) => Some(self.brace(text, b)?),
            (_, Some((_, dest))) => Some(self.link(dest)),
            (None, None) => None,
        }
    }

    fn brace(&self, text: &str, at: usize) -> Option<CompletionResponse> {
        let inner = &text[at + 1..];
        if is_image_before(&text[..at]) {
            return Some(list(
                self.attributes(Some(&self.ctx.model.image_attributes), inner),
                false,
            ));
        }
        if !inner
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return None;
        }
        let close = !self.file.source[self.offset..].starts_with('}');
        let items = self
            .ctx
            .model
            .phrases
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let insert = if close {
                    format!("{}}}", p.key)
                } else {
                    p.key.clone()
                };
                let mut item =
                    self.item(&p.key, CompletionItemKind::CONSTANT, inner.len(), &insert);
                item.detail = Some(p.value.clone());
                item.documentation = Some(markdown(format!("**{{{}}}**\n\n{}", p.key, p.value)));
                item.sort_text = Some(format!("{i:03}"));
                item
            })
            .collect();
        Some(list(items, false))
    }

    /// A link destination typed so far (`dest` is what follows the `(`).
    fn link(&self, dest: &str) -> CompletionResponse {
        let angle = dest.starts_with('<');
        let raw = dest.strip_prefix('<').unwrap_or(dest);
        if raw.contains('"') {
            return list(Vec::new(), false);
        }
        // A file through a source (SPEC §5.2): its files, then its headings.
        if let Some((name, rest)) = raw.split_once(':')
            && self.ctx.model.source(name).is_some()
        {
            let (items, incomplete) = self.sourced(name, rest);
            return list(items, incomplete);
        }
        if let Some((path_part, id)) = raw.split_once('#') {
            let target = match reference_target(
                RefKind::Link,
                path_part,
                &[],
                &self.ctx.path,
                &self.ctx.model,
            ) {
                Target::Local(local) => local.path,
                Target::External | Target::Sourced(_) => None,
            };
            if let Some(api) = target
                .as_ref()
                .and_then(|path| declared_spec(&self.ctx.model, self.ctx.snapshot.layout(), path))
            {
                let (items, incomplete) = self.operations_of(&api.name, id, angle);
                return list(items, incomplete);
            }
            let (items, incomplete) = self.headings_of(target.as_ref(), id, false, angle);
            return list(items, incomplete);
        }
        self.search(&percent_decode(raw), raw.len(), angle)
    }

    /// The primary of an `@operation` (SPEC §4.13): after a declared spec's
    /// `#`, its operations, as a link's destination offers them.
    fn operation(&self, typed: &str) -> CompletionResponse {
        let Some((path_part, id)) = typed.split_once('#') else {
            return list(Vec::new(), false);
        };
        let api = match reference_target(
            RefKind::Link,
            path_part,
            &[],
            &self.ctx.path,
            &self.ctx.model,
        ) {
            Target::Local(local) => local.path.and_then(|path| {
                declared_spec(&self.ctx.model, self.ctx.snapshot.layout(), &path)
                    .map(|api| api.name.clone())
            }),
            Target::External | Target::Sourced(_) => None,
        };
        let Some(api) = api else {
            return list(Vec::new(), false);
        };
        let (items, incomplete) = self.operations_of(&api, id, false);
        list(items, incomplete)
    }

    /// The headings of a file, by the id being typed: for `file.md#…` and
    /// `@include: file.md#…`. A link names a page's ids, its fragments'
    /// included (SPEC §4.2); it can't name a fragment's ids, except the
    /// fragment's own. An include names the file's own.
    fn headings_of(
        &self,
        target: Option<&RelPath>,
        typed: &str,
        include: bool,
        raw: bool,
    ) -> (Vec<CompletionItem>, bool) {
        let Some(target) = target else {
            return (Vec::new(), false);
        };
        let Some(file) = self.ctx.snapshot.file(target) else {
            return (Vec::new(), false);
        };
        if !include && *target != self.ctx.path && self.ctx.model.is_fragment(target.as_str()) {
            return (Vec::new(), false);
        }
        let wanted = percent_decode(typed).to_lowercase();
        let snapshot = &self.ctx.snapshot;
        let headings = if include {
            named_headings(&file.headings)
        } else {
            link_headings(snapshot, file)
        };
        let mut matches: Vec<_> = headings
            .into_iter()
            .filter(|h| {
                wanted.is_empty()
                    || h.source_id.to_lowercase().contains(&wanted)
                    || h.text.to_lowercase().contains(&wanted)
            })
            .take(LIMIT + 1)
            .collect();
        let incomplete = matches.len() > LIMIT;
        matches.truncate(LIMIT);
        let items = matches
            .into_iter()
            .enumerate()
            .map(|(i, h)| {
                let insert = if raw {
                    h.source_id.clone()
                } else {
                    encode_destination(&h.source_id)
                };
                let mut item =
                    self.item(&h.text, CompletionItemKind::REFERENCE, typed.len(), &insert);
                item.detail = Some(format!("#{}", h.source_id));
                item.filter_text = Some(format!("{} {}", h.text, h.source_id));
                item.sort_text = Some(format!("{i:03}"));
                item
            })
            .collect();
        (items, incomplete)
    }

    /// After `<source>:` in a link: the files the source makes readable,
    /// by the path typed so far, and after the `#` of a Markdown file, its
    /// headings' ids. A source in another repository offers nothing, since a
    /// link can't name a file through one.
    fn sourced(&self, source: &str, typed: &str) -> (Vec<CompletionItem>, bool) {
        let fs: &dyn FileSystem = &*self.ctx.fs;
        let model = &self.ctx.model;
        if let Some((path, id)) = typed.split_once('#') {
            let SourcedFile::Found(at) = sourced_file(source, &percent_decode(path), model, fs)
            else {
                return (Vec::new(), false);
            };
            let Some(file) = markdown_file(&at, model, fs) else {
                return (Vec::new(), false);
            };
            let wanted = percent_decode(id).to_lowercase();
            let mut matches: Vec<(String, String)> = file
                .headings
                .into_iter()
                .map(|h| (h.id, h.text))
                .filter(|(id, text)| {
                    wanted.is_empty()
                        || id.to_lowercase().contains(&wanted)
                        || text.to_lowercase().contains(&wanted)
                })
                .take(LIMIT + 1)
                .collect();
            let incomplete = matches.len() > LIMIT;
            matches.truncate(LIMIT);
            let items = matches
                .into_iter()
                .enumerate()
                .map(|(i, (id, text))| {
                    let label = if text.is_empty() { id.clone() } else { text };
                    let mut item = self.item(
                        &label,
                        CompletionItemKind::REFERENCE,
                        id_typed_len(typed),
                        &encode_destination(&id),
                    );
                    item.detail = Some(format!("#{id}"));
                    item.filter_text = Some(format!("{label} {id}"));
                    item.sort_text = Some(format!("{i:03}"));
                    item
                })
                .collect();
            return (items, incomplete);
        }
        let wanted = percent_decode(typed).to_lowercase();
        let mut paths: Vec<String> = source_paths(source, model, fs)
            .into_iter()
            .filter(|p| wanted.is_empty() || p.to_lowercase().contains(&wanted))
            .collect();
        paths.sort();
        let incomplete = paths.len() > LIMIT;
        paths.truncate(LIMIT);
        let items = paths
            .into_iter()
            .enumerate()
            .map(|(i, path)| {
                let mut item = self.item(
                    &path,
                    CompletionItemKind::FILE,
                    typed.len(),
                    &encode_destination(&path),
                );
                item.detail = Some(format!("{source}:{path}"));
                item.sort_text = Some(format!("{i:03}"));
                item
            })
            .collect();
        (items, incomplete)
    }

    /// The operations of a declared API's spec, for `openapi.yaml#…`: each
    /// by its id, or its method and path when it has none, matched on
    /// either, on its method and path, and on its summary.
    fn operations_of(&self, api: &str, typed: &str, raw: bool) -> (Vec<CompletionItem>, bool) {
        let Some(spec) = self.ctx.snapshot.project().apis().spec(api) else {
            return (Vec::new(), false);
        };
        let wanted = percent_decode(typed).to_lowercase();
        let mut matches: Vec<_> = spec
            .operations
            .iter()
            .filter(|o| wanted.is_empty() || operation_words(o).to_lowercase().contains(&wanted))
            .take(LIMIT + 1)
            .collect();
        let incomplete = matches.len() > LIMIT;
        matches.truncate(LIMIT);
        let items = matches
            .into_iter()
            .enumerate()
            .map(|(i, o)| {
                let name = o
                    .operation_id
                    .clone()
                    .unwrap_or_else(|| o.method_and_path());
                let insert = if raw {
                    name.clone()
                } else {
                    encode_destination(&name)
                };
                let mut item = self.item(&name, CompletionItemKind::METHOD, typed.len(), &insert);
                item.detail = Some(crate::hover::method_and_path(o));
                item.label_details = o.summary.clone().map(|summary| CompletionItemLabelDetails {
                    detail: None,
                    description: Some(summary),
                });
                item.documentation = Some(markdown(crate::hover::operation_markdown(api, o)));
                item.filter_text = Some(operation_words(o));
                item.sort_text = Some(format!("{i:03}"));
                if o.deprecated {
                    item.tags = Some(vec![CompletionItemTag::DEPRECATED]);
                }
                item
            })
            .collect();
        (items, incomplete)
    }

    /// Pages and headings whose title matches what was typed.
    fn search(&self, typed: &str, typed_len: usize, raw: bool) -> CompletionResponse {
        let wanted = typed.trim_start_matches("./").to_lowercase();
        let mut found: Vec<Match<'_>> = Vec::new();
        for file in self.ctx.snapshot.pages() {
            let own = file.path == self.ctx.path;
            let title = file
                .title
                .as_deref()
                .unwrap_or_else(|| file.path.file_name().unwrap_or_default());
            if !own {
                let score = if wanted.is_empty() {
                    Some(0)
                } else {
                    score(&wanted, title).or_else(|| {
                        file.path
                            .as_str()
                            .to_lowercase()
                            .contains(&wanted)
                            .then_some(3)
                    })
                };
                if let Some(score) = score {
                    found.push(Match {
                        score: score * 2,
                        file,
                        heading: None,
                        title,
                    });
                }
            }
            if wanted.is_empty() && !own {
                continue;
            }
            for (i, h) in file.headings.iter().enumerate() {
                if h.source_id.is_empty() {
                    continue;
                }
                let s = if wanted.is_empty() {
                    Some(0)
                } else {
                    score(&wanted, &h.text)
                };
                if let Some(s) = s {
                    found.push(Match {
                        score: s * 2 + 1,
                        file,
                        heading: Some(i),
                        title,
                    });
                }
            }
        }
        found.sort_by(|a, b| {
            (a.score, a.title, &a.file.path, a.heading).cmp(&(
                b.score,
                b.title,
                &b.file.path,
                b.heading,
            ))
        });
        let truncated = found.len() > LIMIT;
        found.truncate(LIMIT);
        let items = found
            .iter()
            .enumerate()
            .map(|(rank, m)| self.match_item(m, rank, typed_len, raw))
            .collect();
        list(items, truncated)
    }

    fn match_item(
        &self,
        m: &Match<'_>,
        rank: usize,
        typed_len: usize,
        raw: bool,
    ) -> CompletionItem {
        let own = m.file.path == self.ctx.path;
        let (label, id) = match m.heading {
            Some(i) => (
                m.file.headings[i].text.as_str(),
                Some(m.file.headings[i].source_id.as_str()),
            ),
            None => (m.title, None),
        };
        let path = if own {
            String::new()
        } else {
            relative_path(&m.file.path, &self.ctx.path)
        };
        let mut insert = if raw { path } else { encode_destination(&path) };
        let mut shown = m.file.path.to_string();
        if let Some(id) = id {
            insert.push('#');
            insert.push_str(&if raw {
                id.to_owned()
            } else {
                encode_destination(id)
            });
            shown.push('#');
            shown.push_str(id);
        }
        let mut item = self.item(
            label,
            if id.is_some() {
                CompletionItemKind::REFERENCE
            } else {
                CompletionItemKind::FILE
            },
            typed_len,
            &insert,
        );
        item.detail = Some(shown.clone());
        if id.is_some() && !own {
            item.label_details = Some(CompletionItemLabelDetails {
                detail: None,
                description: Some(m.title.to_owned()),
            });
        }
        item.filter_text = Some(format!("{label} {shown}"));
        item.sort_text = Some(format!("{rank:04}"));
        item
    }

    // -- Includes --------------------------------------------------------------

    /// The primary of an `@include`: files, then, after `#`, ids.
    fn include(&self, typed: &str) -> CompletionResponse {
        if let Some((path_part, id)) = typed.split_once('#') {
            let target = include_target(path_part, &self.ctx.path).target;
            let (items, incomplete) = self.headings_of(target.as_ref(), id, true, false);
            return list(items, incomplete);
        }
        let wanted = percent_decode(typed).to_lowercase();
        let root = wanted.starts_with('/');
        let mut found: Vec<(u8, String, &FileIndex)> = Vec::new();
        for file in self.ctx.snapshot.files() {
            if file.path == self.ctx.path {
                continue;
            }
            let written = if root {
                format!("/{}", file.path)
            } else {
                relative_path(&file.path, &self.ctx.path)
            };
            let lower = written.to_lowercase();
            let score = if wanted.is_empty() || lower.starts_with(&wanted) {
                0
            } else if lower.contains(&wanted) {
                1
            } else {
                continue;
            };
            found.push((score, written, file));
        }
        found.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
        let truncated = found.len() > LIMIT;
        found.truncate(LIMIT);
        let items = found
            .iter()
            .enumerate()
            .map(|(rank, (_, written, file))| {
                let mut item = self.item(
                    written,
                    CompletionItemKind::FILE,
                    typed.len(),
                    &encode_destination(written),
                );
                item.detail = Some(
                    match (&file.title, self.ctx.model.is_fragment(file.path.as_str())) {
                        (Some(title), _) => title.clone(),
                        (None, true) => "Fragment".to_owned(),
                        (None, false) => "Page".to_owned(),
                    },
                );
                item.sort_text = Some(format!("{rank:04}"));
                item
            })
            .collect();
        list(items, truncated)
    }
}

/// A page or heading that matched a search.
struct Match<'a> {
    score: u8,
    file: &'a FileIndex,
    heading: Option<usize>,
    /// The page's title.
    title: &'a str,
}

/// What an operation is matched on: its id, its method and path as a link
/// names them and as a reference shows them, and its summary.
fn operation_words(operation: &Operation) -> String {
    [
        operation.operation_id.clone().unwrap_or_default(),
        operation.method_and_path(),
        crate::hover::method_and_path(operation),
        operation.summary.clone().unwrap_or_default(),
    ]
    .join(" ")
}

/// How well `haystack` matches the lowercase `wanted`: 0 starts with it, 1 has
/// a word that does, 2 contains it. `None` when it doesn't.
fn score(wanted: &str, haystack: &str) -> Option<u8> {
    let lower = haystack.to_lowercase();
    if lower.starts_with(wanted) {
        Some(0)
    } else if lower
        .split(|c: char| !c.is_alphanumeric())
        .any(|w| w.starts_with(wanted))
    {
        Some(1)
    } else {
        lower.contains(wanted).then_some(2)
    }
}

fn markdown(text: String) -> Documentation {
    Documentation::MarkupContent(MarkupContent {
        kind: MarkupKind::Markdown,
        value: text,
    })
}

// -- Reading the line --------------------------------------------------------

/// What follows a directive's name on its line, up to the cursor.
enum Head<'a> {
    /// An unclosed attribute block: what is inside it.
    Attributes(&'a str),
    /// After the colon: the primary so far.
    Primary(&'a str),
    /// Anything else.
    None,
}

fn scan_head(tail: &str) -> Head<'_> {
    let mut open: Option<usize> = None;
    let mut quoted = false;
    let mut escaped = false;
    for (i, c) in tail.char_indices() {
        if quoted {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => quoted = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' if open.is_some() => quoted = true,
            '{' if open.is_none() => open = Some(i),
            '}' if open.is_some() => open = None,
            ':' if open.is_none() => return Head::Primary(tail[i + 1..].trim_start()),
            _ => {}
        }
    }
    match open {
        Some(i) => Head::Attributes(&tail[i + 1..]),
        None => Head::None,
    }
}

/// Splits an attribute block's text into the keys of the finished pairs and
/// the pair being typed (`None` inside a quoted value).
fn split_pairs(inner: &str) -> (Vec<String>, Option<&str>) {
    let mut used = Vec::new();
    let mut start = 0;
    let mut quoted = false;
    let mut escaped = false;
    for (i, c) in inner.char_indices() {
        if quoted {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => quoted = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => quoted = true,
            ',' => {
                let pair = &inner[start..i];
                used.push(pair.split('=').next().unwrap_or_default().trim().to_owned());
                start = i + 1;
            }
            _ => {}
        }
    }
    (used, (!quoted).then(|| &inner[start..]))
}

/// The line without the block quote and list markers before its content.
fn strip_container(prefix: &str) -> &str {
    let mut rest = prefix;
    loop {
        let trimmed = rest.trim_start();
        if let Some(after) = trimmed.strip_prefix('>') {
            rest = after;
            continue;
        }
        let bullet = trimmed
            .strip_prefix(['-', '*', '+'])
            .filter(|after| after.starts_with([' ', '\t']));
        let ordered = || {
            let digits = trimmed.chars().take_while(char::is_ascii_digit).count();
            let after = &trimmed[digits..];
            (digits > 0 && digits <= 9)
                .then(|| after.strip_prefix(['.', ')']))
                .flatten()
                .filter(|after| after.starts_with([' ', '\t']))
        };
        match bullet.or_else(ordered) {
            Some(after) => rest = after,
            None => return trimmed,
        }
    }
}

/// The `](` or `]:` of a link destination being typed: where it starts, and the
/// text after it. `None` inside an image (whose source isn't a page) or when
/// the destination is closed.
fn link_destination(text: &str) -> Option<(usize, &str)> {
    // A link reference definition: `[label]: dest`.
    if let Some(after) = text.strip_prefix('[')
        && let Some(close) = after.find("]:")
    {
        let dest = after[close + 2..].trim_start();
        return Some((0, dest));
    }
    let at = text.rfind("](")?;
    let dest = &text[at + 2..];
    if dest.contains(')') {
        return None;
    }
    // The `[` that matches the `]`, and a `!` before it.
    let mut depth = 0i32;
    for (i, c) in text[..at].char_indices().rev() {
        match c {
            ']' => depth += 1,
            '[' if depth == 0 => {
                return (!text[..i].ends_with('!')).then_some((at, dest));
            }
            '[' => depth -= 1,
            _ => {}
        }
    }
    Some((at, dest))
}

/// Whether the text ends in an image, `![alt](src)`: what an attribute block
/// after it belongs to.
fn is_image_before(text: &str) -> bool {
    let Some(inner) = text.strip_suffix(')') else {
        return false;
    };
    let Some(open) = inner.rfind("](") else {
        return false;
    };
    let mut depth = 0i32;
    for (i, c) in inner[..open].char_indices().rev() {
        match c {
            ']' => depth += 1,
            '[' if depth == 0 => return inner[..i].ends_with('!'),
            '[' => depth -= 1,
            _ => {}
        }
    }
    false
}

fn code_block_at(blocks: &[Block], offset: usize) -> Option<&CodeBlock> {
    for block in blocks {
        if !(block.span.start() < offset && offset <= block.span.end()) {
            continue;
        }
        match &block.kind {
            BlockKind::CodeBlock(code) => return Some(code),
            BlockKind::BlockQuote(q) => {
                if let Some(c) = code_block_at(&q.children, offset) {
                    return Some(c);
                }
            }
            BlockKind::List(l) => {
                for item in &l.items {
                    if let Some(c) = code_block_at(&item.children, offset) {
                        return Some(c);
                    }
                }
            }
            BlockKind::Container(c) => {
                if let Some(c) = code_block_at(&c.children, offset) {
                    return Some(c);
                }
            }
            BlockKind::Group(g) => {
                for arm in &g.arms {
                    if let Some(c) = code_block_at(&arm.children, offset) {
                        return Some(c);
                    }
                }
            }
            _ => {}
        }
    }
    None
}

fn code_span_at(blocks: &[Block], offset: usize) -> bool {
    blocks.iter().any(|block| {
        if !(block.span.start() < offset && offset < block.span.end()) {
            return false;
        }
        match &block.kind {
            BlockKind::Heading(heading) => code_inline_at(&heading.inlines, offset),
            BlockKind::Paragraph(paragraph) => code_inline_at(&paragraph.inlines, offset),
            BlockKind::BlockQuote(quote) => code_span_at(&quote.children, offset),
            BlockKind::List(list) => list
                .items
                .iter()
                .any(|item| code_span_at(&item.children, offset)),
            BlockKind::Container(container) => code_span_at(&container.children, offset),
            BlockKind::Group(group) => group
                .arms
                .iter()
                .any(|arm| code_span_at(&arm.children, offset)),
            _ => false,
        }
    })
}

fn code_inline_at(inlines: &[Inline], offset: usize) -> bool {
    inlines.iter().any(|inline| match &inline.kind {
        InlineKind::Code(_) => inline.span.start() < offset && offset < inline.span.end(),
        InlineKind::Emphasis(children) | InlineKind::Strong(children) => {
            code_inline_at(children, offset)
        }
        InlineKind::Link(link) => code_inline_at(&link.children, offset),
        InlineKind::Image(image) => code_inline_at(&image.children, offset),
        _ => false,
    })
}

fn code_span_open(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut index = 0;
    let mut open_length = None;
    while index < bytes.len() {
        if bytes[index] != b'`' {
            index += 1;
            continue;
        }
        let run_start = index;
        while bytes.get(index) == Some(&b'`') {
            index += 1;
        }
        let run_length = index - run_start;
        let escaped = bytes[..run_start]
            .iter()
            .rev()
            .take_while(|byte| **byte == b'\\')
            .count()
            % 2
            == 1;
        if !escaped {
            match open_length {
                None => open_length = Some(run_length),
                Some(length) if length == run_length => open_length = None,
                Some(_) => {}
            }
        }
    }
    open_length.is_some()
}

/// The checks whose problems can be acknowledged at `place`, by name.
fn acknowledgeable(place: Place) -> Vec<String> {
    ascribe_core::diagnostics::ACKNOWLEDGEABLE
        .iter()
        .filter(|(_, p)| *p == place)
        .map(|(slug, _)| slug.as_str().to_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn container_markers_are_stripped() {
        assert_eq!(strip_container("@note"), "@note");
        assert_eq!(strip_container("  > @no"), "@no");
        assert_eq!(strip_container("- @ava"), "@ava");
        assert_eq!(strip_container("1. > @ava"), "@ava");
        assert_eq!(strip_container("-text"), "-text");
    }

    #[test]
    fn a_directive_head_is_read() {
        assert!(matches!(scan_head(" {ty"), Head::Attributes("ty")));
        assert!(matches!(
            scan_head(" {a=\"x}\", b"),
            Head::Attributes("a=\"x}\", b")
        ));
        assert!(matches!(scan_head(" {a=b}: pri"), Head::Primary("pri")));
        assert!(matches!(scan_head(": path.md"), Head::Primary("path.md")));
        assert!(matches!(scan_head(" {a=b} "), Head::None));
    }

    #[test]
    fn pairs_are_split() {
        assert_eq!(split_pairs("a=b, c"), (vec!["a".to_owned()], Some(" c")));
        assert_eq!(split_pairs("a=\"x, y"), (vec![], None));
        assert_eq!(split_pairs(""), (vec![], Some("")));
    }

    #[test]
    fn link_destinations_are_found() {
        assert_eq!(link_destination("See [x](ke"), Some((6, "ke")));
        assert_eq!(link_destination("See [x](k.md) and [y]("), Some((20, "")));
        assert_eq!(link_destination("See [x](k.md) and"), None);
        assert_eq!(link_destination("![alt](im"), None);
        assert_eq!(link_destination("[ref]: ke"), Some((0, "ke")));
        assert_eq!(link_destination("[a [b]](c"), Some((6, "c")));
    }

    #[test]
    fn images_are_recognized_before_an_attribute_block() {
        assert!(is_image_before("![alt](a.png)"));
        assert!(!is_image_before("[alt](a.png)"));
        assert!(!is_image_before("text"));
    }

    #[test]
    fn scores_rank_prefix_then_word_then_contains() {
        assert_eq!(score("rot", "Rotate keys"), Some(0));
        assert_eq!(score("keys", "Rotate keys"), Some(1));
        assert_eq!(score("ate", "Rotate keys"), Some(2));
        assert_eq!(score("zzz", "Rotate keys"), None);
    }
}

/// The length of what's typed after the `#` of an address.
fn id_typed_len(typed: &str) -> usize {
    typed.split_once('#').map_or(0, |(_, id)| id.len())
}
