//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A gate's hold read as an edge: every reader of `needs` reads a ticket an open gate holds back as
//! needing that gate, and the edge is written on no ticket.

use mockspace_extra_ticket_model::rules::{self, NewRequest};
use mockspace_extra_ticket_model::{Move, Store, stale, tracks};

const VOCABULARY: &str = r#"
[[ticket_state]]
id = "backlog"
column = 1

[[ticket_state]]
id = "doing"
column = 2
needs_met = true

[[ticket_state]]
id = "done"
column = 3
closed = true
satisfies = true

[[ticket_state]]
id = "dropped"
column = 4
closed = true

[[ticket_kind]]
id = "task"
states = ["backlog", "doing", "done", "dropped"]
initial = "backlog"

[[ticket_kind]]
id = "chore"
states = ["backlog", "doing", "done", "dropped"]
initial = "backlog"
"#;

/// A ticket: its id, its kind, the state it is in, and the lines of its row.
struct Row<'a>(&'a str, &'a str, &'a str, &'a str);

fn store(rows: &[Row<'_>]) -> Store {
    let texts: Vec<(String, String)> = rows
        .iter()
        .map(|Row(id, kind, to, lines)| {
            (
                format!("items/{id}.toml"),
                format!(
                    "[[ticket]]\nid = \"{id}\"\nkind = \"{kind}\"\n{lines}\n\n[[ticket_move]]\nid = \"m_{id}\"\nticket = \"{id}\"\nto = \"{to}\"\nby = \"coord\"\nat = \"2026-11-02T10:00:00Z\"\n"
                ),
            )
        })
        .chain([("vocabulary.toml".to_string(), VOCABULARY.to_string())])
        .collect();
    Store::from_texts(texts.iter().map(|(p, s)| (p.as_str(), s.as_str()))).unwrap()
}

const GATE: &str = "holds_back = [\"task\"]";

fn moved(ticket: &str, to: &str) -> Move {
    Move {
        id:     format!("m2_{ticket}"),
        ticket: ticket.to_string(),
        to:     to.to_string(),
        by:     "coord".to_string(),
        at:     "2026-11-02T11:00:00Z".to_string(),
        holder: String::new(),
        why:    String::new(),
        answer: String::new(),
        picks:  Vec::new(),
    }
}

#[test]
fn a_held_ticket_needs_the_open_gate_after_what_it_names() {
    // Mutation: `needs_of` returns the written `needs` only.
    let s = store(&[
        Row("gate", "chore", "backlog", GATE),
        Row("first", "task", "backlog", ""),
        Row("held", "task", "backlog", "needs = [\"first\"]"),
        Row("other", "chore", "backlog", ""),
    ]);
    assert_eq!(s.needs_of("held"), ["first", "gate"]);
    assert_eq!(
        s.needs_of("other"),
        Vec::<String>::new(),
        "control: a kind the gate does not hold"
    );
}

#[test]
fn a_closed_gate_and_a_gate_s_own_needs_are_no_edge() {
    // Mutation: `Store::holds` keeps a closed gate, or holds what the gate needs through a need.
    let s = store(&[
        Row("shut", "chore", "done", GATE),
        Row(
            "gate",
            "chore",
            "backlog",
            "holds_back = [\"task\"]\nneeds = [\"then\"]",
        ),
        Row("then", "task", "backlog", "needs = [\"first\"]"),
        Row("first", "task", "backlog", ""),
        Row("wall", "task", "backlog", ""),
    ]);
    assert_eq!(s.needs_of("first"), Vec::<String>::new());
    assert_eq!(s.needs_of("then"), ["first"]);
    assert_eq!(
        s.needs_of("wall"),
        ["gate"],
        "control: what the gate does not need is held"
    );
}

#[test]
fn a_gate_s_dependents_are_the_tickets_it_holds() {
    // Mutation: `dependents` reads the written `needs` only, so a gate unblocks nothing.
    let s = store(&[
        Row("gate", "chore", "backlog", GATE),
        Row("a", "task", "backlog", ""),
        Row("b", "task", "backlog", "needs = [\"gate\"]"),
        Row("c", "chore", "backlog", ""),
    ]);
    let mut ids: Vec<&str> = s.dependents("gate").map(|t| t.id.as_str()).collect();
    ids.sort_unstable();
    assert_eq!(
        ids,
        ["a", "b"],
        "the held one and the written one, each once"
    );
}

#[test]
fn a_held_ticket_does_not_move_into_a_state_that_needs_its_needs_met() {
    // Mutation: `check_move` hands `entry` the written `needs` only.
    let s = store(&[Row("gate", "chore", "backlog", GATE), Row("held", "task", "backlog", "")]);
    let err = rules::check_move(&s, &moved("held", "doing")).unwrap_err();
    assert!(err.contains("`gate`"), "{err}");
    let s = store(&[Row("gate", "chore", "done", GATE), Row("held", "task", "backlog", "")]);
    rules::check_move(&s, &moved("held", "doing")).expect("control: the gate is closed");
}

#[test]
fn a_held_ticket_is_not_added_straight_into_doing() {
    // Mutation: `new_ticket` hands `entry` the request's `needs` only.
    let s = store(&[Row("gate", "chore", "backlog", GATE)]);
    let mut r = NewRequest {
        title: "Held".into(),
        kind: "task".into(),
        state: Some("doing".into()),
        by: "coord".into(),
        at: "2026-11-02T11:00:00Z".into(),
        move_id: "m_new".into(),
        ..NewRequest::default()
    };
    let err = rules::new_ticket(&s, &r).unwrap_err();
    assert!(err.contains("`gate`"), "{err}");
    r.kind = "chore".into();
    rules::new_ticket(&s, &r).expect("control: a kind the gate does not hold");
}

#[test]
fn the_check_names_a_held_ticket_in_doing_while_its_gate_is_open() {
    // Mutation: `check_store` reads the written `needs` for a state that needs them met.
    let s = store(&[Row("gate", "chore", "backlog", GATE), Row("held", "task", "doing", "")]);
    let found = rules::check_store(&s);
    assert!(
        found
            .iter()
            .any(|f| f.row == "ticket::held" && f.message.contains("waits on `gate`")),
        "{found:?}"
    );
    let s = store(&[Row("gate", "chore", "done", GATE), Row("held", "task", "doing", "")]);
    assert_eq!(rules::check_store(&s), [], "control: the gate is closed");
}

#[test]
fn two_gates_holding_each_other_s_kind_go_round() {
    // Mutation: the cycle check reads the written `needs` only, so neither gate can ever be taken.
    let s = store(&[
        Row("g1", "chore", "backlog", GATE),
        Row("g2", "task", "backlog", "holds_back = [\"chore\"]"),
    ]);
    let found = rules::check_store(&s);
    assert!(
        found
            .iter()
            .any(|f| f.message.contains("`needs` goes round")),
        "{found:?}"
    );
    let err = rules::check_links(&s, "g2").unwrap_err();
    assert!(err.contains("`needs` would go round"), "{err}");
    let s = store(&[
        Row("g1", "chore", "backlog", GATE),
        Row(
            "g2",
            "task",
            "backlog",
            "holds_back = [\"chore\"]\nneeds = [\"g1\"]",
        ),
    ]);
    rules::check_links(&s, "g2").expect("control: a gate that needs the other is not held by it");
}

#[test]
fn dropping_a_gate_is_not_refused_by_what_it_holds() {
    // Mutation: the closing rule counts the held tickets, so a gate can never be dropped.
    let s = store(&[Row("gate", "chore", "backlog", GATE), Row("held", "task", "backlog", "")]);
    rules::check_move(&s, &moved("gate", "dropped")).expect("dropping the gate ends the hold");
    let s = store(&[
        Row("gate", "chore", "backlog", GATE),
        Row("held", "task", "backlog", "needs = [\"gate\"]"),
    ]);
    let err = rules::check_move(&s, &moved("gate", "dropped")).unwrap_err();
    assert!(
        err.contains("`held`"),
        "control: a written need still refuses it: {err}"
    );
}

#[test]
fn a_step_a_gate_holds_waits_on_the_gate() {
    // Mutation: `tracks` reads a step's written `needs` only.
    let s = store(&[
        Row("gate", "chore", "backlog", GATE),
        Row("line", "chore", "backlog", "shows = \"a result\""),
        Row("step", "task", "backlog", "part_of = \"line\""),
        Row("free", "chore", "backlog", "part_of = \"line\""),
    ]);
    let line = tracks::of(&s).into_iter().find(|t| t.id == "line").unwrap();
    let wait = |id: &str| -> Vec<String> {
        line.steps
            .iter()
            .find(|st| st.id == id)
            .unwrap()
            .waits
            .iter()
            .map(|w| w.on.clone())
            .collect()
    };
    assert_eq!(wait("step"), ["gate"]);
    assert_eq!(
        wait("free"),
        Vec::<String>::new(),
        "control: a kind the gate does not hold"
    );
}

#[test]
fn a_parent_held_by_an_open_gate_is_not_named_left_open() {
    // Mutation: `left_open` reads the written `needs` only, so a held parent reads as forgotten.
    let s = store(&[
        Row("gate", "chore", "backlog", GATE),
        Row("parent", "task", "backlog", ""),
        Row("child", "chore", "done", "part_of = \"parent\""),
    ]);
    assert!(
        !stale::left_open(&s)
            .iter()
            .any(|f| f.row == "ticket::parent"),
        "{:?}",
        stale::left_open(&s)
    );
    let s = store(&[
        Row("gate", "chore", "done", GATE),
        Row("parent", "task", "backlog", ""),
        Row("child", "chore", "done", "part_of = \"parent\""),
    ]);
    assert!(
        stale::left_open(&s)
            .iter()
            .any(|f| f.row == "ticket::parent"),
        "control: with the gate closed it is named: {:?}",
        stale::left_open(&s)
    );
}
