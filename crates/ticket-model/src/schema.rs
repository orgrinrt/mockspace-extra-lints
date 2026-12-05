//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! What the schema states of the four ticket namespaces, asked of the typed registry.
//!
//! A field typed as a row of another namespace, `kind` as a `ticket_kind`, `needs` as `ticket[]`,
//! `holds_back` as `ticket_kind[]`, a move's `to` as a `ticket_state`, names a row that exists. The
//! registry checks that of every committed row; this module gathers the rows the store holds and the
//! ones a maker is about to write into a registry of its own, typed by the pack's declarations, and
//! hands that registry's text to the registry's check of references, so the makers refuse by the
//! registry's own rules and in its words, and no second statement of a rule is kept here.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use mockspace_registry::{
    Gathering,
    Kind,
    Kinds,
    Layer,
    Origin,
    Registry,
    Scalar,
    TextView,
    validate_row_references,
};

use crate::model::{Fields, Move, Store};
use crate::rules::Finding;

/// The pack's declarations of the namespaces, the ones a consumer copies into its `mockspace.toml`.
const DECLARED: &str = include_str!("../../../registry/namespaces.toml");

/// The namespaces this crate holds the rows of.
const HELD: [&str; 4] = ["ticket_state", "ticket_kind", "ticket", "ticket_move"];

/// What a refusal of the declarations names them as.
const LABEL: &str = "the pack's namespace declarations";

/// The kinds `text` declares, read by the registry, or its first refusal.
fn kinds_of(text: &str) -> Result<Kinds, String> {
    let (kinds, refused) = Kinds::from_layers(&[Layer {
        label: LABEL,
        text,
    }]);
    match refused.first() {
        None => Ok(kinds),
        Some(r) => Err(format!("{LABEL} do not read: {r}")),
    }
}

/// The declaration of one field typed as a row of `target`, as a layer writes it.
fn field_decl(name: &str, target: &str, list: bool) -> toml::Value {
    let ty = if list { format!("{target}[]") } else { target.to_string() };
    toml::Value::Table(toml::Table::from_iter([
        ("name".to_string(), toml::Value::String(name.to_string())),
        ("type".to_string(), toml::Value::String(ty)),
    ]))
}

/// The fields of `kind` typed as a row of one of the four namespaces.
fn held_references(kind: &Kind) -> impl Iterator<Item = (&str, &str, bool)> {
    kind.fields.iter().filter_map(|f| {
        match &f.ty.scalar {
            Scalar::Row(target) if HELD.contains(&target.as_str()) => {
                Some((f.name.as_str(), target.as_str(), f.ty.list))
            },
            _ => None,
        }
    })
}

/// The kinds of the four namespaces, each cut to its fields typed as a row of one of them: those
/// are the references the rows of the store can settle, and a link to the canon is the canon's
/// tool's to check. The pack's declarations are read by the registry whole, and the cut is a layer
/// of their own names and types that the registry reads again, so every kind and type here is one
/// the registry made.
///
/// # Errors
///
/// When the pack's declarations, or the cut of them, do not read, which a test of this crate holds
/// against.
pub fn declarations() -> Result<Kinds, String> {
    let full = kinds_of(DECLARED)?;
    let mut spaces = toml::value::Array::new();
    for ns in HELD {
        let kind = full
            .get(ns)
            .ok_or_else(|| format!("{LABEL} hold no `{ns}`"))?;
        let fields: toml::value::Array = held_references(kind)
            .map(|(name, target, list)| field_decl(name, target, list))
            .collect();
        spaces.push(toml::Value::Table(toml::Table::from_iter([
            ("key".to_string(), toml::Value::String(ns.to_string())),
            ("field".to_string(), toml::Value::Array(fields)),
        ])));
    }
    let layer = toml::Table::from_iter([(
        "registry".to_string(),
        toml::Value::Table(toml::Table::from_iter([(
            "namespace".to_string(),
            toml::Value::Array(spaces),
        )])),
    )]);
    kinds_of(&layer.to_string())
}

/// The declarations, read once.
fn declared() -> &'static Result<Kinds, String> {
    static DECLARED_KINDS: OnceLock<Result<Kinds, String>> = OnceLock::new();
    DECLARED_KINDS.get_or_init(declarations)
}

/// A row about to be written, in the namespace `namespace`, with its fields.
#[derive(Debug, Clone)]
pub struct Written {
    pub namespace: &'static str,
    pub id:        String,
    pub fields:    Fields,
}

impl Written {
    /// A ticket row.
    pub fn ticket(id: &str, fields: &Fields) -> Self {
        Written {
            namespace: "ticket",
            id:        id.to_string(),
            fields:    fields.clone(),
        }
    }

    /// A move row, its ticket and its state.
    pub fn moved(m: &Move) -> Self {
        Written {
            namespace: "ticket_move",
            id:        m.id.clone(),
            fields:    Fields::from([
                ("ticket".to_string(), vec![m.ticket.clone()]),
                ("to".to_string(), vec![m.to.clone()]),
            ]),
        }
    }
}

