//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The rows are read by the registry, against the pack's declarations whole: a value of the wrong
//! shape and a required field left out are refused by the check of the store and by a maker, in the
//! registry's own sentence. The sentence each test expects is the one the registry gives the same
//! text, gathered here through the registry with the same declarations, so nothing is quoted twice.

use mockspace_extra_ticket_model::rules::{self, NewRequest};
use mockspace_extra_ticket_model::{Fields, Store};
use mockspace_registry::{Gathering, Kinds, Layer, Origin, Registry, Table, validate};

const DECLARED: &str = include_str!("../../../registry/namespaces.toml");

/// A board of two states and a task kind, every row whole.
const VOCABULARY: &str = r#"
[[ticket_state]]
id = "backlog"
title = "Backlog"
what = "Not started."
column = 1
needs_holder = false
needs_met = false
closed = false
satisfies = false

[[ticket_state]]
id = "done"
title = "Done"
what = "Finished."
column = 2
needs_holder = false
needs_met = false
closed = true
satisfies = true

[[ticket_kind]]
id = "task"
title = "Task"
what = "A piece of work."
states = ["backlog", "done"]
initial = "backlog"

[[ticket]]
id = "b"
title = "B"
kind = "task"

[[ticket_move]]
id = "m_b"
ticket = "b"
to = "backlog"
by = "coord"
at = "2026-11-02T10:00:00Z"
"#;

/// What the registry says of `text`, read beside the vocabulary under `path`: every refusal's
/// sentence without its place, as a finding of it carries it.
fn registry_says(path: &str, text: &str) -> Vec<String> {
    let (kinds, refused) = Kinds::from_layers(&[Layer {
        label: "declarations",
        text:  DECLARED,
    }]);
    assert!(refused.is_empty(), "the declarations read: {refused:?}");
    let mut reg = Registry::<Gathering>::new(kinds);
    reg.gather(
        &Origin::Own,
        &Table,
        "vocabulary.toml",
        VOCABULARY.as_bytes(),
    );
    reg.gather(&Origin::Own, &Table, path, text.as_bytes());
    validate(&reg.close())
        .into_iter()
        .map(|f| f.message)
        .collect()
}

fn store_with(text: &str) -> Store {
    Store::from_texts([("vocabulary.toml", VOCABULARY), ("a.toml", text)]).expect("the store reads")
}

fn row_a(lines: &str) -> String {
    format!(
        "[[ticket]]\nid = \"a\"\ntitle = \"A\"\n{lines}\n\n[[ticket_move]]\nid = \"m_a\"\nticket = \"a\"\nto = \"backlog\"\nby = \"coord\"\nat = \"2026-11-02T10:00:00Z\"\n"
    )
}

/// The check of the store gives the registry's sentence for the row, every one of them.
fn refused_in_the_store(lines: &str) {
    let text = row_a(lines);
    let said = registry_says("a.toml", &text);
    assert!(!said.is_empty(), "the registry refuses `{lines}`");
    let found: Vec<String> = rules::check_store(&store_with(&text))
        .into_iter()
        .map(|f| f.message)
        .collect();
    for s in &said {
        assert!(
            found.contains(s),
            "`{lines}`: the check says {found:#?}, the registry {s:?}"
        );
    }
}

#[test]
fn a_list_field_written_as_one_string_is_refused_in_the_store() {
    refused_in_the_store("kind = \"task\"\nneeds = \"b\"");
}

#[test]
fn a_one_row_field_written_as_a_list_is_refused_in_the_store() {
    refused_in_the_store("kind = \"task\"\npart_of = [\"b\"]");
}

#[test]
fn a_list_of_lists_is_refused_in_the_store() {
    refused_in_the_store("kind = \"task\"\nneeds = [[\"b\"]]");
}

#[test]
fn a_table_in_a_list_field_is_refused_in_the_store() {
    refused_in_the_store("kind = \"task\"\nneeds = { x = \"b\" }");
}

#[test]
fn a_ticket_with_no_kind_is_refused_in_the_store() {
    refused_in_the_store("what = \"no kind\"");
}

fn request(fields: &[(&str, &[&str])]) -> NewRequest {
    let mut f = Fields::new();
    for (k, v) in fields {
        f.insert(
            (*k).to_string(),
            v.iter().map(|s| (*s).to_string()).collect(),
        );
    }
    NewRequest {
        title: "A".into(),
        id: Some("a".into()),
        kind: "task".into(),
        by: "coord".into(),
        at: "2026-11-02T10:00:00Z".into(),
        move_id: "m_a".into(),
        fields: f,
        ..NewRequest::default()
    }
}

/// A maker refuses the row it would write with the registry's sentence for the text it renders.
fn refused_by_a_maker(r: &NewRequest, written: &str) {
    let said = registry_says("a.toml", written);
    assert!(!said.is_empty(), "the registry refuses {written}");
    let store = Store::from_texts([("vocabulary.toml", VOCABULARY)]).expect("the store reads");
    let refusal = rules::new_ticket(&store, r).expect_err("the maker refuses it");
    assert!(
        said.contains(&refusal),
        "the maker says {refusal:?}, the registry {said:#?}"
    );
}

#[test]
fn a_maker_writing_two_parents_is_refused_by_the_registry() {
    refused_by_a_maker(
        &request(&[("part_of", &["b", "c"])]),
        "[[ticket]]\nid = \"a\"\ntitle = \"A\"\nkind = \"task\"\npart_of = [\"b\", \"c\"]\n",
    );
}

