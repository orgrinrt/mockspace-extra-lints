//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! `mock ticket-add <title>`: a ticket and its first move, written into the registry.
//!
//! Silent on success. What it refuses, and why, is the `tickets` crate's rules; this only reads the
//! command line and hands the request over.

use mockspace::tool::{ArgSpec, Purpose, Tool, ToolContext, ToolReport};

/// The maker.
pub struct TicketAdd;

impl Tool for TicketAdd {
    fn name(&self) -> &'static str {
        "ticket-add"
    }

    fn description(&self) -> &'static str {
        "writes a ticket and its first move into the registry"
    }

    fn purpose(&self) -> Purpose {
        Purpose::Make {
            // FIXME(a_maker_tool_s_writes_cannot_name_the_mock_directory): `writes` names `mock`, since a pattern cannot name the mock directory the config declares
            writes: &["mock/registry/ticket/items/*.toml"],
            roots:  &[],
        }
    }

    fn args(&self) -> &'static [ArgSpec] {
        &[ArgSpec {
            name:        "title",
            required:    true,
            description: "what the ticket is, in a line",
        }]
    }

    fn value_flags(&self) -> &[&'static str] {
        tickets::args::ADD_FLAGS
    }

    fn help(&self) -> &'static str {
        "Flags, each taking a value: --kind (task by default), --state (the kind's initial by default), --holder, --id (a slug of the title by default), --what, --options (the options of a question, separated by a vertical bar, since an option's words hold commas, with no cap on how many), --choice (one or many: whether the question takes one pick or several, one when absent), --needs and --related (ns::slug, as tenet::id and subject::slug), --repos, --tags (comma separated, a tag being a free string that marks the ticket), --part-of, --span (a span of the planning layer, written as a member row) and --core, --set, --priority, --branch, --brief, --session, --rank, --why, and --by and --at (the author and the time of the first move: the environment's channel name and now by default). A move into a state that needs a holder wants --holder and the kind's required fields."
    }

    fn run(&self, ctx: &ToolContext<'_>) -> ToolReport {
        let request = match tickets::args::add(ctx.args) {
            Ok(r) => r,
            Err(e) => return ToolReport::inconclusive(e),
        };
        if let Err(e) = tickets::refs::Known::of(ctx.registry).refuse(&request.fields) {
            return ToolReport::inconclusive(e);
        }
        match tickets::write::add_said(&tickets::registry_dir(ctx.mock_dir), &request) {
            Ok((_, said)) => ToolReport::reported(tickets::said_lines(&said), 1),
            Err(e) => ToolReport::inconclusive(e),
        }
    }
}

