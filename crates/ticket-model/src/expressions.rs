//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The fields a rule of this crate reads as a value, where an unresolved expression is refused.
//!
//! The registry types a value written as one pair of double braces as an expression to be answered
//! later and refuses nothing, whatever the field is declared to hold. This crate never resolves
//! one, so a rule reading such a field would read the text of the expression as the value: a column
//! of `{{ 1 }}` as a place on the board, a rank of `{{ 3 }}` as no rank. A row holding an
//! expression in one of those fields is withheld with a sentence naming the row, the field and the
//! expression. A field of display text is kept as the text it is written as, expression or not.

use mockspace_registry::{Place, RowRef, Unresolved, Value};

use crate::rules::Finding;

/// For each namespace, the fields a rule reads as a value, which are never read as text. Every other
/// field a namespace declares is display text, kept as written, and a test holds the two to the
/// declarations.
pub(crate) const READ: [(&str, &[&str]); 4] = [
    ("ticket_state", &[
        "column",
        "needs_holder",
        "needs_met",
        "closed",
        "satisfies",
    ]),
    ("ticket_kind", &[
        "states",
        "initial",
        "requires",
        "satisfied_by",
    ]),
    ("ticket", &[
        "kind",
        "needs",
        "part_of",
        "superseded_by",
        "holds_back",
        "related",
        "repos",
        "branch",
        "set",
        "choice",
        "options",
        "priority",
        "rank",
        "shows",
        "contracts",
        "tags",
        "session",
    ]),
    ("ticket_move", &[
        "ticket", "to", "by", "at", "holder", "picks",
    ]),
];

/// The expressions a value holds, each as it is written in its braces, a list's members each.
fn written(v: &Value<Unresolved>) -> Vec<String> {
    if v.as_expr().is_some() {
        return vec![v.text()];
    }
    v.as_list()
        .map_or_else(Vec::new, |items| items.iter().flat_map(written).collect())
}

/// One finding for each unresolved expression `row` holds in a field its namespace has read as a
/// value, on `qualified`, at the place of the row.
pub(crate) fn in_read_fields(namespace: &str, qualified: &str, row: &RowRef<'_>) -> Vec<Finding> {
    let Some((_, fields)) = READ.iter().find(|(n, _)| *n == namespace) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (name, value) in row.fields() {
        if !fields.contains(&name.as_str()) {
            continue;
        }
        for expression in written(value) {
            out.push(Finding {
                row:     qualified.to_string(),
                message: format!(
                    "`{qualified}` holds the unresolved expression `{expression}` in its field \
                     `{name}`, which is read as a value and never as an expression: write the \
                     value itself"
                ),
                place:   Some(Place::new(row.place().file(), row.place().line())),
            });
        }
    }
    out
}

#[cfg(test)]
#[path = "expressions_tests.rs"]
mod tests;
