//! The tables of fields the docs show for a schema, before the schema itself.
//!
//! One table is the document's, and one is each type it names, in the order
//! the tables first name them. A type named once, that's an object, has no
//! table of its own: its fields are rows of the table that names it, under the
//! field's path (`diagnostics[].file`). A union of objects, such as a block,
//! has a table of the fields every option has, then one for each option, named
//! by its tag (`` `type` is `"heading"` ``); a union of strings has a table of
//! its values.
//!
//! Each table has a heading of its own, an H3 under the H2 of the page that
//! includes the fragment, with an `@id` that starts with the shape's file, so
//! two fragments on one page never share an id. A field of the document, or of
//! a type, that's an object or a list of objects has its fields in a table of
//! their own, under its own heading, after the table that names it, so no long
//! run of dotted paths loses its header row. The headings name a type by what
//! a reader knows (`display_name`), not by the Rust type that writes it.
//!
//! A field is nullable when it's required and can be `null`. A field that
//! isn't required is left out when it has no value, and never `null`, as the
//! JSON reports contract says.

use std::collections::{BTreeMap, VecDeque};
use std::fmt::Write as _;

use serde_json::{Map, Value};

/// The tables of `schema`, the schema of `schemas/<file>.schema.json`, as
/// Markdown.
pub(super) fn tables(file: &str, schema: &Value) -> String {
    let defs = schema
        .get("$defs")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let mut uses = BTreeMap::new();
    count_refs(schema, &mut uses);
    let names = display_names(&defs);
    let mut tables = Tables {
        file,
        defs: &defs,
        names: &names,
        uses,
        queue: VecDeque::new(),
        named: Vec::new(),
        ids: Vec::new(),
    };
    let mut out = String::new();
    tables.write_type(&mut out, None, schema);
    while let Some(name) = tables.queue.pop_front() {
        let def = &defs[&name];
        out.push('\n');
        tables.write_type(&mut out, Some(&name), def);
    }
    out
}

/// What the headings and the tables call each type of `defs`: its Rust name,
/// without what only Rust needs. A `Json` at the end, which tells the type
/// that writes the JSON from the one it's made from, is dropped
/// (`PageRecordJson` is `PageRecord`), and a capped list of a type is that
/// type's list (`Capped_FileCount` is `FileCountList`).
fn display_names(defs: &Map<String, Value>) -> BTreeMap<String, String> {
    let mut names = BTreeMap::new();
    for name in defs.keys() {
        let shown = match name.strip_prefix("Capped_") {
            Some(item) => format!("{}List", item.strip_suffix("Json").unwrap_or(item)),
            None => name.strip_suffix("Json").unwrap_or(name).to_owned(),
        };
        assert!(
            !shown.is_empty() && !shown.contains('_'),
            "no name a reader knows for the type {name}: give `display_names` one"
        );
        if let Some((other, _)) = names.iter().find(|(_, s)| **s == shown) {
            panic!("the types {other} and {name} would both be shown as {shown}");
        }
        names.insert(name.clone(), shown);
    }
    names
}

/// A type's name as part of an id: `FileCountList` is `file-count-list`.
fn kebab(name: &str) -> String {
    let mut out = String::new();
    let mut previous_lower = false;
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            if c.is_ascii_uppercase() && previous_lower {
                out.push('-');
            }
            previous_lower = c.is_ascii_lowercase() || c.is_ascii_digit();
            out.push(c.to_ascii_lowercase());
        } else {
            if !out.ends_with('-') && !out.is_empty() {
                out.push('-');
            }
            previous_lower = false;
        }
    }
    out.trim_end_matches('-').to_owned()
}

struct Tables<'a> {
    /// The shape's file, which each id starts with.
    file: &'a str,
    defs: &'a Map<String, Value>,
    /// What each type is called (`display_names`).
    names: &'a BTreeMap<String, String>,
    /// How many times each type is named in the whole schema.
    uses: BTreeMap<String, usize>,
    /// The types named that have a table, and haven't had it written yet.
    queue: VecDeque<String>,
    /// Every type given a table, so far.
    named: Vec<String>,
    /// Every heading's id, so far.
    ids: Vec<String>,
}

const HEAD: &str = "| Field | Type | Required | Nullable | Description |\n\
                    | --- | --- | --- | --- | --- |\n";

