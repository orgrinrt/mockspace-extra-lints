//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The words a tenet rules out: how a line is read, which files are, what lets a line through, and the
//! two verbs that report it. The fixtures rule out an invented word, `zorblax`, so that no file of the
//! repository these tests sit in names a word the real canon rules out.

use std::path::Path;

use crate::retired_words::{
    EXCUSE_REACH,
    Retiring,
    names,
    scanned,
    split_text,
    unit_of,
    words,
};
use crate::tests::layout;

/// The lines of a text that stand, which is what the lint holds a unit to.
fn scan_text(rel: &Path, body: &str, rules: &[Retiring]) -> Vec<crate::retired_words::Hit> {
    split_text(rel, body, rules, &layout()).0
}

fn w(text: &str) -> Vec<String> {
    words(text)
}

pub(crate) fn rule() -> Retiring {
    Retiring {
        id:    "there_is_no_zorblax".to_owned(),
        terms: vec!["zorblax".to_owned(), "zorblaxes".to_owned(), "first zorblax".to_owned()],
    }
}

#[test]
fn an_identifier_is_read_as_the_words_it_is_made_of() {
    assert_eq!(w("ZorblaxVolume"), ["zorblax", "volume"]);
    assert_eq!(w("zorblax_cells"), ["zorblax", "cells"]);
    assert_eq!(w("HTTPServer"), ["http", "server"]);
    assert_eq!(w("zorblax2"), ["zorblax", "2"]);
    assert_eq!(w("`Zorblax`::new(3)"), ["zorblax", "new", "3"]);
    assert_eq!(w("contract"), ["contract"]);
}

#[test]
fn a_word_that_contains_a_retired_one_is_not_it() {
    let term = w("zorblax");
    for line in ["pazorblax", "zorblaxer", "unzorblaxed", "zorblaxes are many"] {
        assert!(!names(&w(line), &term), "{line}");
    }
    for line in ["ZorblaxVolume", "a zorblax", "zorblax_cells", "(Zorblax)", "// zorblax."] {
        assert!(names(&w(line), &term), "{line}");
    }
}

#[test]
fn a_term_of_several_words_matches_only_those_words_in_a_row() {
    let term = w("first zorblax");
    assert!(names(&w("the first zorblax of a meadow"), &term));
    assert!(names(&w("FirstZorblax"), &term));
    assert!(!names(&w("the first and then a zorblax"), &term));
    assert!(!names(&w("zorblax first"), &term));
    assert!(!names(&w("anything"), &w("")));
}

#[test]
fn a_line_near_the_ruling_tenet_is_a_sentence_about_the_retirement() {
    let rules = [rule()];
    let near = format!("{}there_is_no_zorblax\n", "a zorblax stands here\n");
    assert!(scan_text(Path::new("mock/DESIGN.md.tmpl"), &near, &rules).is_empty());
    let gap = "\n".repeat(EXCUSE_REACH);
    let within = format!("a zorblax stands here{gap}after `there_is_no_zorblax`\n");
    assert!(scan_text(Path::new("mock/DESIGN.md.tmpl"), &within, &rules).is_empty());
    let beyond = format!("a zorblax stands here\n{gap}after `there_is_no_zorblax`\n");
    assert_eq!(
        scan_text(Path::new("mock/DESIGN.md.tmpl"), &beyond, &rules).len(),
        1
    );
    let other = "a zorblax stands here, after `there_is_no_zorblax_at_all`\n";
    assert_eq!(
        scan_text(Path::new("mock/DESIGN.md.tmpl"), other, &rules).len(),
        1
    );
}

#[test]
fn a_line_is_one_hit_however_many_terms_it_names() {
    let rules = [rule()];
    let hits = scan_text(
        Path::new("mock/a.md.tmpl"),
        "the first zorblax and a zorblax\n",
        &rules,
    );
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].line, 1);
}

#[test]
fn only_designs_code_content_shaders_and_the_root_readme_are_read() {
    for p in [
        "mock/DESIGN.md.tmpl",
        "mock/crates/kaski-clock/DESIGN.md.tmpl",
        "mock/crates/kaski-clock/src/lib.rs",
        "mock/lints/a.rs",
        "content/kaski/items.toml",
        "mock/crates/kaski-render/shaders/a.slang",
        "mock/crates/kaski-render/shaders/a.wgsl",
        "README.md",
    ] {
        assert!(scanned(Path::new(p), &layout()), "{p}");
    }
    for p in [
        "mock/research/202610241000_x/NOTES.md",
        "mock/design_rounds/202610240930_topic.x.md",
        "mock/registry/tenet/planet.toml",
        "mockspace.toml",
        "docs/PLANET.md",
        "crates/README.md",
    ] {
        assert!(!scanned(Path::new(p), &layout()), "{p}");
    }
}

#[test]
fn a_file_belongs_to_the_unit_the_debt_list_names() {
    for (p, unit) in [
        ("mock/crates/kaski-clock/src/lib.rs", "kaski-clock"),
        ("mock/crates/kaski-clock/DESIGN.md.tmpl", "kaski-clock"),
        ("mock/lints/a.rs", "lints"),
        ("mock/tools/canon/src/lib.rs", "tools"),
        ("mock/DESIGN.md.tmpl", "workspace"),
        ("content/kaski/items.toml", "content"),
    ] {
        assert_eq!(unit_of(Path::new(p), &layout()), unit, "{p}");
    }
}
