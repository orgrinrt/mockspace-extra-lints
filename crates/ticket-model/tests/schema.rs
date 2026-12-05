//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The references the schema states are checked by the registry's engine, over the pack's own
//! declarations of the four namespaces, and nowhere a second time.

mod common;

#[path = "common/closed.rs"]
mod closed;

use closed::closed;
use common::{open, store};
use mockspace_extra_ticket_model::{Store, rules, schema};

#[test]
fn the_pack_s_declarations_give_every_typed_reference_of_the_four_namespaces() {
    // Mutation: `declarations` keeps a field typed as a row of another namespace, or loses one of these.
    let declared = schema::declarations().expect("the pack's declarations read");
    let fields = |key: &str| -> Vec<String> {
        let mut f: Vec<String> = declared
            .get(key)
            .unwrap_or_else(|| panic!("`{key}` is declared"))
            .fields
            .iter()
            .map(|f| f.name.clone())
            .collect();
        f.sort();
        f
    };
    assert_eq!(fields("ticket"), [
        "holds_back",
        "kind",
        "needs",
        "part_of",
        "superseded_by"
    ]);
    assert_eq!(fields("ticket_kind"), ["initial", "states"]);
    assert_eq!(fields("ticket_move"), ["ticket", "to"]);
    assert_eq!(fields("ticket_state"), Vec::<String>::new());
    let shipped: Vec<&str> = declared.bare_roots().collect();
    assert_eq!(
        declared
            .iter()
            .filter(|k| !shipped.contains(&k.name.as_str()))
            .count(),
        4,
        "no namespace beyond the four"
    );
}

#[test]
fn the_check_names_a_reference_of_each_typed_field_that_points_nowhere() {
    // Mutation: `check_store` stops handing the engine the rows, so a hand edit passes.
    let s = store(&[
        open("a", "superseded_by = [\"gone\"]"),
        open("b", "part_of = \"gone\""),
        closed("fine", ""),
    ]);
    let found = rules::check_store(&s);
    for (row, field) in [("ticket::a", "superseded_by"), ("ticket::b", "part_of")] {
        assert!(
            found.iter().any(|f| {
                f.row == row
                    && f.message
                        .contains(&format!("field `{field}` references `ticket::gone`"))
            }),
            "{row} {field}: {found:?}"
        );
    }
    assert!(
        !found.iter().any(|f| f.row == "ticket::fine"),
        "control: a ticket whose references all name rows: {found:?}"
    );
}

#[test]
fn the_check_names_a_kind_whose_initial_state_is_no_row() {
    // Mutation: the kind rows are not handed to the engine as rows with fields.
    let texts = [(
        "vocabulary.toml",
        "[[ticket_state]]\nid = \"backlog\"\ncolumn = 1\n\n[[ticket_kind]]\nid = \"task\"\nstates = [\"backlog\"]\ninitial = \"todo\"\n",
    )];
    let s = Store::from_texts(texts.iter().copied()).unwrap();
    let found = rules::check_store(&s);
    assert!(
        found.iter().any(|f| {
            f.row == "ticket_kind::task"
                && f.message
                    .contains("field `initial` references `ticket_state::todo`")
        }),
        "{found:?}"
    );
}

#[test]
fn the_check_names_a_reference_no_id_can_be_by_the_type_of_its_field() {
    // Mutation: the rows are not gathered through the typed registry, so a value that is no id is
    // named as a malformed reference in a sentence of its own, or not at all.
    let s = store(&[
        open("a", "needs = [\"Not An Id\"]"),
        open("b", ""),
        open("c", "needs = [\"b\"]"),
    ]);
    let found = rules::check_store(&s);
    assert!(
        found.iter().any(|f| {
            f.row == "ticket::a"
                && f.message.contains("\"Not An Id\"")
                && f.message
                    .contains("`ticket[]` field `needs`, which is no value of that type")
        }),
        "{found:?}"
    );
    assert!(
        !found.iter().any(|f| f.row == "ticket::c"),
        "control: a ticket whose reference is an id of a row: {found:?}"
    );
}
