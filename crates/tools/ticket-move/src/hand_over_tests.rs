//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! What a close does with the markers still citing the ticket: handed over to its successor, or named
//! and the close refused.

use mockspace::tool::{Outcome, ToolReport};
use tickets::testkit::Scratch;

use super::tests::{run, state};

/// The marker word is written `§` here, so this file holds no marker of its own.
fn t(s: &str) -> String {
    s.replace('§', "FIXME")
}

fn put(s: &Scratch, rel: &str, text: &str) {
    let path = s.mock.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, t(text)).unwrap();
}

fn read(s: &Scratch, rel: &str) -> String {
    std::fs::read_to_string(s.mock.join(rel)).unwrap()
}

/// Two open tickets, `old_work` and `new_work`.
fn pair(s: &Scratch) {
    s.add("Old work", &[]).unwrap();
    s.add("New work", &[]).unwrap();
}

const AT: [&str; 4] = ["--by", "tester", "--at", "2026-10-23T11:00:00Z"];

fn close_for(s: &Scratch, successor: &str) -> ToolReport {
    let mut args = vec!["old_work", "done", "--for", successor];
    args.extend(AT);
    run(s, &args)
}

#[test]
fn closing_for_a_successor_hands_the_markers_over_and_moves_the_ticket() {
    let s = Scratch::new();
    pair(&s);
    put(
        &s,
        "src/a.rs",
        "// §(old_work): first\nlet x = 1; // §(old_work_two): not this one\n// §(other): nor this\n",
    );
    put(
        &s,
        "content/c.toml",
        "# §(old_work): in a config\nkey = 1\n",
    );
    put(&s, "crate/DESIGN.md.tmpl", "`§(old_work)`: in a design\n");
    put(
        &s,
        "src/untouched.rs",
        "// §(other): elsewhere\nfn f() {}\n",
    );
    let r = close_for(&s, "new_work");
    assert!(
        matches!(r.outcome, Outcome::Clean { .. }),
        "{:?}",
        r.outcome
    );
    assert!(r.output.is_empty(), "silent on success: {}", r.output);
    assert_eq!(state(&s, "old_work"), "done");
    assert_eq!(
        read(&s, "src/a.rs"),
        t(
            "// §(new_work): first\nlet x = 1; // §(old_work_two): not this one\n// §(other): nor this\n"
        )
    );
    assert_eq!(
        read(&s, "content/c.toml"),
        t("# §(new_work): in a config\nkey = 1\n")
    );
    assert_eq!(
        read(&s, "crate/DESIGN.md.tmpl"),
        t("`§(new_work)`: in a design\n")
    );
    assert_eq!(
        read(&s, "src/untouched.rs"),
        t("// §(other): elsewhere\nfn f() {}\n")
    );
}

fn close_alone(s: &Scratch, ticket: &str) -> ToolReport {
    let mut args = vec![ticket, "done"];
    args.extend(AT);
    run(s, &args)
}

#[test]
fn closing_with_markers_left_citing_it_and_no_successor_is_refused_and_writes_nothing() {
    let s = Scratch::new();
    pair(&s);
    put(
        &s,
        "src/a.rs",
        "// §(old_work): first\nlet x = 1; // §(old_work): second\n",
    );
    put(&s, "src/b.rs", "// §(old_work): third\n");
    let r = close_alone(&s, "old_work");
    let Outcome::Inconclusive {
        reason,
    } = r.outcome
    else {
        panic!("the close was not refused: {:?}", r.outcome);
    };
    for needle in ["src/a.rs:1", "src/a.rs:2", "src/b.rs:1", "--for", "--answer", "3 live"] {
        assert!(reason.contains(needle), "{needle}: {reason}");
    }
    assert_eq!(state(&s, "old_work"), "backlog");
    assert_eq!(
        read(&s, "src/a.rs"),
        t("// §(old_work): first\nlet x = 1; // §(old_work): second\n")
    );
}

#[test]
fn the_refusal_names_five_markers_and_counts_the_rest() {
    let s = Scratch::new();
    pair(&s);
    for i in 0 .. 7 {
        put(&s, &format!("src/f{i}.rs"), "// §(old_work): x\n");
    }
    let r = close_alone(&s, "old_work");
    let Outcome::Inconclusive {
        reason,
    } = r.outcome
    else {
        panic!("the close was not refused: {:?}", r.outcome);
    };
    assert!(reason.contains("7 live"), "{reason}");
    assert!(reason.contains("and 2 more"), "{reason}");
}

#[test]
fn what_the_refusal_does_not_cover_still_goes_through() {
    // the controls for the refusal: a move that does not close the ticket, a close that no marker
    // cites, a close that hands the markers over, and a marker only a record or a generated
    // document holds
    let s = Scratch::new();
    pair(&s);
    put(&s, "src/a.rs", "// §(old_work): first\n");
    let mut ready = vec!["old_work", "ready"];
    ready.extend(AT);
    assert!(matches!(run(&s, &ready).outcome, Outcome::Clean { .. }));
    assert_eq!(state(&s, "old_work"), "ready");
    assert_eq!(read(&s, "src/a.rs"), t("// §(old_work): first\n"));
    let mut other = vec!["new_work", "done"];
    other.extend(AT);
    assert!(matches!(run(&s, &other).outcome, Outcome::Clean { .. }));
    assert_eq!(state(&s, "new_work"), "done");
    let s = Scratch::new();
    pair(&s);
    put(&s, "research/n/NOTES.md", "// §(old_work): quoted\n");
    put(&s, "docs/GEN.md", "// §(old_work): quoted\n");
    assert!(matches!(
        close_alone(&s, "old_work").outcome,
        Outcome::Clean { .. }
    ));
    assert_eq!(state(&s, "old_work"), "done");
}

