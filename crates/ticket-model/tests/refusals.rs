//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! Every refusal of the read is said, whether a row was kept for it or not, and an unresolved
//! expression in a field a rule reads is refused by name.

use mockspace_extra_ticket_model::{Store, rules};

const STATE: &[(&str, &str)] = &[
    ("title", "\"Backlog\""),
    ("what", "\"Waiting.\""),
    ("column", "1"),
    ("needs_holder", "false"),
    ("needs_met", "false"),
    ("closed", "false"),
    ("satisfies", "false"),
];
const KIND: &[(&str, &str)] = &[
    ("title", "\"Task\""),
    ("what", "\"A task.\""),
    ("states", "[\"backlog\"]"),
    ("initial", "\"backlog\""),
];
const TICKET: &[(&str, &str)] = &[("title", "\"One\""), ("kind", "\"task\"")];
const MOVE: &[(&str, &str)] = &[
    ("ticket", "\"one\""),
    ("to", "\"backlog\""),
    ("by", "\"tester\""),
    ("at", "\"2026-11-02T10:00:00Z\""),
];

/// A row of `namespace` with the base fields, each replaced by the value in `over` that names it and
/// the rest of `over` added.
fn row(namespace: &str, id: &str, base: &[(&str, &str)], over: &[(&str, &str)]) -> String {
    let mut out = format!("[[{namespace}]]\nid = \"{id}\"\n");
    for (key, value) in base {
        let value = over
            .iter()
            .find(|(k, _)| k == key)
            .map_or(*value, |(_, v)| *v);
        out.push_str(&format!("{key} = {value}\n"));
    }
    for (key, value) in over {
        if !base.iter().any(|(k, _)| k == key) {
            out.push_str(&format!("{key} = {value}\n"));
        }
    }
    out
}

/// The vocabulary of one state and one kind, with a ticket and its move.
fn vocabulary() -> String {
    format!(
        "{}\n{}\n",
        row("ticket_state", "backlog", STATE, &[]),
        row("ticket_kind", "task", KIND, &[])
    )
}

fn store(files: &[(&str, &str)]) -> Store {
    Store::from_texts(files.iter().copied()).unwrap()
}

#[test]
fn a_row_with_no_id_a_key_that_is_no_name_and_a_table_for_rows_are_each_said_as_withheld() {
    // Mutation: a refusal the registry gives for which it withholds no row by an id is put among the
    // findings alone, so every tool that prints the withheld lines says nothing of the row.
    let vocab = vocabulary();
    let cases = [
        (
            "no id",
            "[[ticket]]\ntitle = \"One\"\nkind = \"task\"\n",
            "`ticket at a.toml:1` is withheld by the registry: a row of `ticket` has no `id`",
            "ticket",
        ),
        (
            "a key that is no name",
            "[[ticket]]\nid = \"A-B\"\ntitle = \"One\"\nkind = \"task\"\n",
            "`ticket::A-B` is withheld by the registry: ",
            "ticket::A-B",
        ),
        (
            "a table for rows",
            "[ticket]\nid = \"one\"\ntitle = \"One\"\nkind = \"task\"\n",
            "`ticket at a.toml:1` is withheld by the registry: `ticket` is no array of tables",
            "ticket",
        ),
    ];
    for (label, text, said, on) in cases {
        let s = store(&[("v.toml", &vocab), ("a.toml", text)]);
        assert!(
            s.withheld_lines().iter().any(|l| l.starts_with(said)),
            "{label}: {:?}",
            s.withheld_lines()
        );
        assert!(s.tickets.is_empty(), "{label}: no row is kept");
        assert!(
            rules::check_store(&s).iter().any(|f| f.row == on),
            "{label}: the check says it as well, on `{on}`: {:?}",
            rules::check_store(&s)
        );
    }
    // THE CONTROL: a store that holds none says nothing, here or by the check.
    let clean = store(&[
        ("v.toml", &vocab),
        ("a.toml", &row("ticket", "one", TICKET, &[])),
        ("m.toml", &row("ticket_move", "m1", MOVE, &[])),
    ]);
    assert!(clean.withheld_lines().is_empty());
    assert!(
        rules::check_store(&clean).is_empty(),
        "{:?}",
        rules::check_store(&clean)
    );
}

