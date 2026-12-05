//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! `holds_back` names ticket kinds: the check names a committed row holding one no registry has,
//! and a link written on a move is held to the same rule as one written on an add.

mod common;

use common::{open, store};
use mockspace_extra_ticket_model::rules;

#[test]
fn the_check_names_a_committed_gate_holding_back_a_kind_that_is_none() {
    // Mutation: `check_store` stops handing the registry the `holds_back` references, so a hand edit passes.
    let s = store(&[
        open("gate", "holds_back = [\"chore\"]"),
        open("fine", "holds_back = [\"task\"]"),
    ]);
    let found = rules::check_store(&s);
    assert!(
        found.iter().any(|f| {
            f.row == "ticket::gate"
                && f.message.contains("`holds_back`")
                && f.message.contains("`ticket_kind::chore`")
        }),
        "{found:?}"
    );
    assert!(
        !found.iter().any(|f| f.row == "ticket::fine"),
        "control: a kind that exists: {found:?}"
    );
}

#[test]
fn the_links_of_a_ticket_hold_holds_back_to_the_kinds_there_are() {
    // Mutation: `check_links`, which a move runs, never reads `holds_back`.
    let s = store(&[open("gate", "holds_back = [\"chore\"]")]);
    let err = rules::check_links(&s, "gate").unwrap_err();
    assert!(
        err.contains("`holds_back`") && err.contains("`ticket_kind::chore`"),
        "{err}"
    );
    let s = store(&[open("gate", "holds_back = [\"task\"]")]);
    rules::check_links(&s, "gate").unwrap();
}
