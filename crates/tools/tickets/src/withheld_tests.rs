//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A ticket the registry withholds is said as withheld by every verb, never left out without a word.

use mockspace::tool::{Outcome, ToolContext, ToolReport};

use crate::testkit::{Scratch, WITHHELD_SAID};

fn ask(s: &Scratch, args: &[&str]) -> (String, ToolReport) {
    let crates = std::collections::BTreeSet::new();
    let registry = mockspace::RegistryView::default();
    crate::Tickets::default().answer(&ToolContext {
        mock_dir: &s.mock,
        repo_root: &s.mock,
        all_crates: &crates,
        src_dirs: &[],
        args,
        stdin: None,
        registry: &registry,
    })
}

#[test]
fn a_listing_says_a_withheld_ticket_before_the_answer_and_a_scripted_verb_refuses() {
    // Mutation: the tool lists the store and says nothing of a row the registry withheld.
    let s = Scratch::new();
    s.add("One", &[]).unwrap();
    s.withhold();
    let (notice, list) = ask(&s, &["list"]);
    assert!(notice.contains(&format!("{WITHHELD_SAID}\n")), "{notice}");
    assert_eq!(list.output, "one backlog - One\n");
    let (_, branch) = ask(&s, &["branch", "work/x", "--tree"]);
    match branch.outcome {
        Outcome::Inconclusive {
            reason,
        } => assert_eq!(reason, WITHHELD_SAID),
        other => panic!("{other:?}"),
    }
    // THE CONTROL: with nothing withheld the listing carries no such line.
    let clean = Scratch::new();
    clean.add("One", &[]).unwrap();
    let (notice, _) = ask(&clean, &["list"]);
    assert!(!notice.contains("withheld"), "{notice}");
}