#[test]
fn two_rows_with_no_id_are_two_lines_each_naming_its_file_and_line() {
    // Mutation: the withheld rows with no id are kept under their kind alone, so two collapse to one.
    let none = "[[ticket_move]]\nticket = \"one\"\n";
    let s = store(&[("c.toml", none), ("d.toml", none)]);
    let lines = s.withheld_lines();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines.iter().any(|l| l.contains("c.toml:1")), "{lines:?}");
    assert!(lines.iter().any(|l| l.contains("d.toml:1")), "{lines:?}");
}

#[test]
fn a_move_citing_a_row_with_no_id_is_refused_by_the_check_and_the_row_is_said_beside_it() {
    // Mutation: the row with no id is said nowhere, so the move reads as one of a ticket never written.
    let vocab = vocabulary();
    let s = store(&[
        ("v.toml", &vocab),
        ("a.toml", "[[ticket]]\ntitle = \"One\"\nkind = \"task\"\n"),
        ("m.toml", &row("ticket_move", "m1", MOVE, &[])),
    ]);
    assert!(
        s.withheld_lines()
            .iter()
            .any(|l| l.contains("a row of `ticket` has no `id`")),
        "{:?}",
        s.withheld_lines()
    );
    let said = rules::check_store(&s);
    assert!(
        said.iter()
            .any(|f| f.message.contains("which no row declares")),
        "{said:?}"
    );
}

/// A store of the vocabulary, a ticket and a move, one row of `namespace` with `field` holding the
/// expression, and the sentence the store withholds that row with.
fn with_expression(namespace: &str, field: &str, written: &str) -> (Store, String, String) {
    let (id, base): (&str, &[(&str, &str)]) = match namespace {
        "ticket_state" => ("backlog", STATE),
        "ticket_kind" => ("task", KIND),
        "ticket" => ("one", TICKET),
        _ => ("m1", MOVE),
    };
    let over = [(field, written)];
    let state = row(
        "ticket_state",
        "backlog",
        STATE,
        if namespace == "ticket_state" { &over } else { &[] },
    );
    let kind = row(
        "ticket_kind",
        "task",
        KIND,
        if namespace == "ticket_kind" { &over } else { &[] },
    );
    let ticket = row(
        "ticket",
        "one",
        TICKET,
        if namespace == "ticket" { &over } else { &[] },
    );
    let moved = row(
        "ticket_move",
        "m1",
        MOVE,
        if namespace == "ticket_move" { &over } else { &[] },
    );
    let _ = base;
    let text = format!("{state}\n{kind}\n{ticket}\n{moved}");
    let s = store(&[("all.toml", &text)]);
    let name = format!("{namespace}::{id}");
    let why = s
        .withheld
        .get(&name)
        .map(|f| {
            f.iter()
                .map(|f| f.message.clone())
                .collect::<Vec<_>>()
                .join("; ")
        })
        .unwrap_or_default();
    (s, name, why)
}

/// Each field a rule reads as a value, by namespace, and an expression written as the whole value.
const READ_AS_A_VALUE: &[(&str, &str)] = &[
    ("ticket_state", "column"),
    ("ticket_state", "needs_holder"),
    ("ticket_state", "needs_met"),
    ("ticket_state", "closed"),
    ("ticket_state", "satisfies"),
    ("ticket_kind", "states"),
    ("ticket_kind", "initial"),
    ("ticket_kind", "requires"),
    ("ticket_kind", "satisfied_by"),
    ("ticket", "kind"),
    ("ticket", "needs"),
    ("ticket", "part_of"),
    ("ticket", "superseded_by"),
    ("ticket", "holds_back"),
    ("ticket", "related"),
    ("ticket", "repos"),
    ("ticket", "branch"),
    ("ticket", "set"),
    ("ticket", "choice"),
    ("ticket", "options"),
    ("ticket", "priority"),
    ("ticket", "rank"),
    ("ticket", "shows"),
    ("ticket", "contracts"),
    ("ticket", "tags"),
    ("ticket", "session"),
    ("ticket_move", "ticket"),
    ("ticket_move", "to"),
    ("ticket_move", "by"),
    ("ticket_move", "at"),
    ("ticket_move", "holder"),
    ("ticket_move", "picks"),
];

