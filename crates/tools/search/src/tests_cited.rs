//! Which documents a search says a row cites: the ones the engine's own reading of a citation reaches.

use std::collections::BTreeMap;

use mockspace::RegistryView;
use mockspace::tool::Outcome;

use crate::tests::{Planted, no_rows, output};

const NOTE: &str = "mock/research/202611120700_data-ref-architecture/017_shadow.md";
const PANEL: &str = "panels/first/SUMMARY.md";

/// A repository with a research note, a second one no row cites, and a document under a root the
/// project declares, each holding the subject.
fn planted(name: &str) -> Planted {
    let p = Planted::new(name);
    p.file(
        "mockspace.toml",
        "[ref.roots.research]\npath = \"mock/research\"\n\n[ref.roots.panel]\npath = \"panels\"\n",
    )
    .file(
        NOTE,
        "# The shadow tree\n\nThe shadow tree holds templates and proposals.\n",
    )
    .file(
        "mock/research/other.md",
        "# Another\n\nThe shadow tree again.\n",
    )
    .file(PANEL, "# What was said\n\nThe shadow tree, by the panel.\n");
    p.refresh();
    p
}

/// A registry of rows each carrying its citations in `field`, as the engine joins a list.
fn citing(field: &str, rows: &[(&str, &str)]) -> RegistryView {
    let rows = rows
        .iter()
        .map(|(q, cited)| {
            let fields = BTreeMap::from([(field.to_string(), (*cited).to_string())]);
            ((*q).to_string(), fields)
        })
        .collect();
    RegistryView::new(rows, BTreeMap::new())
}

/// The mark a report gives the document at `path`: what stands between its brackets.
fn mark(out: &str, path: &str) -> String {
    let line = out
        .lines()
        .find(|l| l.contains(&format!("{path}:")) && l.contains('['))
        .unwrap_or_else(|| panic!("`{path}` is not listed: {out}"));
    line.split_once('[')
        .unwrap()
        .1
        .split([']', ','])
        .next()
        .unwrap()
        .to_string()
}

#[test]
fn a_citation_in_the_standards_spelling_marks_the_document_it_reaches() {
    let p = planted("cited");
    let reg = citing("provenance", &[
        (
            "tenet::a",
            "research::t202611120700_data_ref_architecture::t017_shadow::the_shadow_tree",
        ),
        (
            "tenet::b",
            "research::t202611120700_data_ref_architecture::t017_shadow::1..3, panel::first::summary::what_was_said",
        ),
    ]);
    let out = output(&p.ask(&reg, &["shadow", "tree"])).to_string();
    assert_eq!(mark(&out, NOTE), "cited by 2 rows", "{out}");
    assert_eq!(mark(&out, PANEL), "cited by 1 row", "{out}");
    assert_eq!(mark(&out, "mock/research/other.md"), "UNCITED", "{out}");
}

#[test]
fn a_filter_for_what_no_row_cites_drops_what_one_does() {
    let p = planted("uncited");
    let reg = citing("provenance", &[(
        "tenet::a",
        "research::t202611120700_data_ref_architecture::t017_shadow::the_shadow_tree",
    )]);
    let out = output(&p.ask(&reg, &["shadow", "tree", "--uncited"])).to_string();
    assert!(!out.contains(&format!("{NOTE}:")), "{out}");
    // THE CONTROL: with no row citing it, the same question lists it.
    let out = output(&p.ask(&no_rows(), &["shadow", "tree", "--uncited"])).to_string();
    assert!(out.contains(&format!("{NOTE}:")), "{out}");
}

#[test]
fn a_row_citing_one_document_twice_is_one_row() {
    let p = planted("twice");
    let note = "research::t202611120700_data_ref_architecture::t017_shadow";
    let reg = citing("provenance", &[(
        "tenet::a",
        &format!("{note}::1, {note}::3"),
    )]);
    let out = output(&p.ask(&reg, &["shadow", "tree"])).to_string();
    assert_eq!(mark(&out, NOTE), "cited by 1 row", "{out}");
}