#[test]
fn a_maker_writing_no_kind_is_refused_by_the_registry() {
    let mut r = request(&[]);
    r.kind = String::new();
    refused_by_a_maker(&r, "[[ticket]]\nid = \"a\"\ntitle = \"A\"\n");
}

#[test]
fn a_maker_writing_a_rank_that_is_no_number_is_refused_by_the_registry() {
    refused_by_a_maker(
        &request(&[("rank", &["first"])]),
        "[[ticket]]\nid = \"a\"\ntitle = \"A\"\nkind = \"task\"\nrank = \"first\"\n",
    );
}

/// Two parents make `c` withheld; `a` needs it.
const WITHHELD: &str = "[[ticket]]\nid = \"c\"\ntitle = \"C\"\nkind = \"task\"\npart_of = [\"b\", \"b\"]\n\n[[ticket_move]]\nid = \"m_c\"\nticket = \"c\"\nto = \"backlog\"\nby = \"coord\"\nat = \"2026-11-02T10:00:00Z\"\n";

#[test]
fn a_reference_to_a_withheld_row_says_it_is_withheld_and_why() {
    let text = format!("{}\n{WITHHELD}", row_a("kind = \"task\"\nneeds = [\"c\"]"));
    let found = rules::check_store(&store_with(&text));
    let on_a: Vec<&str> = found
        .iter()
        .filter(|f| f.row == "ticket::a")
        .map(|f| f.message.as_str())
        .collect();
    let reason = registry_says("a.toml", WITHHELD);
    assert!(
        on_a.iter()
            .any(|m| m.contains("withholds") && m.contains(&reason[0])),
        "the finding on `a` says `c` is withheld and why: {found:#?}"
    );
}

#[test]
fn a_withheld_row_gives_no_row_and_what_names_it_stays_and_is_said() {
    // Mutation: a row that references a withheld row is withheld too, or the move of a withheld
    // ticket is read as a move of no ticket.
    let text = format!("{}\n{WITHHELD}", row_a("kind = \"task\"\nneeds = [\"c\"]"));
    let s = store_with(&text);
    assert!(
        !s.tickets.contains_key("c"),
        "the withheld ticket gives no row"
    );
    assert!(s.tickets.contains_key("a"), "a ticket naming it stays");
    assert!(
        s.moves.iter().any(|m| m.id == "m_c"),
        "the move of it stays, its ticket said as withheld"
    );
    assert_eq!(s.withheld.keys().collect::<Vec<_>>(), ["ticket::c"]);
    let found = rules::check_store(&s);
    for row in ["ticket::a", "ticket_move::m_c"] {
        assert!(
            found.iter().any(|f| {
                f.row == row
                    && f.message
                        .contains("references `ticket::c`, which the registry withholds")
            }),
            "{row}: {found:#?}"
        );
    }
    assert!(
        !found
            .iter()
            .any(|f| f.message.contains("which no row declares")),
        "a withheld row is said as withheld, never as missing: {found:#?}"
    );
    assert_eq!(s.withheld_lines(), [format!(
        "`ticket::c` is withheld by the registry: {}",
        registry_says("a.toml", WITHHELD)[0]
    )]);
}

#[test]
fn each_refusal_is_put_back_on_its_own_row_where_several_are_bad() {
    // Mutation: a finding is put on the row before or after it, or on the file alone.
    let one = "[[ticket]]\nid = \"x\"\ntitle = \"X\"\nkind = \"task\"\nrank = \"soon\"\n\n[[ticket]]\nid = \"y\"\ntitle = \"Y\"\n\n[[ticket]]\nid = \"z\"\ntitle = \"Z\"\nkind = \"task\"\n";
    let two = "[[ticket]]\nid = \"w\"\ntitle = \"W\"\nkind = \"task\"\nneeds = \"z\"\n";
    let s =
        Store::from_texts([("vocabulary.toml", VOCABULARY), ("one.toml", one), ("two.toml", two)])
            .expect("the store reads");
    let placed: Vec<(String, String, u32)> = rules::check_store(&s)
        .into_iter()
        .filter_map(|f| {
            let p = f.place?;
            Some((f.row, p.file().to_string(), p.line()))
        })
        .collect();
    for want in [
        ("ticket::x", "one.toml", 1),
        ("ticket::y", "one.toml", 7),
        ("ticket::w", "two.toml", 1),
    ] {
        assert!(
            placed.contains(&(want.0.to_string(), want.1.to_string(), want.2)),
            "{want:?}: {placed:#?}"
        );
    }
    assert!(
        !placed.iter().any(|(row, ..)| row == "ticket::z"),
        "control: `z` is whole: {placed:#?}"
    );
}

#[test]
fn a_maker_is_refused_for_its_own_value_of_the_wrong_type_and_writes_what_was_checked() {
    // Mutation: the maker checks a text other than the one it gives to write.
    let store = Store::from_texts([("vocabulary.toml", VOCABULARY)]).expect("the store reads");
    let made = rules::new_ticket(&store, &request(&[("rank", &["3"]), ("needs", &["b"])]))
        .expect("a whole ticket is made");
    assert!(
        registry_says("a.toml", &made.text).is_empty(),
        "{}",
        made.text
    );
    assert!(
        made.text.contains("\nneeds = [\"b\"]\n") && made.text.contains("\nrank = 3\n"),
        "{}",
        made.text
    );
    let err = rules::new_ticket(&store, &request(&[("priority", &["soon"])])).unwrap_err();
    assert_eq!(
        err,
        "`ticket::a` holds `\"soon\"` in its `integer` field `priority`, which is no value of that type"
    );
}
