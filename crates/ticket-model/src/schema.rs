//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The rows of the four ticket namespaces as the typed registry reads them.
//!
//! The store's files are gathered through the registry's carrier of table files against the
//! pack's declarations, read whole, and the registry is closed. Every check of a row is the
//! registry's: a field's type, whether it is required, a second row of one id and a reference that
//! points nowhere. This module keeps the rows of the four namespaces that passed, says each row the
//! registry withheld with its reason, and puts every finding back on its row by its place.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use mockspace_registry::{
    Closed,
    Gathering,
    Kinds,
    Layer,
    Origin,
    Place,
    Refusal,
    Registry,
    RegistryFinding,
    Table,
    TextRow,
    TextView,
    Unresolved,
    Value,
    link_target,
    namespace_keys,
    reverse_edges,
    validate,
    validate_row_references,
};

use crate::model::Fields;
use crate::rules::Finding;

/// The pack's declarations of the namespaces, the ones a consumer copies into its `mockspace.toml`.
const DECLARED: &str = include_str!("../../../registry/namespaces.toml");

/// The namespaces this crate holds the rows of.
pub const HELD: [&str; 4] = ["ticket_state", "ticket_kind", "ticket", "ticket_move"];

/// What a refusal of the declarations names them as.
const LABEL: &str = "the pack's namespace declarations";

/// The pack's declarations, read whole by the registry, or its first refusal of them.
///
/// # Errors
///
/// When the declarations do not read, which a test of this crate holds against.
pub fn declarations() -> Result<Kinds, String> {
    let (kinds, refused) = Kinds::from_layers(&[Layer {
        label: LABEL,
        text:  DECLARED,
    }]);
    match refused.first() {
        None => Ok(kinds),
        Some(r) => Err(format!("{LABEL} do not read: {r}")),
    }
}

/// The declarations, read once.
pub(crate) fn declared() -> Result<&'static Kinds, String> {
    static KINDS: OnceLock<Result<Kinds, String>> = OnceLock::new();
    KINDS
        .get_or_init(declarations)
        .as_ref()
        .map_err(Clone::clone)
}

/// One row of the four namespaces that passed every rule of the registry.
pub(crate) struct Row {
    pub namespace: String,
    pub id:        String,
    pub fields:    Fields,
    pub place:     Place,
}

/// What one gather and close of the store's files gives.
pub(crate) struct Read {
    pub rows:     Vec<Row>,
    /// Every finding about a row of the four namespaces, the registry's own and those of a
    /// reference to a withheld row.
    pub findings: Vec<Finding>,
    /// Each row the registry withheld, by `namespace::id`, with the findings that say why.
    pub withheld: BTreeMap<String, Vec<Finding>>,
}

/// A typed value as the list of text a reader of the store asks: a list its members, any other
/// value one.
fn texts(v: &Value<Unresolved>) -> Vec<String> {
    match v.as_list() {
        Some(items) => items.iter().map(|i| i.text()).collect(),
        None => vec![v.text()],
    }
}

/// The row a refusal is about, as its kind and key, where it is about one row: the refusal carries
/// them and is matched on the registry's own enum.
fn row_of(r: &Refusal) -> Option<(String, String)> {
    match r {
        Refusal::MalformedKey {
            kind,
            key,
            ..
        }
        | Refusal::UndeclaredField {
            kind,
            key,
            ..
        }
        | Refusal::DuplicateField {
            kind,
            key,
            ..
        }
        | Refusal::FoldedFieldWritten {
            kind,
            key,
            ..
        }
        | Refusal::WrongType {
            kind,
            key,
            ..
        }
        | Refusal::MissingField {
            kind,
            key,
            ..
        }
        | Refusal::NotInSet {
            kind,
            key,
            ..
        }
        | Refusal::OutOfBounds {
            kind,
            key,
            ..
        }
        | Refusal::MalformedExpression {
            kind,
            key,
            ..
        } => Some((kind.clone(), key.clone())),
        Refusal::DuplicateId {
            id,
            ..
        }
        | Refusal::IdIsABranch {
            id,
            ..
        }
        | Refusal::UnfoldableId {
            id,
            ..
        } => Some((id.kind().to_string(), id.key().to_string())),
        Refusal::MissingId {
            kind,
            ..
        }
        | Refusal::NotRows {
            name: kind,
            ..
        } => Some((kind.clone(), String::new())),
        _ => None,
    }
}