#[test]
fn a_config_that_does_not_read_is_said_and_not_answered_as_uncited() {
    let p = planted("unread");
    p.file("mockspace.toml", "[ref.roots.panel\n");
    p.refresh();
    let r = p.ask(&no_rows(), &["shadow", "tree"]);
    assert!(
        matches!(r.outcome, Outcome::Inconclusive { .. }),
        "{}",
        r.output
    );
}

#[test]
fn every_field_that_cites_is_read_and_a_heading_or_extension_too_many_still_reaches() {
    let p = planted("fields");
    let note = "research::t202611120700_data_ref_architecture::t017_shadow";
    for (field, cited) in [
        ("cites", format!("{note}::the_shadow_tree")),
        ("related", format!("{note}::no_such_heading")),
        ("provenance", format!("{note}<md>::the_shadow_tree")),
    ] {
        let out = output(&p.ask(&citing(field, &[("tenet::a", &cited)]), &["shadow", "tree"]))
            .to_string();
        assert_eq!(mark(&out, NOTE), "cited by 1 row", "{field}: {out}");
    }
}

#[test]
fn a_listing_with_no_words_marks_what_a_row_cites_as_a_question_does() {
    let p = planted("listing");
    let reg = citing("provenance", &[(
        "tenet::a",
        "panel::first::summary::what_was_said",
    )]);
    let out = output(&p.ask(&reg, &["--newest"])).to_string();
    assert_eq!(mark(&out, PANEL), "cited by 1 row", "{out}");
    assert_eq!(mark(&out, NOTE), "UNCITED", "{out}");
}

#[test]
fn a_root_written_the_long_way_round_reaches_its_documents_and_one_outside_cites_none() {
    let p = planted("roundabout");
    let outside = p.repo.parent().unwrap().join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("far.md"), "# Far\n").unwrap();
    p.file(
        "mockspace.toml",
        "[ref.roots.research]\npath = \"mock/../mock/./research\"\n\n[ref.roots.far]\npath = \"../outside\"\n",
    );
    p.refresh();
    let note = "research::t202611120700_data_ref_architecture::t017_shadow::the_shadow_tree";
    let reg = citing("provenance", &[(
        "tenet::a",
        &format!("{note}, far::far::far"),
    )]);
    let out = output(&p.ask(&reg, &["shadow", "tree"])).to_string();
    assert_eq!(mark(&out, NOTE), "cited by 1 row", "{out}");
    assert!(
        out.contains("  1 of the "),
        "the document outside the repository is not counted: {out}"
    );
}

#[test]
fn many_citations_list_a_directory_once() {
    let p = planted("listed");
    let rows: Vec<String> = (0 .. 50).map(|n| format!("tenet::row_{n}")).collect();
    let note = "research::t202611120700_data_ref_architecture::t017_shadow::the_shadow_tree";
    let rows: Vec<(&str, &str)> = rows.iter().map(|q| (q.as_str(), note)).collect();
    let before = mockspace_registry::dir_reads();
    let out = output(&p.ask(&citing("provenance", &rows), &["shadow", "tree"])).to_string();
    let read = mockspace_registry::dir_reads() - before;
    assert_eq!(mark(&out, NOTE), "cited by 50 rows", "{out}");
    assert_eq!(read, 2, "the root and the note's directory, each once");
}

#[cfg(unix)]
#[test]
fn a_repository_reached_through_a_link_marks_what_it_cites() {
    let p = planted("linked");
    let link = p.repo.parent().unwrap().join("link");
    std::os::unix::fs::symlink(&p.repo, &link).unwrap();
    let through = Planted {
        repo:  link,
        index: p.index.clone(),
    };
    through.refresh();
    let note = "research::t202611120700_data_ref_architecture::t017_shadow::the_shadow_tree";
    let out = output(
        &through.ask(&citing("provenance", &[("tenet::a", note)]), &[
            "shadow", "tree",
        ]),
    )
    .to_string();
    assert_eq!(mark(&out, NOTE), "cited by 1 row", "{out}");
}