#[test]
fn a_question_closed_with_an_answer_leaves_its_markers_as_the_work_owed() {
    let s = Scratch::new();
    let options = ["Any roof is fine", "Only a tiled roof"];
    let id = s
        .add_as("Which roof", "question", None, "", &[
            ("options", &options),
            ("related", &["subject::engine"]),
        ])
        .unwrap();
    s.mv(&id, "waiting", Some("op"), "2026-10-23T10:30:00Z")
        .unwrap();
    put(&s, "src/a.rs", "// §(which_roof): after the answer\n");
    let mut args = vec![id.as_str(), "done", "--answer", "Any roof is fine."];
    args.extend(AT);
    let r = run(&s, &args);
    assert!(
        matches!(r.outcome, Outcome::Clean { .. }),
        "{:?}",
        r.outcome
    );
    assert_eq!(state(&s, &id), "done");
    assert_eq!(
        read(&s, "src/a.rs"),
        t("// §(which_roof): after the answer\n")
    );
    // the control: the same markers on a task closed with no answer are the refusal above
    pair(&s);
    put(&s, "src/b.rs", "// §(old_work): x\n");
    assert!(matches!(
        close_alone(&s, "old_work").outcome,
        Outcome::Inconclusive { .. }
    ));
}

/// The scratch's mock directory is its root, so the records sit at `design_rounds/` and `research/`.
#[test]
fn the_records_the_generated_documents_and_vendored_code_are_left_alone() {
    let s = Scratch::new();
    pair(&s);
    let quoted = "// §(old_work): quoted\n";
    for rel in [
        "design_rounds/202610010000/x.md",
        "research/n/NOTES.md",
        "docs/GEN.md",
        "vendor/v/src/lib.rs",
    ] {
        put(&s, rel, quoted);
    }
    put(&s, "src/a.rs", quoted);
    assert!(matches!(
        close_for(&s, "new_work").outcome,
        Outcome::Clean { .. }
    ));
    assert_eq!(read(&s, "src/a.rs"), t("// §(new_work): quoted\n"));
    for rel in [
        "design_rounds/202610010000/x.md",
        "research/n/NOTES.md",
        "docs/GEN.md",
        "vendor/v/src/lib.rs",
    ] {
        assert_eq!(read(&s, rel), t(quoted), "{rel}");
    }
}

#[test]
fn a_successor_the_registry_refuses_writes_no_marker_and_no_move() {
    let s = Scratch::new();
    pair(&s);
    s.add("Shut work", &[]).unwrap();
    let mut shut = vec!["shut_work", "done"];
    shut.extend(AT);
    assert!(matches!(run(&s, &shut).outcome, Outcome::Clean { .. }));
    put(&s, "src/a.rs", "// §(old_work): first\n");
    for successor in ["no_such_ticket", "old_work", "shut_work"] {
        let r = close_for(&s, successor);
        assert!(
            matches!(r.outcome, Outcome::Inconclusive { .. }),
            "{successor}"
        );
        assert_eq!(
            read(&s, "src/a.rs"),
            t("// §(old_work): first\n"),
            "{successor}"
        );
        assert_eq!(state(&s, "old_work"), "backlog", "{successor}");
    }
}

#[test]
fn a_move_the_registry_refuses_for_its_own_reason_writes_no_marker() {
    // the control: a good successor and a state the kind does not declare
    let s = Scratch::new();
    pair(&s);
    put(&s, "src/a.rs", "// §(old_work): first\n");
    let mut args = vec!["old_work", "limbo", "--for", "new_work"];
    args.extend(AT);
    assert!(matches!(
        run(&s, &args).outcome,
        Outcome::Inconclusive { .. }
    ));
    assert_eq!(read(&s, "src/a.rs"), t("// §(old_work): first\n"));
}

#[test]
fn a_marker_in_a_script_with_no_extension_is_not_handed_over_and_holds_up_the_move() {
    let s = Scratch::new();
    pair(&s);
    put(&s, "src/a.rs", "// §(old_work): one\n");
    put(&s, "scripts/run", "#!/bin/sh\n# §(old_work): two\n");
    let r = close_for(&s, "new_work");
    let mockspace::tool::Outcome::Inconclusive { reason } = &r.outcome else {
        panic!("{:?}", r.outcome);
    };
    assert!(reason.contains("scripts/run:2") && !reason.contains("src/a.rs"), "{reason}");
    assert_eq!(read(&s, "src/a.rs"), t("// §(old_work): one\n"), "nothing is written");
    put(&s, "scripts/run", "#!/bin/sh\n");
    let r = close_for(&s, "new_work");
    assert!(!matches!(r.outcome, mockspace::tool::Outcome::Inconclusive { .. }), "{:?}", r.outcome);
    assert_eq!(read(&s, "src/a.rs"), t("// §(new_work): one\n"));
}