/// A finding of the registry as the pack's, on `row` and at the place the finding carries. Every
/// finding of the registry, a refusal's and a reference's alike, is made a `Finding` here and
/// nowhere else, and its sentence is kept whole.
fn finding(f: RegistryFinding, row: String) -> Finding {
    let place = f
        .source
        .as_ref()
        .map(|s| Place::new(&s.display().to_string(), f.line.unwrap_or(0)));
    Finding {
        row,
        message: f.message,
        place,
    }
}

/// `kind::key`, or the kind alone for a row with no key.
fn qualified(kind: &str, key: &str) -> String {
    if key.is_empty() { kind.to_string() } else { format!("{kind}::{key}") }
}

/// Gathers `files`, each a path and its text, through the registry's carrier against the pack's
/// declarations, closes the registry, and reads the rows of the four namespaces from it.
///
/// # Errors
///
/// When the declarations do not read, or a file is no table file at all, which leaves no store to
/// judge: the registry's sentence, with the file and the line it stopped at.
pub(crate) fn read<'a>(
    files: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Result<Read, String> {
    let kinds = declared()?;
    let mut gathering = Registry::<Gathering>::new(kinds.clone());
    for (path, text) in files {
        gathering.gather(&Origin::Own, &Table, path, text.as_bytes());
    }
    let closed = gathering.close();
    if let Some(r) = closed
        .refusals()
        .iter()
        .find(|r| r.kind() == "unreadable-source")
    {
        return Err(r.to_string());
    }
    Ok(of_closed(&closed, kinds))
}

/// The rows, the findings and the withheld rows of a closed registry.
fn of_closed(closed: &Registry<Closed>, kinds: &Kinds) -> Read {
    let held = |kind: &str| HELD.contains(&kind);
    let mut findings = Vec::new();
    let mut withheld: BTreeMap<String, Vec<Finding>> = BTreeMap::new();
    for (r, f) in closed.refusals().iter().zip(validate(closed)) {
        let Some((kind, key)) = row_of(r).filter(|(k, _)| held(k)) else { continue };
        let f = finding(f, qualified(&kind, &key));
        if closed
            .withheld()
            .any(|w| *w.origin() == Origin::Own && w.kind() == kind && w.key() == key)
        {
            withheld.entry(f.row.clone()).or_default().push(f.clone());
        }
        findings.push(f);
    }

    let mut rows = Vec::new();
    let mut by_place: BTreeMap<(String, u32), String> = BTreeMap::new();
    for r in closed.rows() {
        let id = r.id();
        if *id.origin() != Origin::Own || !held(id.kind()) {
            continue;
        }
        by_place.insert(
            (r.place().file().to_string(), r.place().line()),
            qualified(id.kind(), id.key()),
        );
        rows.push(Row {
            namespace: id.kind().to_string(),
            id:        id.key().to_string(),
            fields:    r
                .fields()
                .iter()
                .map(|(name, v)| (name.clone(), texts(v)))
                .collect(),
            place:     r.place().clone(),
        });
    }

    let view = view_of(closed, kinds, &withheld);
    for f in validate_row_references(&view, kinds) {
        let at = (
            f.source
                .as_ref()
                .map(|s| s.display().to_string())
                .unwrap_or_default(),
            f.line.unwrap_or(0),
        );
        if let Some(row) = by_place.get(&at) {
            findings.push(finding(f, row.clone()));
        }
    }
    findings.extend(withheld_references(&view, kinds, &withheld, &by_place));
    Read {
        rows,
        findings,
        withheld,
    }
}

