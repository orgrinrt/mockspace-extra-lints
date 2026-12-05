//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The rows are checked by the typed registry, over the pack's own declarations read whole, and
//! nowhere a second time.

mod common;

#[path = "common/closed.rs"]
mod closed;

use closed::closed;
use common::{open, store};
use mockspace_extra_ticket_model::{Store, rules, schema};

#[test]
fn the_pack_s_declarations_are_read_whole_with_every_type_and_what_is_required() {
    // Mutation: `declarations` cuts a kind to its references, or drops `required`.
    let declared = schema::declarations().expect("the pack's declarations read");
    let ticket = declared.get("ticket").expect("`ticket` is declared");
    let required: Vec<&str> = ticket
        .fields
        .iter()
        .filter(|f| f.required)
        .map(|f| f.name.as_str())
        .collect();
    assert_eq!(required, ["title", "kind"]);
    for (key, field) in [
        ("ticket", "rank"),
        ("ticket", "related"),
        ("ticket_state", "column"),
        ("ticket_move", "at"),
    ] {
        assert!(
            declared.get(key).and_then(|k| k.field(field)).is_some(),
            "`{key}` declares `{field}`"
        );
    }
    for key in schema::HELD {
        assert!(declared.get(key).is_some(), "`{key}` is declared");
    }
}

#[test]
fn the_check_names_a_reference_of_each_typed_field_that_points_nowhere() {
    // Mutation: `check_store` stops handing the registry the rows, so a hand edit passes.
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
    // Mutation: the kind rows are not handed to the registry as rows with fields.
    let texts = [(
        "vocabulary.toml",
        "[[ticket_state]]\nid = \"backlog\"\ntitle = \"Backlog\"\nwhat = \"Not started.\"\ncolumn = 1\nneeds_holder = false\nneeds_met = false\nclosed = false\nsatisfies = false\n\n[[ticket_kind]]\nid = \"task\"\ntitle = \"Task\"\nwhat = \"Work.\"\nstates = [\"backlog\"]\ninitial = \"todo\"\n",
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
