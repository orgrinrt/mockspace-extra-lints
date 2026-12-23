//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

use mockspace::tool::{Tool, ToolParams};

use crate::{Fields, Options, QuoteCheck};

#[test]
fn the_two_positionals_and_the_flags_are_read() {
    let fields = Fields::default();
    let o = Options::read(
        &[
            "ikiuni-renderer",
            "../ikiuni-renderer",
            "--base",
            "mock/research/seed",
            "--coverage",
        ],
        &fields,
    )
    .unwrap();
    assert_eq!(
        (o.namespace, o.source, o.base, o.coverage),
        (
            "ikiuni-renderer",
            "../ikiuni-renderer",
            "mock/research/seed",
            true
        )
    );
    assert_eq!(
        (o.quote, o.doc, o.rev, o.separator),
        ("quote", "doc", "rev", "---")
    );
}

#[test]
fn a_flag_it_does_not_know_and_a_missing_source_are_refused() {
    assert!(Options::read(&["ns", "src", "--bogus"], &Fields::default()).is_err());
    assert!(Options::read(&["ns"], &Fields::default()).is_err());
    assert!(Options::read(&["ns", "src", "--base"], &Fields::default()).is_err());
}

#[test]
fn a_run_without_a_base_whose_bare_names_went_missing_is_refused_with_the_flag_named() {
    let why = crate::unbased("", 3451).expect("refused");
    assert!(
        why.contains("3451 rows") && why.contains("--base <dir>"),
        "{why}"
    );
    assert_eq!(
        crate::unbased("mock/research/seed", 3451),
        None,
        "a given base is not second-guessed"
    );
    assert_eq!(
        crate::unbased("", 0),
        None,
        "nothing missing, nothing refused"
    );
}

#[test]
fn the_word_after_a_flag_is_no_argument_to_the_engine() {
    use mockspace::tool::positional_args;
    for flag in crate::VALUE_FLAGS {
        let args = ["quoted", flag, "word", "../clone"];
        assert_eq!(
            positional_args(&QuoteCheck::default(), &args),
            ["quoted", "../clone"],
            "{flag}"
        );
        assert!(
            Options::read(&args, &Fields::default()).is_ok(),
            "{flag} is one the tool reads"
        );
    }
    assert!(
        Options::read(
            &["quoted", "--nope", "word", "../clone"],
            &Fields::default()
        )
        .is_err(),
        "the control"
    );
}

/// The tool as a project's `[tools.quote-check]` table leaves it.
fn configured(table: &[(&str, &str)]) -> QuoteCheck {
    let mut params = ToolParams::new();
    for (key, field) in table {
        params.set(*key, vec![(*field).to_owned()]);
    }
    let mut tool = QuoteCheck::default();
    let declared: Vec<&str> = tool.config_keys().iter().map(|k| k.name).collect();
    assert!(
        params.keys().all(|k| declared.contains(&k)),
        "the engine refuses a key no tool declares"
    );
    tool.configure(&params);
    tool
}

#[test]
fn a_projects_own_field_names_are_read_and_a_flag_wins_over_them() {
    let tool = configured(&[("quote", "words"), ("doc", "source"), ("rev", "at")]);
    let o = Options::read(&["tenet", "../clone"], &tool.fields).unwrap();
    assert_eq!((o.quote, o.doc, o.rev), ("words", "source", "at"));
    let o = Options::read(&["tenet", "../clone", "--doc", "place"], &tool.fields).unwrap();
    assert_eq!((o.quote, o.doc, o.rev), ("words", "place", "at"));
}

#[test]
fn a_field_the_project_leaves_out_keeps_its_name() {
    let tool = configured(&[("doc", "source")]);
    let o = Options::read(&["tenet", "../clone"], &tool.fields).unwrap();
    assert_eq!((o.quote, o.doc, o.rev), ("quote", "source", "rev"));
}

#[test]
fn a_field_named_by_a_list_is_refused_and_not_passed_over() {
    let mut params = ToolParams::new();
    params.set("doc", vec!["source".to_owned(), "place".to_owned()]);
    let mut tool = QuoteCheck::default();
    tool.configure(&params);
    let why = Options::read(&["tenet", "../clone"], &tool.fields)
        .err()
        .expect("refused");
    assert!(
        why.contains("`doc`") && why.contains("[tools.quote-check]"),
        "{why}"
    );
    // THE CONTROL: the flag names the field for this run.
    assert!(
        Options::read(
            &["tenet", "../clone", "--doc", "source"],
            &configured(&[]).fields
        )
        .is_ok()
    );
}
