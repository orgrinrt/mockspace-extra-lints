use std::collections::BTreeSet;

use mockspace::RegistryView;
use mockspace::tool::{Outcome, Tool, ToolContext, ToolReport};
use tickets::testkit::Scratch;
use tickets::{load, registry_dir};

use super::TicketMove;

pub(super) fn run(s: &Scratch, args: &[&str]) -> ToolReport {
    let crates = BTreeSet::new();
    let registry = RegistryView::default();
    TicketMove.run(&ToolContext {
        mock_dir: &s.mock,
        repo_root: &s.mock,
        all_crates: &crates,
        src_dirs: &[],
        args,
        stdin: None,
        registry: &registry,
    })
}

pub(super) fn state(s: &Scratch, id: &str) -> String {
    load(&registry_dir(&s.mock))
        .unwrap()
        .state_of(id)
        .unwrap()
        .id
        .clone()
}

#[test]
fn a_move_that_validates_is_appended_and_nothing_is_printed() {
    let s = Scratch::new();
    s.add("Plant", &[]).unwrap();
    let r = run(&s, &[
        "plant",
        "ready",
        "--by",
        "tester",
        "--at",
        "2026-10-23T11:00:00Z",
    ]);
    assert!(matches!(r.outcome, Outcome::Clean {
        examined: 1,
    }));
    assert!(r.output.is_empty());
    assert_eq!(state(&s, "plant"), "ready");
}

#[test]
fn a_state_the_kind_does_not_declare_is_refused_and_the_state_stays() {
    let s = Scratch::new();
    s.add("Plant", &[]).unwrap();
    let r = run(&s, &[
        "plant",
        "limbo",
        "--by",
        "tester",
        "--at",
        "2026-10-23T11:00:00Z",
    ]);
    assert!(matches!(r.outcome, Outcome::Inconclusive { .. }));
    assert_eq!(state(&s, "plant"), "backlog");
}

#[test]
fn a_move_that_leaves_a_relation_dangling_is_refused() {
    let s = Scratch::new();
    let a = s.add("Chicken", &[]).unwrap();
    s.add("Egg", &[("needs", &[&a])]).unwrap();
    let r = run(&s, &[
        "chicken",
        "dropped",
        "--by",
        "tester",
        "--at",
        "2026-10-23T11:00:00Z",
    ]);
    assert!(matches!(r.outcome, Outcome::Inconclusive { .. }));
    assert_eq!(state(&s, "chicken"), "backlog");
}

#[test]
fn a_move_of_a_ticket_that_does_not_exist_is_refused() {
    let s = Scratch::new();
    let r = run(&s, &[
        "ghost",
        "ready",
        "--by",
        "tester",
        "--at",
        "2026-10-23T11:00:00Z",
    ]);
    assert!(matches!(r.outcome, Outcome::Inconclusive { .. }));
}

#[test]
fn links_alone_are_recorded_and_the_state_stays() {
    let s = Scratch::new();
    s.add("Plant", &[]).unwrap();
    let r = run(&s, &[
        "plant",
        "--session",
        "session_p",
        "--branch",
        "work/plant",
        "--by",
        "tester",
        "--at",
        "2026-10-23T11:00:00Z",
    ]);
    assert!(matches!(r.outcome, Outcome::Clean {
        examined: 1,
    }));
    assert!(r.output.is_empty());
    assert_eq!(state(&s, "plant"), "backlog");
    let store = load(&registry_dir(&s.mock)).unwrap();
    assert_eq!(store.tickets["plant"].one("session"), "session_p");
    assert_eq!(store.tickets["plant"].one("branch"), "work/plant");
    assert_eq!(store.moves_of("plant").count(), 1);
}

#[test]
fn a_link_that_a_rule_refuses_is_refused_and_nothing_is_written() {
    let s = Scratch::new();
    s.add("Plant", &[]).unwrap();
    let r = run(&s, &[
        "plant",
        "--needs",
        "ghost",
        "--by",
        "tester",
        "--at",
        "2026-10-23T11:00:00Z",
    ]);
    assert!(matches!(r.outcome, Outcome::Inconclusive { .. }));
    let store = load(&registry_dir(&s.mock)).unwrap();
    assert!(store.tickets["plant"].many("needs").is_empty());
}