impl Tables<'_> {
    /// A heading, at level 3, with its id, then the type's description.
    fn heading(&mut self, out: &mut String, text: &str, id: &str, schema: Option<&Value>) {
        let id = format!("{}-{id}", self.file);
        assert!(
            !self.ids.contains(&id),
            "two headings of schemas/{}.schema.json have the id {id}",
            self.file
        );
        writeln!(out, "### {text}\n@id: {id}\n").ok();
        self.ids.push(id);
        if let Some(text) = schema.and_then(description) {
            writeln!(out, "{}\n", sentence(text)).ok();
        }
    }

    /// The table, or tables, of a type, `None` for the document: its heading,
    /// its description, then its fields, the options of a union, or the
    /// values of an enumeration.
    fn write_type(&mut self, out: &mut String, name: Option<&str>, schema: &Value) {
        let (shown, id) = match name {
            Some(name) => {
                let shown = self.names[name].clone();
                let id = kebab(&shown);
                (format!("`{shown}`"), id)
            }
            None => ("The document".to_owned(), "document".to_owned()),
        };
        self.heading(out, &shown, &id, Some(schema));
        let options = union(schema);
        if let Some(values) = options.and_then(|options| enumeration(options)) {
            out.push_str("One of:\n\n| Value | Description |\n| --- | --- |\n");
            for (value, description) in values {
                writeln!(out, "| `{value}` | {} |", cell(description)).ok();
            }
            return;
        }
        let Some(options) = options.filter(|o| o.iter().any(|o| properties(o).is_some())) else {
            if properties(schema).is_none() {
                let ty = self.type_of(schema);
                writeln!(out, "Its type is `{}`.", code(&ty)).ok();
                return;
            }
            self.fields(out, &shown, &id, schema);
            return;
        };
        if properties(schema).is_some() {
            out.push_str("Every option has these fields:\n\n");
            out.push_str(HEAD);
            self.rows(out, "", schema, &mut Vec::new(), None);
        } else {
            out.push_str("One of these options.\n");
        }
        for (index, option) in options.iter().enumerate() {
            out.push('\n');
            let (named, tag) = option_name(option);
            let tag = tag.unwrap_or_else(|| (index + 1).to_string());
            self.heading(
                out,
                &format!("{shown} {named}"),
                &format!("{id}-{}", kebab(&tag)),
                Some(option),
            );
            if properties(option).is_some() {
                out.push_str(HEAD);
                self.rows(out, "", option, &mut Vec::new(), None);
            } else {
                let ty = self.type_of(option);
                writeln!(out, "Its type is `{}`.", code(&ty)).ok();
            }
        }
    }

    /// The table of an object's fields, then a table, with its own heading,
    /// for each field that's an object or a list of objects. `shown` and `id`
    /// are the object's heading's text and id.
    fn fields(&mut self, out: &mut String, shown: &str, id: &str, schema: &Value) {
        out.push_str(HEAD);
        let mut sections = Vec::new();
        self.rows(out, "", schema, &mut Vec::new(), Some(&mut sections));
        for section in sections {
            out.push('\n');
            let text = match id {
                "document" => format!("`{}`", section.path),
                _ => format!("`{}.{}`", shown.trim_matches('`'), section.path),
            };
            let section_id = format!("{id}-{}", kebab(&section.path));
            self.heading(out, &text, &section_id, None);
            if let Some(text) = section.description {
                writeln!(out, "{}\n", sentence(&text)).ok();
            }
            out.push_str(HEAD);
            let mut inlined = section.inlined;
            self.rows(out, &section.prefix, &section.object, &mut inlined, None);
        }
    }

    /// A row for each property of `schema`, under `prefix`, and the rows of
    /// each object it has, or names once, under the property's path: in this
    /// table, or, given `sections`, in a table of its own, which is added to
    /// them.
    fn rows(
        &mut self,
        out: &mut String,
        prefix: &str,
        schema: &Value,
        inlined: &mut Vec<String>,
        mut sections: Option<&mut Vec<Section>>,
    ) {
        let Some(properties) = properties(schema) else {
            return;
        };
        let required: Vec<&str> = schema
            .get("required")
            .and_then(Value::as_array)
            .map(|names| names.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        // The required properties in the order the type declares them, then
        // the others by name, as the TypeScript types list them.
        let mut names: Vec<&str> = required.clone();
        names.extend(
            properties
                .keys()
                .map(String::as_str)
                .filter(|name| !required.contains(name)),
        );
        for name in names {
            let property = &properties[name];
            let is_required = required.contains(&name);
            let path = format!("{prefix}{name}");
            let (shown, nullable) = without_null(property);
            let nullable = nullable && is_required;
            // The object whose fields are rows under this one's path, and the
            // path they're under: an inline object, or a type named once.
            let (inner, suffix) = match shown.get("items") {
                Some(items) if is_array(&shown) => (items.clone(), "[]."),
                _ => (shown.clone(), "."),
            };
            let nested = self.nested(&inner, inlined);
            let ty = match &nested {
                Some(_) if suffix == "[]." => "object[]".to_owned(),
                Some(_) => "object".to_owned(),
                None => self.type_of(&shown),
            };
            let always = property
                .get("const")
                .map(|value| format!("Always `{}`.", literal(value)));
            let text = description(property)
                .or_else(|| nested.as_ref().and_then(|(_, def)| description(def)))
                .or(always.as_deref())
                .unwrap_or_default()
                .to_owned();
            writeln!(
                out,
                "| `{path}` | `{}` | {} | {} | {} |",
                code(&ty),
                yes(is_required),
                yes(nullable),
                cell(&text)
            )
            .ok();
            let Some((name, object)) = nested else {
                continue;
            };
            let prefix = format!("{path}{suffix}");
            if let Some(sections) = sections.as_deref_mut() {
                let mut inner = inlined.clone();
                inner.extend(name);
                sections.push(Section {
                    path: prefix.trim_end_matches('.').to_owned(),
                    prefix,
                    description: (!text.is_empty()).then_some(text),
                    inlined: inner,
                    object,
                });
                continue;
            }
            inlined.extend(name.clone());
            self.rows(out, &prefix, &object, inlined, None);
            if name.is_some() {
                inlined.pop();
            }
        }
    }

    /// The object whose fields are written in the table that names it, with
    /// its type's name if it has one: an object written inline, or a type
    /// that's an object, named once in the schema, and not already being
    /// written.
    fn nested(&self, schema: &Value, inlined: &[String]) -> Option<(Option<String>, Value)> {
        if let Some(name) = reference(schema) {
            let def = self.defs.get(name)?;
            let once = self.uses.get(name).copied() == Some(1);
            let plain = properties(def).is_some() && union(def).is_none();
            return (once && plain && !inlined.iter().any(|n| n == name))
                .then(|| (Some(name.to_owned()), def.clone()));
        }
        (properties(schema).is_some() && union(schema).is_none()).then(|| (None, schema.clone()))
    }

    /// The type a cell shows, with each type named queued for its table.
    fn type_of(&mut self, schema: &Value) -> String {
        if schema == &Value::Bool(true) || any_value(schema) {
            return "any".to_owned();
        }
        if let Some(name) = reference(schema) {
            if !self.named.iter().any(|n| n == name) {
                self.named.push(name.to_owned());
                self.queue.push_back(name.to_owned());
            }
            return self.names[name].clone();
        }
        if let Some(value) = schema.get("const") {
            return literal(value);
        }
        if let Some(options) = union(schema) {
            let options: Vec<String> = options.iter().map(|o| self.type_of(o)).collect();
            return options.join(" | ");
        }
        match schema.get("type") {
            Some(Value::String(name)) => self.named_type(name, schema),
            Some(Value::Array(names)) => names
                .iter()
                .map(|name| self.named_type(name.as_str().unwrap_or_default(), schema))
                .collect::<Vec<_>>()
                .join(" | "),
            _ => panic!("a schema with no type: {schema}"),
        }
    }

    fn named_type(&mut self, name: &str, schema: &Value) -> String {
        match name {
            "string" | "integer" | "number" | "boolean" | "null" => name.to_owned(),
            "array" => {
                if let Some(prefix) = schema.get("prefixItems").and_then(Value::as_array) {
                    let items: Vec<String> = prefix.iter().map(|i| self.type_of(i)).collect();
                    return format!("[{}]", items.join(", "));
                }
                let items = schema
                    .get("items")
                    .unwrap_or_else(|| panic!("an array with no items: {schema}"));
                let item = self.type_of(items);
                if item.contains(" | ") {
                    format!("({item})[]")
                } else {
                    format!("{item}[]")
                }
            }
            "object" => match schema.get("additionalProperties") {
                Some(Value::Bool(true)) | None => "object".to_owned(),
                Some(values) => format!("{{ [name]: {} }}", self.type_of(values)),
            },
            _ => panic!("an unknown type {name}: {schema}"),
        }
    }
}

