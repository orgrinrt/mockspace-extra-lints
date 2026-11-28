//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! What the schema states of the four ticket namespaces, asked of the registry's own engine.
//!
//! A field typed as a row of another namespace, `kind` as a `ticket_kind`, `needs` as `ticket[]`,
//! `holds_back` as `ticket_kind[]`, a move's `to` as a `ticket_state`, names a row that exists. The
//! engine checks that of every committed row; this module hands it the rows the store holds and the
//! ones a maker is about to write, so the makers refuse by the engine's own check and in its words,
//! and no second statement of the rule is kept here.

use std::collections::BTreeMap;
use std::path::PathBuf;

use mockspace_registry::{
    Registry,
    RegistryNamespace,
    RegistryRow,
    row_reference_target,
    validate_row_references,
};

use crate::model::{Fields, Move, Store};
use crate::rules::Finding;

/// The pack's declarations of the namespaces, the ones a consumer copies into its `mockspace.toml`.
const DECLARED: &str = include_str!("../../../registry/namespaces.toml");

/// The namespaces this crate holds the rows of.
const HELD: [&str; 4] = ["ticket_state", "ticket_kind", "ticket", "ticket_move"];

/// The declarations of the four namespaces, each cut to its fields typed as a row of one of them:
/// those are the references the rows of the store can settle, and a link to the canon is the canon's
/// tool's to check.
///
/// # Errors
///
/// When the pack's declarations do not read, which a test of this crate holds against.
pub fn declarations() -> Result<Vec<RegistryNamespace>, String> {
    let doc: toml::Table = DECLARED
        .parse()
        .map_err(|e| format!("the pack's namespace declarations do not read: {e}"))?;
    let spaces = doc
        .get("registry")
        .and_then(|r| r.get("namespace"))
        .cloned()
        .ok_or("the pack's namespace declarations hold no `registry.namespace`")?;
    let spaces: Vec<RegistryNamespace> = spaces
        .try_into()
        .map_err(|e| format!("the pack's namespace declarations do not read: {e}"))?;
    Ok(spaces
        .into_iter()
        .filter(|ns| HELD.contains(&ns.key.as_str()))
        .map(|mut ns| {
            ns.fields.retain(|f| {
                row_reference_target(&f.r#type).is_some_and(|(target, _)| HELD.contains(&target))
            });
            ns
        })
        .collect())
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

/// A row of the engine's registry. Its `source` is its own qualified name: the engine names the source
/// of every finding, so a finding is put back on its row by that field and never by reading its
/// sentence.
fn row(namespace: &str, id: &str, fields: &Fields) -> (String, RegistryRow) {
    let qualified = format!("{namespace}::{id}");
    let row = RegistryRow {
        slug:      id.to_string(),
        namespace: namespace.to_string(),
        source:    PathBuf::from(&qualified),
        fields:    fields
            .iter()
            .map(|(k, v)| (k.clone(), v.join(", ")))
            .collect(),
    };
    (qualified, row)
}

/// The engine's registry of the store's rows, with `written` laid over them.
fn registry(store: &Store, written: &[Written]) -> Registry {
    let mut rows: BTreeMap<String, RegistryRow> = BTreeMap::new();
    for s in store.states.values() {
        rows.extend([row("ticket_state", &s.id, &s.fields)]);
    }
    for k in store.kinds.values() {
        rows.extend([row("ticket_kind", &k.id, &k.fields)]);
    }
    for t in store.tickets.values() {
        rows.extend([row("ticket", &t.id, &t.fields)]);
    }
    for m in &store.moves {
        rows.extend([row("ticket_move", &m.id, &Written::moved(m).fields)]);
    }
    for w in written {
        rows.extend([row(w.namespace, &w.id, &w.fields)]);
    }
    let mut by_namespace: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (q, r) in &rows {
        by_namespace
            .entry(r.namespace.clone())
            .or_default()
            .push(q.clone());
    }
    Registry {
        rows,
        by_namespace,
        ..Registry::default()
    }
}

/// Every reference among the rows the engine finds pointing nowhere, each as a `Finding` on the row
/// its `source` names, the engine's sentence without the row it starts with.
fn findings(store: &Store, written: &[Written]) -> Vec<Finding> {
    let declared = match declarations() {
        Ok(d) => d,
        Err(e) => {
            return vec![Finding {
                row:     "registry".to_string(),
                message: e,
            }];
        },
    };
    validate_row_references(&registry(store, written), &declared)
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
        })
        .collect()
}

/// Every reference of the committed rows that points nowhere, for `check_store`.
pub fn check(store: &Store) -> Vec<Finding> {
    findings(store, &[])
}

/// Whether the rows about to be written, laid over the store, point only at rows that exist.
///
/// # Errors
///
/// The engine's sentence for the first reference of a written row that points nowhere.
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
/// The engine's sentence for the first of its references that points nowhere.
pub fn refuse_ticket(store: &Store, id: &str) -> Result<(), String> {
    match store.tickets.get(id) {
        Some(t) => refuse(store, &[Written::ticket(id, &t.fields)]),
        None => Err(format!("`{id}` is no ticket")),
    }
}
