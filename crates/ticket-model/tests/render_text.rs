//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A row a maker writes is the text the registry reads back: what differs from what was asked is
//! said by the design and held here, and a refusal is the registry's own sentence.

use mockspace_extra_ticket_model::rules::{NewRequest, new_ticket};
use mockspace_extra_ticket_model::{Fields, Store, render};

const VOCABULARY: &str = r#"
[[ticket_state]]
id = "backlog"
title = "Backlog"
what = "Waiting."
column = 1
needs_holder = false
needs_met = false
closed = false
satisfies = false

[[ticket_kind]]
id = "task"
title = "Task"
what = "A task."
states = ["backlog"]
initial = "backlog"
"#;

fn vocabulary() -> Store {
    Store::from_texts([("v.toml", VOCABULARY)]).unwrap()
}

fn request(title: &str, fields: &[(&str, &[&str])]) -> NewRequest {
    let mut f = Fields::new();
    for (key, values) in fields {
        f.insert(
            (*key).to_string(),
            values.iter().map(|v| (*v).to_string()).collect(),
        );
    }
    NewRequest {
        title: title.into(),
        id: Some("a".into()),
        kind: "task".into(),
        by: "tester".into(),
        at: "2026-11-02T10:00:00Z".into(),
        move_id: "m_a".into(),
        fields: f,
        file: "a.toml".into(),
        ..NewRequest::default()
    }
}

#[test]
fn the_delete_character_is_written_escaped_and_the_text_reads() {
    // Mutation: U+007F is written as it is, which no table file may hold, so the maker writes a
    // file the registry refuses whole.
    assert_eq!(render::quote("a\u{7f}b"), "\"a\\u007fb\"");
    let store = vocabulary();
    let made = new_ticket(&store, &request("a\u{7f}b", &[])).unwrap();
    assert!(!made.text.contains('\u{7f}'), "{:?}", made.text);
    let back = Store::from_texts([("v.toml", VOCABULARY), ("a.toml", made.text.as_str())]).unwrap();
    assert_eq!(back.tickets["a"].one("title"), "a\u{7f}b");
    // THE CONTROL: the other control characters were escaped before.
    assert_eq!(render::quote("a\u{1}b"), "\"a\\u0001b\"");
}

#[test]
fn a_key_that_is_no_bare_key_is_written_quoted_and_the_registry_answers_for_it_by_name() {
    // Mutation: the key is written as it is given, so a key with a space in it is no table file and
    // the registry answers in the parser's sentence, naming no field.
    assert_eq!(render::key_text("rank"), "rank");
    assert_eq!(render::key_text("part-of_2"), "part-of_2");
    for key in ["x y", "x.y", "x\"y", "", "ä"] {
        let mut fields = Fields::new();
        fields.insert(key.to_string(), vec!["v".to_string()]);
        let text = render::row("ticket", "a", &fields);
        let store = Store::from_texts([("v.toml", VOCABULARY), ("a.toml", text.as_str())])
            .unwrap_or_else(|e| panic!("{key:?} is no table file: {e}"));
        let said = store
            .withheld_lines()
            .into_iter()
            .find(|l| l.contains("`ticket::a`"))
            .unwrap_or_else(|| panic!("{key:?}: {:?}", store.withheld));
        assert!(said.contains(&format!("`{key}`")), "{key:?}: {said}");
    }
}

#[test]
fn an_empty_integer_is_refused_and_is_never_read_as_no_rank() {
    // Mutation: an empty value is left out of the row whatever the field's type, so `--rank ""` adds
    // a ticket with no rank.
    let store = vocabulary();
    for field in ["rank", "priority"] {
        let said = new_ticket(&store, &request("One", &[(field, &[""])])).unwrap_err();
        assert!(
            said.contains(&format!("`{field}`")) && said.contains("integer"),
            "{field}: {said}"
        );
    }
    assert!(render::field("ticket", "rank", &[String::new()]).contains("rank = \"\""));
    // THE CONTROLS: an empty value of a field of text is left out, as it was, and a rank is written.
    let made = new_ticket(
        &store,
        &request("One", &[("branch", &[""]), ("rank", &["5"])]),
    )
    .unwrap();
    assert!(!made.text.contains("branch"), "{}", made.text);
    assert_eq!(made.fields["rank"], ["5"]);
}

#[test]
fn what_a_ticket_holds_is_what_was_written_and_not_what_was_asked() {
    // Mutation: the fields of the ticket made are the request's, so an integer asked as `+5` is held
    // as `+5` and the file holds `5`.
    let store = vocabulary();
    let asked: &[(&str, &[&str])] = &[
        ("rank", &["+5"]),
        ("priority", &["007"]),
        ("tags", &["", "x", ""]),
        ("what", &["{{1}}"]),
    ];
    let made = new_ticket(&store, &request("One", asked)).unwrap();
    assert_eq!(made.fields["rank"], ["5"]);
    assert_eq!(made.fields["priority"], ["7"]);
    assert_eq!(made.fields["tags"], ["x"]);
    assert_eq!(made.fields["what"], ["{{ 1 }}"]);
    let back = Store::from_texts([("v.toml", VOCABULARY), ("a.toml", made.text.as_str())]).unwrap();
    assert_eq!(
        back.tickets["a"].fields, made.fields,
        "the file reads back as the fields said"
    );
}