/// How many times each type is named in `value`.
fn count_refs(value: &Value, uses: &mut BTreeMap<String, usize>) {
    match value {
        Value::Object(map) => {
            if let Some(name) = reference(value) {
                *uses.entry(name.to_owned()).or_default() += 1;
            }
            map.values().for_each(|v| count_refs(v, uses));
        }
        Value::Array(items) => items.iter().for_each(|v| count_refs(v, uses)),
        _ => {}
    }
}

/// The name of the type a schema refers to.
fn reference(schema: &Value) -> Option<&str> {
    let reference = schema.get("$ref")?.as_str()?;
    Some(
        reference
            .strip_prefix("#/$defs/")
            .unwrap_or_else(|| panic!("a reference outside $defs: {reference}")),
    )
}

/// The options of a union.
fn union(schema: &Value) -> Option<&Vec<Value>> {
    ["anyOf", "oneOf"]
        .iter()
        .find_map(|key| schema.get(*key).and_then(Value::as_array))
}

/// The values of a union of string constants, with their descriptions.
fn enumeration(options: &[Value]) -> Option<Vec<(String, &str)>> {
    options
        .iter()
        .map(|option| {
            let value = option.get("const")?.as_str()?;
            Some((
                literal(&value.into()),
                description(option).unwrap_or_default(),
            ))
        })
        .collect()
}

