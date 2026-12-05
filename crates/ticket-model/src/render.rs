//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A row a maker is about to write, rendered to the text it is written as.
//!
//! The text is rendered once, from the row's fields and the type each field is declared with, and
//! that text is what the registry gathers and checks and what the maker writes, so a refusal quotes
//! what would stand in the file. A field is written in the order its kind declares it, and one the
//! kind does not declare after them, so the registry refuses it by name.

use mockspace_registry::{Kind, Scalar, Type};

use crate::model::{Fields, Move};

/// A TOML basic string.
pub fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 || c == '\u{7f}' => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            },
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A field's key as a TOML key: bare where it is one, and quoted where it is not, so the registry
/// reads the key as it was given and answers for an undeclared field by its name.
pub fn key_text(key: &str) -> String {
    let bare = !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if bare { key.to_string() } else { quote(key) }
}

/// One value as its declared scalar writes it: an integer or a boolean bare where the text is one,
/// and anything else quoted, which the registry refuses where the type is not a string.
fn value(scalar: &Scalar, text: &str) -> String {
    match scalar {
        Scalar::Integer => {
            text.parse::<i64>()
                .map_or_else(|_| quote(text), |n| n.to_string())
        },
        Scalar::Boolean if text == "true" || text == "false" => text.to_string(),
        _ => quote(text),
    }
}

/// One field as the line it is written in, or nothing when it holds no value. A list type is written
/// as a list; a field of one value with several is written as the list it holds, which the registry
/// refuses by its type. An empty member is no value and is left out, except where the field holds an
/// integer or a boolean, whose empty text is written as the string it is, so the registry refuses it
/// by its type and an empty rank is not read as no rank.
fn line(key: &str, ty: Option<&Type>, values: &[String]) -> String {
    let scalar = ty.map_or(&Scalar::String, |t| &t.scalar);
    let typed = matches!(scalar, Scalar::Integer | Scalar::Boolean);
    let values: Vec<&String> = values.iter().filter(|v| typed || !v.is_empty()).collect();
    if values.is_empty() {
        return String::new();
    }
    let key = key_text(key);
    let list = ty.is_some_and(|t| t.list);
    let items: Vec<String> = values.iter().map(|v| value(scalar, v)).collect();
    match items.as_slice() {
        [one] if !list => format!("{key} = {one}\n"),
        _ => format!("{key} = [{}]\n", items.join(", ")),
    }
}

/// The kind of `namespace` as the pack declares it.
fn kind_of(namespace: &str) -> Option<&'static Kind> {
    crate::schema::declared()
        .ok()
        .and_then(|k| k.get(namespace))
}

/// A row of `namespace` with the id `id` and `fields`, as the table text it is written as.
pub fn row(namespace: &str, id: &str, fields: &Fields) -> String {
    let mut out = format!("[[{namespace}]]\nid = {}\n", quote(id));
    let kind = kind_of(namespace);
    let declared: Vec<&str> = kind
        .map(|k| k.fields.iter().map(|f| f.name.as_str()).collect())
        .unwrap_or_default();
    for name in &declared {
        if let Some(values) = fields.get(*name) {
            out.push_str(&field(namespace, name, values));
        }
    }
    for (name, values) in fields {
        if name != "id" && !declared.contains(&name.as_str()) {
            out.push_str(&line(name, None, values));
        }
    }
    out
}

/// One field of a row of `namespace` as the line it is written in, or nothing when it holds no value.
pub fn field(namespace: &str, key: &str, values: &[String]) -> String {
    let ty = kind_of(namespace).and_then(|k| k.field(key)).map(|f| &f.ty);
    line(key, ty, values)
}

/// A ticket row.
pub fn ticket(id: &str, fields: &Fields) -> String {
    row("ticket", id, fields)
}

/// A move row.
pub fn moved(m: &Move) -> String {
    let one = |v: &str| vec![v.to_string()];
    let fields = Fields::from([
        ("ticket".to_string(), one(&m.ticket)),
        ("to".to_string(), one(&m.to)),
        ("by".to_string(), one(&m.by)),
        ("at".to_string(), one(&m.at)),
        ("holder".to_string(), one(&m.holder)),
        ("why".to_string(), one(&m.why)),
        ("answer".to_string(), one(&m.answer)),
        ("picks".to_string(), m.picks.clone()),
    ]);
    row("ticket_move", &m.id, &fields)
}
