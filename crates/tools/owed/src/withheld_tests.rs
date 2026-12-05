//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A ticket the registry withholds is said before the answer, never left out without a word.

use crate::tests::*;

#[test]
fn a_withheld_ticket_is_said_before_the_answer() {
    // Mutation: the tool reads the store and says nothing of a row the registry withheld.
    let r = Repo::new();
    r.write(
        "mock/registry/ticket/items/withheld.toml",
        tickets::testkit::WITHHELD,
    );
    assert_eq!(r.run(&[]), format!("{}\n", tickets::testkit::WITHHELD_SAID));
    // THE CONTROL: with nothing withheld a run with nothing owed prints nothing.
    assert_eq!(Repo::new().run(&[]), "");
}

#[test]
fn a_row_with_no_row_kept_for_it_is_said_before_the_answer() {
    // Mutation: a refusal of a row the registry gives no id to name it by is kept among the findings
    // alone, so the tool says nothing of it.
    for (n, (text, said)) in tickets::testkit::UNKEPT.iter().enumerate() {
        let r = Repo::new();
        r.write(&format!("mock/registry/ticket/items/unkept{n}.toml"), text);
        let out = r.run(&[]);
        assert!(
            out.contains("is withheld by the registry: ") && out.contains(said),
            "{n}: {out}"
        );
    }
}