/// What names an option of a union of objects: the field whose value is a
/// constant, as `` when `type` is `"heading"` ``, or its required fields;
/// and that constant, for its id, when it has one.
fn option_name(option: &Value) -> (String, Option<String>) {
    let tag = properties(option).and_then(|properties| {
        properties
            .iter()
            .find_map(|(name, p)| p.get("const").map(|value| (name, literal(value))))
    });
    if let Some((name, value)) = tag {
        let id = value.trim_matches('"').to_owned();
        return (format!("when `{name}` is `{value}`"), Some(id));
    }
    let required: Vec<String> = option
        .get("required")
        .and_then(Value::as_array)
        .map(|names| {
            names
                .iter()
                .filter_map(Value::as_str)
                .map(|name| format!("`{name}`"))
                .collect()
        })
        .unwrap_or_default();
    let text = if required.is_empty() {
        "of another shape".to_owned()
    } else {
        format!("with {}", required.join(" and "))
    };
    (text, None)
}

/// A description as the paragraph under a heading, ending in a full stop.
fn sentence(text: &str) -> String {
    let text = line(text);
    if text.ends_with(['.', '?', '!']) {
        text
    } else {
        format!("{text}.")
    }
}

/// A field that's an object, or a list of objects, whose fields have a table
/// of their own.
struct Section {
    /// The field's path, as `builds[]`.
    path: String,
    /// What its fields' paths start with, as `builds[].`.
    prefix: String,
    /// What its row says of it.
    description: Option<String>,
    /// The types its rows are written inside, as `rows` keeps them.
    inlined: Vec<String>,
    object: Value,
}

/// The schema without `null` among its types, and whether it had it.
fn without_null(schema: &Value) -> (Value, bool) {
    let mut schema = schema.clone();
    let mut nullable = false;
    if let Some(types) = schema.get_mut("type").and_then(Value::as_array_mut) {
        let before = types.len();
        types.retain(|t| t != "null");
        nullable = types.len() < before;
        if let [only] = types.as_slice() {
            let only = only.clone();
            schema["type"] = only;
        }
    }
    for key in ["anyOf", "oneOf"] {
        if let Some(options) = schema.get_mut(key).and_then(Value::as_array_mut) {
            let before = options.len();
            options.retain(|option| option.get("type").and_then(Value::as_str) != Some("null"));
            nullable |= options.len() < before;
            if let [only] = options.as_slice() {
                let only = only.clone();
                return (only, nullable);
            }
        }
    }
    (schema, nullable)
}

fn properties(schema: &Value) -> Option<&Map<String, Value>> {
    schema.get("properties").and_then(Value::as_object)
}

fn is_array(schema: &Value) -> bool {
    schema.get("type").and_then(Value::as_str) == Some("array")
}

fn description(schema: &Value) -> Option<&str> {
    schema.get("description").and_then(Value::as_str)
}

/// Whether a schema has only annotations, and so takes any value.
fn any_value(schema: &Value) -> bool {
    schema.as_object().is_some_and(|map| {
        map.keys().all(|key| {
            matches!(
                key.as_str(),
                "description" | "title" | "default" | "examples" | "deprecated"
            )
        })
    })
}

fn literal(value: &Value) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

/// A description as one line: its lines joined, as Markdown joins them.
fn line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A description as a table's cell, with its pipes escaped.
fn cell(text: &str) -> String {
    line(text).replace('|', "\\|")
}

/// A type as a code span in a table's cell, with its pipes escaped.
fn code(ty: &str) -> String {
    ty.replace('|', "\\|")
}

fn yes(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}
