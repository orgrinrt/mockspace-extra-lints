//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! `holds_back`: a ticket naming the kinds of ticket nothing takes next while it is open. When it
//! closes, the work it held back is free again.

use crate::testkit::Scratch;
use crate::{load, view};

const LATER: &str = "2026-10-23T13:00:00Z";

fn next_ids(s: &Scratch) -> Vec<String> {
    let store = load(&s.root).unwrap();
    let mut ids: Vec<String> = view::next(
        &store,
        &planning::Plan::default(),
        &view::Filter::default(),
        &crate::testkit::Branches::default(),
    )
    .into_iter()
    .map(|r| r.id)
    .collect();
    ids.sort();
    ids
}

#[test]
fn an_open_ticket_holding_back_tasks_and_jobs_keeps_every_one_out_of_next_until_it_closes() {
    let s = Scratch::new();
    let wall = s.add_as("A wall", "task", Some("ready"), "", &[]).unwrap();
    let roof = s
        .add_as("A roof", "task", Some("backlog"), "", &[])
        .unwrap();
    // control first: with no gate both are free work, so a missing hold would show here
    let mut free = vec![wall.clone(), roof.clone()];
    free.sort();
    assert_eq!(next_ids(&s), free);
    let gate = s
        .add_as("The upstream is ready", "task", Some("waiting"), "op", &[(
            "holds_back",
            &["task", "job"],
        )])
        .unwrap();
    assert_eq!(
        next_ids(&s),
        Vec::<String>::new(),
        "an open gate holds back every task"
    );
    s.mv(&gate, "done", None, LATER).unwrap();
    assert_eq!(next_ids(&s), free, "a closed gate holds nothing back");
}

#[test]
fn a_gate_holds_back_only_the_kinds_it_names() {
    let s = Scratch::new();
    let wall = s.add_as("A wall", "task", Some("ready"), "", &[]).unwrap();
    s.add_as("Jobs wait", "task", Some("waiting"), "op", &[(
        "holds_back",
        &["job"],
    )])
    .unwrap();
    assert_eq!(next_ids(&s), [wall], "a task passes a gate on jobs");
}

#[test]
fn a_kind_no_registry_has_is_refused_in_holds_back() {
    let s = Scratch::new();
    let err = s
        .add_as("Gate", "task", Some("waiting"), "op", &[("holds_back", &[
            "chore",
        ])])
        .unwrap_err();
    assert!(
        err.contains("`holds_back`") && err.contains("`ticket_kind::chore`"),
        "{err}"
    );
}

#[test]
fn a_move_writing_holds_back_is_refused_a_kind_no_registry_has() {
    // Mutation: the move path runs only `check_links` and `check_branch`, and `check_links` never
    // reads `holds_back`, so a move writes a kind that does not exist.
    let s = Scratch::new();
    let gate = s
        .add_as("Gate", "task", Some("waiting"), "op", &[])
        .unwrap();
    let err = s
        .links(&gate, "", None, &[("holds_back", &["chore"])])
        .unwrap_err();
    assert!(
        err.contains("`holds_back`") && err.contains("`ticket_kind::chore`"),
        "{err}"
    );
    s.links(&gate, "", None, &[("holds_back", &["task"])])
        .expect("control: a kind there is");
}

#[test]
fn a_gate_never_holds_back_the_tickets_it_needs_itself() {
    // Mutation: `Store::holds` holds back every open ticket of the kind, the gate's own needs too,
    // so nothing that could close the gate is ever offered.
    let s = Scratch::new();
    let first = s
        .add_as("Ready the stack", "task", Some("ready"), "", &[])
        .unwrap();
    let then = s
        .add_as("Ready the tools", "task", Some("ready"), "", &[(
            "needs",
            &[&first],
        )])
        .unwrap();
    let other = s.add_as("A wall", "task", Some("ready"), "", &[]).unwrap();
    s.add_as("The upstream is ready", "task", Some("waiting"), "op", &[
        ("holds_back", &["task"]),
        ("needs", &[&then]),
    ])
    .unwrap();
    let offered = next_ids(&s);
    assert!(
        offered.contains(&first),
        "a need of a need of the gate is offered: {offered:?}"
    );
    assert!(
        !offered.contains(&other),
        "control: a task the gate does not need is held back: {offered:?}"
    );
}

#[test]
fn a_gate_counts_the_tickets_it_holds_among_what_it_unblocks() {
    // Mutation: `Store::dependents` reads the written `needs` only, so the board ranks a gate as
    // unblocking nothing.
    let s = Scratch::new();
    let gate = s
        .add_as("The upstream is ready", "job", Some("ready"), "", &[(
            "holds_back",
            &["task"],
        )])
        .unwrap();
    s.add("A wall", &[]).unwrap();
    s.add("A roof", &[]).unwrap();
    let store = load(&s.root).unwrap();
    let rows = view::list(&store, &planning::Plan::default(), &view::Filter::default());
    let unblocks = |id: &str| rows.iter().find(|r| r.id == id).map(|r| r.unblocks);
    assert_eq!(unblocks(&gate), Some(2), "{rows:?}");
}