#[test]
fn an_unresolved_expression_in_a_field_a_rule_reads_withholds_the_row_by_name() {
    // Mutation: the text of the expression is read as the value, so a column of `{{ 1 }}` is place 0
    // and a rank of `{{ 3 }}` is no rank, with no finding.
    for (namespace, field) in READ_AS_A_VALUE {
        let (s, name, why) = with_expression(namespace, field, "\"{{ ticket }}\"");
        assert!(
            why.contains(&format!("`{field}`")) && why.contains("{{ ticket }}"),
            "{namespace} {field}: {why:?} {:?}",
            s.withheld
        );
        assert!(
            why.contains("unresolved expression"),
            "{namespace} {field}: said in this crate's sentence, not the registry's: {why}"
        );
        assert!(
            s.withheld.contains_key(&name),
            "{name}: the row is withheld by its name"
        );
    }
}

#[test]
fn an_expression_is_withheld_in_the_sentence_that_names_the_row_the_field_and_the_expression() {
    let (s, _, why) = with_expression("ticket_state", "column", "\"{{1}}\"");
    assert!(s.states.is_empty(), "no state of place 0 is made");
    assert_eq!(
        why,
        "`ticket_state::backlog` holds the unresolved expression `{{ 1 }}` in its field `column`, \
         which is read as a value and never as an expression: write the value itself"
    );
    let (s, _, why) = with_expression("ticket", "rank", "\"{{ 3 }}\"");
    assert!(
        why.contains("`ticket::one`") && why.contains("`rank`"),
        "{why}"
    );
    assert!(!s.tickets.contains_key("one"));
    // THE CONTROL: the same field written as the value it is read as is kept.
    let (s, _, why) = with_expression("ticket", "rank", "3");
    assert!(why.is_empty(), "{why}");
    assert_eq!(s.tickets["one"].rank(), Some(3));
}

#[test]
fn an_expression_in_a_field_kept_as_text_is_kept_as_written() {
    // THE CONTROL of the above: a title is display text and an expression in it is the text it is.
    let (s, _, why) = with_expression("ticket", "title", "\"{{ ticket }}\"");
    assert!(why.is_empty(), "{why}");
    assert_eq!(s.tickets["one"].one("title"), "{{ ticket }}");
}

#[test]
fn a_ticket_needing_a_ticket_withheld_for_an_expression_is_said_as_citing_a_withheld_row() {
    let vocab = vocabulary();
    let texts = format!(
        "{}\n{}\n{}",
        row("ticket", "held", TICKET, &[("rank", "\"{{ 3 }}\"")]),
        row("ticket", "other", TICKET, &[("needs", "[\"held\"]")]),
        row("ticket_move", "m1", MOVE, &[("ticket", "\"other\"")]),
    );
    let s = store(&[("v.toml", &vocab), ("a.toml", &texts)]);
    assert!(s.tickets.contains_key("other") && !s.tickets.contains_key("held"));
    assert!(
        s.refused.iter().any(|f| {
            f.row == "ticket::other"
                && f.message
                    .contains("`ticket::held`, which the registry withholds")
        }),
        "{:?}",
        s.refused
    );
}

/// A store of rows each refused for another reason: the findings are put on their own rows.
fn several_refusals() -> Store {
    let vocab = vocabulary();
    let rows = [
        row("ticket", "a_wrong", TICKET, &[("rank", "\"soon\"")]),
        "[[ticket]]\nid = \"b_missing\"\ntitle = \"B\"\n".to_string(),
        row("ticket", "c_undeclared", TICKET, &[(
            "nothing_here",
            "\"x\"",
        )]),
        row("ticket", "d_expression", TICKET, &[("rank", "\"{{ ( }}\"")]),
        row("ticket", "e_twice", TICKET, &[]),
        row("ticket", "e_twice", TICKET, &[]),
        row("ticket", "F-G", TICKET, &[]),
        "[[ticket]]\ntitle = \"no id\"\nkind = \"task\"\n".to_string(),
        row("ticket", "h_unknown_kind", TICKET, &[(
            "kind",
            "\"nothing\"",
        )]),
    ];
    let text = rows.join("\n");
    store(&[("v.toml", &vocab), ("a.toml", &text)])
}

