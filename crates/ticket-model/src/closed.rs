//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The rows, the findings and the withheld rows of a closed registry: every refusal of the read put
//! on the row it is about, each row kept or withheld, and each reference to a withheld row said as
//! one.

use std::collections::{BTreeMap, BTreeSet};

use mockspace_registry::{
    Closed,
    Kinds,
    Origin,
    Place,
    Refusal,
    Registry,
    TextRow,
    TextView,
    Value,
    link_target,
    namespace_keys,
    reverse_edges,
    validate,
    validate_row_references,
};

use crate::rules::Finding;
use crate::schema::{HELD, Read, Row, finding, qualified, texts};

/// The rows, the findings and the withheld rows of a closed registry.
///
/// Every refusal of the read about a row of the four namespaces is a finding, and is said by every
/// tool that reads the store: where no row is kept for it, it is among the withheld, by the row's
/// `namespace::id`, or by its kind and the place it is written at where it has no id to name it by.
pub(crate) fn of_closed(closed: &Registry<Closed>, kinds: &Kinds) -> Read {
    let held = |kind: &str| HELD.contains(&kind);
    let mut findings = Vec::new();
    let mut withheld: BTreeMap<String, Vec<Finding>> = BTreeMap::new();

    let mut rows = Vec::new();
    let mut by_place: BTreeMap<(String, u32), String> = BTreeMap::new();
    for r in closed.rows() {
        let id = r.id();
        if *id.origin() != Origin::Own || !held(id.kind()) {
            continue;
        }
        let name = qualified(id.kind(), id.key());
        // the registry answers nothing for an expression and this crate resolves none, so a field it
        // reads as a value is never read as the text of one
        let unresolved = crate::expressions::in_read_fields(id.kind(), &name, &r);
        if !unresolved.is_empty() {
            withheld.entry(name).or_default().extend(unresolved.clone());
            findings.extend(unresolved);
            continue;
        }
        by_place.insert((r.place().file().to_string(), r.place().line()), name);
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
    let kept: BTreeSet<&str> = by_place.values().map(String::as_str).collect();

    // `validate` gives one finding for each refusal, in the order of `closed.refusals()`, which the
    // registry does not promise anywhere: the test `a_finding_is_put_on_the_refusal_it_is_for` holds
    // it, one store with refusals of every kind this crate puts on a row, each finding read against
    // its own refusal
    for (r, f) in closed.refusals().iter().zip(validate(closed)) {
        let Some((kind, key)) = row_of(r).filter(|(k, _)| held(k)) else { continue };
        let f = finding(f, qualified(&kind, &key));
        if !kept.contains(f.row.as_str()) {
            withheld
                .entry(withheld_name(&f))
                .or_default()
                .push(f.clone());
        }
        findings.push(f);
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

/// What a withheld row is named by: its `namespace::id`, or, with no id to name it by, its kind and
/// the place it is written at, so two rows with no id are two.
fn withheld_name(f: &Finding) -> String {
    match &f.place {
        Some(p) if !f.row.contains("::") => format!("{} at {p}", f.row),
        _ => f.row.clone(),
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
        }
        | Refusal::AnswerOfWrongType {
            kind,
            key,
            ..
        }
        | Refusal::UnresolvedExpression {
            kind,
            key,
            ..
        }
        | Refusal::ExpressionCycle {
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
        // a refusal of the declarations, of a source that does not read, of a row of a kind nobody
        // declares, or of a space: none is about a row of the four namespaces
        Refusal::DeclarationUnread {
            ..
        }
        | Refusal::UnknownKey {
            ..
        }
        | Refusal::DuplicateKindKey {
            ..
        }
        | Refusal::MisplacedBound {
            ..
        }
        | Refusal::UnfitValue {
            ..
        }
        | Refusal::UnknownType {
            ..
        }
        | Refusal::FieldWithoutType {
            ..
        }
        | Refusal::ReservedField {
            ..
        }
        | Refusal::UnfitPathField {
            ..
        }
        | Refusal::UnfitNamedField {
            ..
        }
        | Refusal::MalformedKindKey {
            ..
        }
        | Refusal::RootCollision {
            ..
        }
        | Refusal::ReservedName {
            ..
        }
        | Refusal::ShadowsType {
            ..
        }
        | Refusal::ValueNamespaceTarget {
            ..
        }
        | Refusal::Unreadable {
            ..
        }
        | Refusal::UndeclaredKind {
            ..
        }
        | Refusal::UnnamedSpace {
            ..
        }
        | Refusal::SpaceNamedLikeAKind {
            ..
        }
        | Refusal::SpaceNamedLikeARoot {
            ..
        }
        | Refusal::SpaceNamedTwice {
            ..
        } => None,
    }
}

/// The closed registry as text, with a stand-in for each withheld row of the four namespaces, which
/// is said as withheld rather than as missing, and for each row of another kind a row of the four
/// links to: those rows are read and judged by the gate of the project, against its own declarations
/// of them, and are no part of what this crate holds.
///
/// A stand-in is a row of a key and no fields, put in the throwaway view the references are checked
/// in, so that the check finds the row a reference names. It is in that view only: it is no row of
/// the store, no finding is made of it and it leaves this function in nothing but the view. It is
/// needed because the registry's check of a reference says a target it withheld as a row no row
/// declares; once that check says a withheld target as withheld, the stand-in for a withheld row of
/// the four namespaces is no longer needed. The test
/// `a_stand_in_for_a_withheld_row_never_stands_for_a_row_that_does_not_exist` holds that a stand-in
/// never makes a missing row found.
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
    for name in withheld.keys() {
        // a row with no id to name it by is nothing a reference can name
        let Some((kind, key)) = name.split_once("::") else { continue };
        if view.get(name).is_none() {
            stand_in(&mut view, kind, key);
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
