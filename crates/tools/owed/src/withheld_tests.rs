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