#[test]
fn a_move_beside_a_withheld_ticket_says_it_is_withheld_and_a_move_of_it_is_refused_with_why() {
    // Mutation: the tool reads the store and says nothing of a row the registry withheld.
    let s = Scratch::new();
    s.add("Plant", &[]).unwrap();
    s.withhold();
    let at = ["--by", "tester", "--at", "2026-10-23T11:00:00Z"];
    let r = run(&s, &[&["plant", "ready"][..], &at].concat());
    assert!(
        matches!(r.outcome, Outcome::Clean { .. }),
        "{:?}",
        r.outcome
    );
    assert_eq!(r.output, format!("{}\n", tickets::testkit::WITHHELD_SAID));
    let held = run(&s, &[&["withheld", "ready"][..], &at].concat());
    match held.outcome {
        Outcome::Inconclusive {
            ref reason,
        } => {
            assert!(
                reason.contains("`ticket::withheld` is withheld by the registry"),
                "{reason}"
            )
        },
        ref o => panic!("{o:?}"),
    }
}

#[test]
fn a_row_with_no_row_kept_for_it_is_said_beside_a_move_and_a_move_of_it_is_not_one_of_nothing() {
    // Mutation: a refusal of a row the registry gives no id to name it by is kept among the findings
    // alone, so the move says nothing of it and a move of its key reads as one of a ticket never written.
    let at = ["--by", "tester", "--at", "2026-10-23T11:00:00Z"];
    for (n, (_, said)) in tickets::testkit::UNKEPT.iter().enumerate() {
        let s = Scratch::new();
        s.add("Plant", &[]).unwrap();
        s.leave_unkept(n);
        let r = run(&s, &[&["plant", "ready"][..], &at].concat());
        assert!(
            matches!(r.outcome, Outcome::Clean { .. }),
            "{n}: {:?}",
            r.outcome
        );
        assert!(
            r.output.contains("is withheld by the registry: ") && r.output.contains(said),
            "{n}: {}",
            r.output
        );
    }
    // a move of the key that is no name: the sentence says the row is withheld and why
    let s = Scratch::new();
    s.leave_unkept(1);
    let held = run(&s, &[&["A-B", "ready"][..], &at].concat());
    match held.outcome {
        Outcome::Inconclusive {
            ref reason,
        } => {
            assert!(
                reason.contains("withheld by the registry")
                    && reason.contains("`A-B` is no path of names"),
                "{reason}"
            )
        },
        ref o => panic!("{o:?}"),
    }
}

#[test]
fn an_expression_recorded_as_a_link_a_rule_reads_is_refused_by_name_and_writes_nothing() {
    // Mutation: the text of the expression is read as the value, so `{{ x }}` is a branch no ticket
    // holds and passes.
    let s = Scratch::new();
    s.add("Plant", &[]).unwrap();
    let before = s.read("ticket/items/plant.toml");
    let r = run(&s, &[
        "plant",
        "--branch",
        "{{ ticket }}",
        "--by",
        "tester",
        "--at",
        "2026-10-23T11:00:00Z",
    ]);
    match r.outcome {
        Outcome::Inconclusive {
            ref reason,
        } => {
            assert!(
                reason.contains("unresolved expression")
                    && reason.contains("`branch`")
                    && reason.contains("{{ ticket }}"),
                "{reason}"
            )
        },
        ref o => panic!("{o:?}"),
    }
    assert_eq!(s.read("ticket/items/plant.toml"), before);
}

#[test]
fn an_empty_link_clears_the_field_as_it_did_and_clearing_the_kind_is_refused() {
    // Mutation: an empty value recorded as a link is read as a value, or the kind is cleared.
    let s = Scratch::new();
    s.add("Plant", &[("related", &["subject::engine"])])
        .unwrap();
    let at = ["--by", "tester", "--at", "2026-10-23T11:00:00Z"];
    let held = load(&registry_dir(&s.mock)).unwrap();
    assert_eq!(held.tickets["plant"].many("related"), ["subject::engine"]);
    let cleared = run(&s, &[&["plant", "--related", ""][..], &at].concat());
    assert!(
        matches!(cleared.outcome, Outcome::Clean { .. }),
        "{:?}",
        cleared.outcome
    );
    let after = load(&registry_dir(&s.mock)).unwrap();
    assert!(
        after.tickets["plant"].many("related").is_empty(),
        "the field held a value and holds none"
    );
    assert_eq!(after.tickets["plant"].one("kind"), "task");
    let before = s.read("ticket/items/plant.toml");
    let kind = run(&s, &[&["plant", "--kind", ""][..], &at].concat());
    match kind.outcome {
        Outcome::Inconclusive {
            ref reason,
        } => {
            assert!(
                reason.contains("withheld by the registry") && reason.contains("`kind`"),
                "{reason}"
            )
        },
        ref o => panic!("{o:?}"),
    }
    assert_eq!(
        s.read("ticket/items/plant.toml"),
        before,
        "nothing is written"
    );
}