mockspace::lint_pack! {
    tools: [TicketAdd],
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use mockspace::RegistryView;
    use mockspace::tool::{Outcome, Tool, ToolContext, ToolReport};
    use tickets::testkit::Scratch;
    use tickets::{load, registry_dir};

    use super::TicketAdd;

    fn run(s: &Scratch, args: &[&str]) -> ToolReport {
        let crates = BTreeSet::new();
        let registry = RegistryView::default();
        TicketAdd.run(&ToolContext {
            mock_dir: &s.mock,
            repo_root: &s.mock,
            all_crates: &crates,
            src_dirs: &[],
            args,
            stdin: None,
            registry: &registry,
        })
    }

    const WHO: &[&str] = &["--by", "tester", "--at", "2026-10-23T10:00:00Z"];

    fn with(first: &[&'static str]) -> Vec<&'static str> {
        first.iter().copied().chain(WHO.iter().copied()).collect()
    }

    #[test]
    fn a_row_that_validates_is_added_and_nothing_is_printed() {
        let s = Scratch::new();
        let r = run(&s, &with(&["Plant the beans"]));
        assert!(matches!(r.outcome, Outcome::Clean {
            examined: 1,
        }));
        assert!(r.output.is_empty());
        let store = load(&registry_dir(&s.mock)).unwrap();
        assert_eq!(
            store.tickets["plant_the_beans"].one("title"),
            "Plant the beans"
        );
        assert_eq!(store.state_of("plant_the_beans").unwrap().id, "backlog");
    }

    #[test]
    fn a_state_the_kind_does_not_declare_is_refused_and_writes_nothing() {
        let s = Scratch::new();
        let r = run(&s, &with(&["Plant", "--state", "limbo"]));
        assert!(matches!(r.outcome, Outcome::Inconclusive { .. }));
        assert!(load(&registry_dir(&s.mock)).unwrap().tickets.is_empty());
    }

    #[test]
    fn a_link_to_a_subject_or_tenet_the_canon_lacks_is_refused_and_writes_nothing() {
        let s = Scratch::new();
        let canon = RegistryView::new(
            std::collections::BTreeMap::from([(
                "subject::engine".to_string(),
                std::collections::BTreeMap::new(),
            )]),
            std::collections::BTreeMap::new(),
        );
        let crates = BTreeSet::new();
        let go = |related: &'static str| {
            let args = with(&["Plant", "--related", related]);
            TicketAdd.run(&ToolContext {
                mock_dir:   &s.mock,
                repo_root:  &s.mock,
                all_crates: &crates,
                src_dirs:   &[],
                args:       &args,
                stdin:      None,
                registry:   &canon,
            })
        };
        let bad = go("subject::enigne");
        match bad.outcome {
            Outcome::Inconclusive {
                ref reason,
            } => assert!(reason.contains("subject::enigne"), "{reason}"),
            ref o => panic!("{o:?}"),
        }
        assert!(load(&registry_dir(&s.mock)).unwrap().tickets.is_empty());
        assert!(matches!(
            go("subject::engine").outcome,
            Outcome::Clean { .. }
        ));
    }

    #[test]
    fn a_need_that_is_no_ticket_is_refused() {
        let s = Scratch::new();
        let r = run(&s, &with(&["Plant", "--needs", "nothing_here"]));
        assert!(matches!(r.outcome, Outcome::Inconclusive { .. }));
        assert!(load(&registry_dir(&s.mock)).unwrap().tickets.is_empty());
    }

    #[test]
    fn a_row_with_no_row_kept_for_it_is_said_on_success_and_a_need_of_a_key_that_is_no_name_is_refused()
     {
        // Mutation: a refusal of a row the registry gives no id to name it by is kept among the
        // findings alone, so the tool says nothing of it and a need of it reads as a ticket never written.
        for (n, (_, said)) in tickets::testkit::UNKEPT.iter().enumerate() {
            let s = Scratch::new();
            s.leave_unkept(n);
            let r = run(&s, &with(&["Plant"]));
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
        let s = Scratch::new();
        s.leave_unkept(1);
        match run(&s, &with(&["Sow", "--needs", "A-B"])).outcome {
            Outcome::Inconclusive {
                ref reason,
            } => {
                assert!(
                    reason.contains("`needs`") && reason.contains("is no value of that type"),
                    "{reason}"
                )
            },
            ref o => panic!("{o:?}"),
        }
    }

    #[test]
    fn an_empty_value_is_refused_where_it_was_refused_and_leaves_the_field_out_where_it_was_left_out()
     {
        // Mutation: an empty value is dropped from the row before any rule reads it, so `--rank ""`
        // adds a ticket with no rank and `--choice ""` one with no choice.
        for flag in ["--rank", "--priority", "--choice", "--id", "--kind", "--state"] {
            let s = Scratch::new();
            let r = run(&s, &with(&["Plant", flag, ""]));
            assert!(
                matches!(r.outcome, Outcome::Inconclusive { .. }),
                "{flag}: {:?}",
                r.outcome
            );
            assert!(
                load(&registry_dir(&s.mock)).unwrap().tickets.is_empty(),
                "{flag}: nothing is written"
            );
        }
        // THE CONTROL: the flags of text and of lists leave the field out, as they did.
        for (flag, field) in [
            ("--what", "what"),
            ("--part-of", "part_of"),
            ("--shows", "shows"),
            ("--branch", "branch"),
            ("--brief", "brief"),
            ("--session", "session"),
            ("--set", "set"),
            ("--needs", "needs"),
            ("--superseded-by", "superseded_by"),
            ("--related", "related"),
            ("--contracts", "contracts"),
            ("--repos", "repos"),
            ("--preview", "preview"),
            ("--tags", "tags"),
            ("--options", "options"),
        ] {
            let s = Scratch::new();
            let r = run(&s, &with(&["Plant", flag, ""]));
            assert!(
                matches!(r.outcome, Outcome::Clean { .. }),
                "{flag}: {:?}",
                r.outcome
            );
            let store = load(&registry_dir(&s.mock)).unwrap();
            assert!(store.tickets["plant"].many(field).is_empty(), "{flag}");
        }
    }

    #[test]
    fn a_whole_number_asked_with_a_sign_or_zeros_is_held_as_it_is_written() {
        // Mutation: the ticket's fields are the request's, and the file holds another number text.
        let s = Scratch::new();
        let r = run(&s, &with(&["Plant", "--rank", "+5", "--priority", "007"]));
        assert!(
            matches!(r.outcome, Outcome::Clean { .. }),
            "{:?}",
            r.outcome
        );
        let t = &load(&registry_dir(&s.mock)).unwrap().tickets["plant"];
        assert_eq!((t.one("rank"), t.one("priority")), ("5", "7"));
    }

    #[test]
    fn an_expression_for_a_value_a_rule_reads_is_refused_by_name() {
        // Mutation: the text of the expression is read as the value, so `{{ 3 }}` is no rank and passes.
        let s = Scratch::new();
        for (flag, field) in
            [("--rank", "rank"), ("--priority", "priority"), ("--part-of", "part_of")]
        {
            let r = run(&s, &with(&["Plant", flag, "{{ 3 }}"]));
            match r.outcome {
                Outcome::Inconclusive {
                    ref reason,
                } => {
                    assert!(
                        reason.contains(&format!("`{field}`")) && reason.contains("{{ 3 }}"),
                        "{flag}: {reason}"
                    )
                },
                ref o => panic!("{flag}: {o:?}"),
            }
        }
        assert!(load(&registry_dir(&s.mock)).unwrap().tickets.is_empty());
    }

    #[test]
    fn a_withheld_ticket_is_said_on_success_and_a_need_of_it_is_refused_with_why() {
        // Mutation: the tool reads the store and says nothing of a row the registry withheld.
        let s = Scratch::new();
        s.withhold();
        let r = run(&s, &with(&["Plant"]));
        assert!(
            matches!(r.outcome, Outcome::Clean { .. }),
            "{:?}",
            r.outcome
        );
        assert_eq!(r.output, format!("{}\n", tickets::testkit::WITHHELD_SAID));
        match run(&s, &with(&["Sow", "--needs", "withheld"])).outcome {
            Outcome::Inconclusive {
                ref reason,
            } => {
                assert!(
                    reason.starts_with("`ticket::sow` references `ticket::withheld`, which the registry withholds: "),
                    "{reason}"
                )
            },
            ref o => panic!("{o:?}"),
        }
    }

    #[test]
    fn a_flag_the_command_does_not_take_is_refused() {
        let s = Scratch::new();
        let r = run(&s, &with(&["Plant", "--nope"]));
        assert!(matches!(r.outcome, Outcome::Inconclusive { .. }));
    }
}