/// The closed registry as text, with a stand-in for each withheld row of the four namespaces, which
/// is said as withheld rather than as missing, and for each row of another kind a row of the four
/// links to: those rows are read and judged by the gate of the project, against its own declarations
/// of them, and are no part of what this crate holds.
fn view_of(
    closed: &Registry<Closed>,
    kinds: &Kinds,
    withheld: &BTreeMap<String, Vec<Finding>>,
) -> TextView {
    let mut view = TextView::of(closed);
    let stand_in = |view: &mut TextView, kind: &str, key: &str| {
        view.insert(TextRow {
            kind: kind.to_string(),
            key: key.to_string(),
            ..TextRow::default()
        });
    };
    for w in closed.withheld() {
        if *w.origin() == Origin::Own && withheld.contains_key(&qualified(w.kind(), w.key())) {
            stand_in(&mut view, w.kind(), w.key());
        }
    }
    let keys = namespace_keys(kinds);
    let mut others: BTreeSet<(String, String)> = BTreeSet::new();
    for r in closed.rows() {
        if !HELD.contains(&r.id().kind()) {
            continue;
        }
        for v in r.fields().values() {
            let items = v.as_list().map_or_else(|| vec![v], |l| l.iter().collect());
            for item in items {
                let Value::Ref(text) = item else { continue };
                if let Some((kind, key)) = link_target(text, &keys)
                    && !HELD.contains(&kind.as_str())
                {
                    others.insert((kind, key.to_string()));
                }
            }
        }
    }
    for (kind, key) in others {
        if view.get(&qualified(&kind, &key)).is_none() {
            stand_in(&mut view, &kind, &key);
        }
    }
    view
}

/// A finding on each row of the four namespaces that references a withheld row, naming the row and
/// the registry's reason for withholding it.
fn withheld_references(
    view: &TextView,
    kinds: &Kinds,
    withheld: &BTreeMap<String, Vec<Finding>>,
    by_place: &BTreeMap<(String, u32), String>,
) -> Vec<Finding> {
    let places: BTreeMap<&str, (&str, u32)> = by_place
        .iter()
        .map(|((file, line), row)| (row.as_str(), (file.as_str(), *line)))
        .collect();
    let edges = reverse_edges(view, kinds);
    let mut out = Vec::new();
    for (target, reasons) in withheld {
        for citing in edges.get(target).into_iter().flatten() {
            let Some((file, line)) = places.get(citing.as_str()) else { continue };
            let why: Vec<&str> = reasons.iter().map(|r| r.message.as_str()).collect();
            out.push(Finding {
                row:     citing.clone(),
                message: format!(
                    "`{citing}` references `{target}`, which the registry withholds: {}",
                    why.join("; ")
                ),
                place:   Some(Place::new(file, *line)),
            });
        }
    }
    out
}

/// Whether writing `text` to `path`, a file of the store or a new one, may stand: the store's files
/// with it are gathered and closed again, and a finding the store did not already raise as often is
/// the write's.
///
/// # Errors
///
/// The sentence of the first finding the write raises, a finding of the written file first.
pub fn refuse(store: &crate::model::Store, path: &str, text: &str) -> Result<(), String> {
    let after = store.with_text(path, text)?;
    let mut before: BTreeMap<&str, usize> = BTreeMap::new();
    for f in &store.refused {
        *before.entry(f.message.as_str()).or_default() += 1;
    }
    let mut new = Vec::new();
    for f in &after.refused {
        match before.get_mut(f.message.as_str()) {
            Some(n) if *n > 0 => *n -= 1,
            _ => new.push(f),
        }
    }
    let in_written = |f: &&&Finding| f.place.as_ref().is_some_and(|p| p.file() == path);
    match new.iter().find(in_written).or_else(|| new.first()) {
        Some(f) => Err(f.message.clone()),
        None => Ok(()),
    }
}