/// One row as a table file of its own, holding the fields its cut kind declares. A field with no
/// text is left out, as an absent field; a list field is written as a list, and a field of one row
/// as that row, or as every value written where it holds several, which the registry refuses by its
/// type.
fn table_text(kind: &Kind, id: &str, fields: &Fields) -> String {
    let mut row = toml::Table::from_iter([("id".to_string(), toml::Value::String(id.to_string()))]);
    for (name, _, list) in held_references(kind) {
        let Some(values) = fields.get(name) else { continue };
        if values.iter().all(|v| v.trim().is_empty()) {
            continue;
        }
        let items = || values.iter().cloned().map(toml::Value::String).collect();
        let value = match values.as_slice() {
            [one] if !list => toml::Value::String(one.clone()),
            _ => toml::Value::Array(items()),
        };
        row.insert(name.to_string(), value);
    }
    toml::Table::from_iter([(
        kind.name.clone(),
        toml::Value::Array(vec![toml::Value::Table(row)]),
    )])
    .to_string()
}

/// Every row of the store with `written` laid over them, by its qualified name.
fn rows<'a>(
    store: &'a Store,
    written: &'a [Written],
) -> BTreeMap<String, (&'a str, &'a str, Fields)> {
    let mut rows: BTreeMap<String, (&str, &str, Fields)> = BTreeMap::new();
    let mut put = |namespace: &'a str, id: &'a str, fields: Fields| {
        rows.insert(format!("{namespace}::{id}"), (namespace, id, fields));
    };
    for s in store.states.values() {
        put("ticket_state", &s.id, s.fields.clone());
    }
    for k in store.kinds.values() {
        put("ticket_kind", &k.id, k.fields.clone());
    }
    for t in store.tickets.values() {
        put("ticket", &t.id, t.fields.clone());
    }
    for m in &store.moves {
        put("ticket_move", &m.id, Written::moved(m).fields);
    }
    for w in written {
        put(w.namespace, &w.id, w.fields.clone());
    }
    rows
}

/// What the registry refuses of the rows and every reference among them that points nowhere, each
/// as a `Finding` on the row its place names. Each row is gathered as a source of its own, named by
/// its qualified name, so a finding is put back on its row by its place and never by reading its
/// sentence.
fn findings(store: &Store, written: &[Written]) -> Vec<Finding> {
    let kinds = match declared() {
        Ok(k) => k,
        Err(e) => {
            return vec![Finding {
                row:     "registry".to_string(),
                message: e.clone(),
            }];
        },
    };
    let mut registry = Registry::<Gathering>::new(kinds.clone());
    for (qualified, (namespace, id, fields)) in rows(store, written) {
        let Some(kind) = kinds.get(namespace) else { continue };
        let text = table_text(kind, id, &fields);
        registry.gather(
            &Origin::Own,
            &mockspace_registry::Table,
            &qualified,
            text.as_bytes(),
        );
    }
    let closed = registry.close();
    let mut out: Vec<Finding> = closed
        .refusals()
        .iter()
        .map(|r| {
            Finding {
                row:     r
                    .place()
                    .map_or_else(|| "registry".to_string(), |p| p.file().to_string()),
                message: r.detail(),
            }
        })
        .collect();
    out.extend(
        validate_row_references(&TextView::of(&closed), closed.kinds())
            .into_iter()
            .map(|f| {
                let row = f
                    .source
                    .as_ref()
                    .map_or_else(|| "registry".to_string(), |s| s.display().to_string());
                let message = f
                    .message
                    .strip_prefix(&format!("{row}: "))
                    .map_or_else(|| f.message.clone(), str::to_string);
                Finding {
                    row,
                    message,
                }
            }),
    );
    out
}

/// Every reference of the committed rows that points nowhere, for `check_store`.
pub fn check(store: &Store) -> Vec<Finding> {
    findings(store, &[])
}

/// Whether the rows about to be written, laid over the store, point only at rows that exist.
///
/// # Errors
///
/// The registry's sentence for the first reference of a written row that points nowhere.
pub fn refuse(store: &Store, written: &[Written]) -> Result<(), String> {
    let mine: Vec<String> = written
        .iter()
        .map(|w| format!("{}::{}", w.namespace, w.id))
        .collect();
    match findings(store, written)
        .into_iter()
        .find(|f| f.row == "registry" || mine.contains(&f.row))
    {
        Some(f) => Err(f.message),
        None => Ok(()),
    }
}

/// Whether the ticket `id`, as the store holds it, points only at rows that exist.
///
/// # Errors
///
/// The registry's sentence for the first of its references that points nowhere.
pub fn refuse_ticket(store: &Store, id: &str) -> Result<(), String> {
    match store.tickets.get(id) {
        Some(t) => refuse(store, &[Written::ticket(id, &t.fields)]),
        None => Err(format!("`{id}` is no ticket")),
    }
}