#[test]
fn a_finding_is_put_on_the_refusal_it_is_for() {
    // Mutation: the findings of the registry come in another order than its refusals, so each is put
    // on the row of the refusal beside it and a row is said to hold another row's fault.
    let s = several_refusals();
    let said = |row: &str| -> String {
        s.refused
            .iter()
            .filter(|f| f.row == row)
            .map(|f| f.message.clone())
            .collect::<Vec<_>>()
            .join("; ")
    };
    assert!(
        said("ticket::a_wrong").contains("`rank`") && said("ticket::a_wrong").contains("\"soon\"")
    );
    assert!(said("ticket::b_missing").contains("leaves out its required field `kind`"));
    assert!(said("ticket::c_undeclared").contains("nothing_here"));
    assert!(said("ticket::d_expression").contains("`rank`"));
    assert!(said("ticket::e_twice").contains("is read more than once"));
    assert!(said("ticket::F-G").contains("is no path of names"));
    assert!(said("ticket").contains("has no `id`"));
    assert!(
        said("ticket::h_unknown_kind").contains("ticket_kind::nothing"),
        "{}",
        said("ticket::h_unknown_kind")
    );
    // each sentence is on its own row alone
    assert!(!said("ticket::b_missing").contains("nothing_here"));
    assert!(!said("ticket::c_undeclared").contains("leaves out"));
    assert!(!said("ticket::a_wrong").contains("more than once"));
}

#[test]
fn a_stand_in_for_a_withheld_row_never_stands_for_a_row_that_does_not_exist() {
    // Mutation: the stand-in of a withheld row is left in the view the references are read in, as a
    // row of every key of its namespace, so a link to a row nobody wrote is found.
    let vocab = vocabulary();
    let texts = format!(
        "{}\n{}\n{}",
        row("ticket", "held", TICKET, &[("rank", "\"soon\"")]),
        row("ticket", "needy", TICKET, &[
            ("needs", "[\"held\", \"ghost\"]"),
            ("related", "[\"tenet::nobody\"]",)
        ]),
        row("ticket_move", "m1", MOVE, &[("ticket", "\"needy\"")]),
    );
    let s = store(&[("v.toml", &vocab), ("a.toml", &texts)]);
    let on_needy: Vec<&str> = s
        .refused
        .iter()
        .filter(|f| f.row == "ticket::needy")
        .map(|f| f.message.as_str())
        .collect();
    assert!(
        on_needy
            .iter()
            .any(|m| m.contains("`ticket::held`, which the registry withholds")),
        "the withheld row is said as withheld: {on_needy:?}"
    );
    assert!(
        on_needy
            .iter()
            .any(|m| m.contains("`ticket::ghost`, which no row declares")),
        "a row nobody wrote is still said as missing: {on_needy:?}"
    );
    assert!(
        !on_needy.iter().any(|m| m.contains("tenet::nobody")),
        "a link to a row of another kind is left to the gate of the project: {on_needy:?}"
    );
    assert!(!s.tickets.contains_key("held") && !s.tickets.contains_key("ghost"));
    assert!(s.tickets.contains_key("needy"));
    // a move of the missing ticket is no move of a stand-in
    let ghost = format!(
        "{vocab}\n{}",
        row("ticket_move", "m2", MOVE, &[("ticket", "\"ghost\"")])
    );
    let s = store(&[("v.toml", &ghost)]);
    assert!(
        s.refused
            .iter()
            .any(|f| f.message.contains("`ticket::ghost`, which no row declares")),
        "{:?}",
        s.refused
    );
}
