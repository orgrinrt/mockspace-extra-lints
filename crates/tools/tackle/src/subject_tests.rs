//! How a subject is weighed and picked, over a registry in the shape of a canon: subjects are `subject::`
//! rows, a tenet names one in its `subject` field, a superseded tenet no longer binds, and `workflow` is
//! about how the project is built rather than about what it builds.

use std::path::{Path, PathBuf};

use mockspace::{RegistryView, RowFields};

use super::tests::{Map, Planted, about, run, run_about, run_in};
use super::*;

/// A registry with its reverse edges, built the way the engine builds them from the typed fields
/// a registry declares: `subject`, `cites` and `superseded_by`.
fn linked(rows: &[(&str, &[(&str, &str)])]) -> RegistryView {
    let mut map: Map<String, RowFields> = Map::new();
    let mut back: Map<String, Vec<String>> = Map::new();
    for (q, fields) in rows {
        let mut f = RowFields::new();
        for (k, v) in *fields {
            f.insert((*k).to_string(), (*v).to_string());
            let target = match *k {
                "subject" => Some("subject"),
                "cites" | "superseded_by" => Some("tenet"),
                _ => None,
            };
            if let Some(ns) = target {
                for id in v.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                    back.entry(format!("{ns}::{id}"))
                        .or_default()
                        .push((*q).to_string());
                }
            }
        }
        map.insert((*q).to_string(), f);
    }
    RegistryView::new(map, back)
}

fn sample_canon() -> RegistryView {
    linked(&[
        ("subject::sky", &[
            ("what", "The sky and its light."),
            ("keywords", "sun, dawn"),
        ]),
        ("subject::weather", &[
            ("what", "Weather fronts and rain."),
            ("keywords", "front, rain, moisture"),
        ]),
        ("subject::workflow", &[(
            "what",
            "How the project is built and checked.",
        )]),
        ("tenet::the_sun_rises", &[
            ("subject", "sky"),
            ("what", "The sun rises."),
        ]),
        ("tenet::the_sun_sets", &[
            ("subject", "sky"),
            ("what", "The sun sets."),
            ("cites", "the_sun_rises"),
        ]),
        ("tenet::dawn_is_grey", &[
            ("subject", "sky"),
            ("what", "Dawn is grey."),
            ("cites", "the_sun_rises"),
        ]),
        ("tenet::fronts_bring_rain", &[
            ("subject", "weather"),
            ("what", "A front brings rain."),
        ]),
    ])
}

#[test]
fn a_subject_with_research_behind_it_and_little_written_is_sent_to_read() {
    let p = Planted::new("sample-unread");
    p.file(
        "202610031000_weather/NOTES.md",
        "# Weather\n\nA front carries moisture and rain across the planet. A front stalls on \
         mountains. Rain falls where a front meets cold air. Moisture rises from the sea.\n",
    );
    let out = run_in(&p.0, &sample_canon(), &["next"]).output;
    assert!(out.contains("TACKLE NEXT: weather"), "{out}");
    assert!(out.contains("GO AND READ"), "{out}");
}

#[test]
fn the_workflow_subject_is_weighed_and_never_picked() {
    // `workflow` holds nothing, so it is the thinnest subject there is, and it
    // is about how the project is built rather than the game.
    let out = run(&sample_canon(), &["next"]).output;
    let line = out.lines().find(|l| {
        l.trim_end()
            .ends_with("workflow  (about the work, never picked)")
    });
    assert!(line.is_some(), "{out}");
    assert!(!out.contains("TACKLE NEXT: workflow"), "{out}");
}

#[test]
fn with_no_subject_named_about_the_work_the_thinnest_is_picked_whatever_it_is() {
    // THE CONTROL for the test above: `workflow` is held back because the project named it, not
    // because of its name, so with nothing named it is the thinnest subject and is picked.
    let out = run_about(
        Path::new("/nonexistent-mock-dir"),
        &sample_canon(),
        &["next"],
        &[],
    )
    .output;
    assert!(out.contains("TACKLE NEXT: workflow"), "{out}");
    assert!(!out.contains("about the work, never picked"), "{out}");
}

#[test]
fn the_subjects_about_the_work_come_from_the_tools_table() {
    let mut t = Tackle::default();
    assert!(
        t.config_keys().iter().any(|k| k.name == "about_the_work"),
        "the key is declared, so the engine hands it over"
    );
    let mut params = mockspace::tool::ToolParams::new();
    params.set("about_the_work", vec![
        "workflow".to_owned(),
        "tools".to_owned(),
    ]);
    t.configure(&params);
    assert_eq!(t.about_the_work, vec![
        "workflow".to_owned(),
        "tools".to_owned()
    ]);
    // A table that sets the key to an empty array names no subject.
    params.set("about_the_work", Vec::new());
    t.configure(&params);
    assert!(t.about_the_work.is_empty());
}

#[test]
fn a_superseded_tenet_counts_as_moving_and_not_as_written() {
    let reg = linked(&[
        ("subject::sky", &[("what", "The sky.")]),
        ("subject::time", &[("what", "The clock.")]),
        ("tenet::a", &[("subject", "sky"), ("what", "One.")]),
        ("tenet::b", &[("subject", "sky"), ("what", "Two.")]),
        ("tenet::c", &[
            ("subject", "sky"),
            ("what", "Three."),
            ("superseded_by", "a"),
        ]),
        ("tenet::d", &[
            ("subject", "sky"),
            ("what", "Four."),
            ("superseded_by", "b"),
        ]),
        ("tenet::e", &[
            ("subject", "sky"),
            ("what", "Five."),
            ("superseded_by", "b"),
        ]),
        ("tenet::f", &[("subject", "time"), ("what", "Six.")]),
        ("tenet::g", &[("subject", "time"), ("what", "Seven.")]),
    ]);
    let out = run(&reg, &["next"]).output;
    let sky: Vec<&str> = out
        .lines()
        .find(|l| l.trim_end().ends_with(" sky"))
        .unwrap_or_default()
        .split_whitespace()
        .collect();
    // ... rows  sups  open  subject
    assert_eq!(sky[sky.len() - 4 ..], ["2", "3", "0", "sky"], "{out}");
}

#[test]
fn a_tenet_marking_something_left_open_counts_as_a_named_hole() {
    let reg = linked(&[
        ("subject::sky", &[("what", "The sky.")]),
        ("subject::time", &[("what", "The clock.")]),
        ("tenet::a", &[
            ("subject", "sky"),
            ("what", "The colour of dusk is left open."),
        ]),
        ("tenet::b", &[
            ("subject", "sky"),
            ("what", "The sun rises."),
        ]),
        ("tenet::f", &[
            ("subject", "time"),
            ("what", "A day is long."),
        ]),
    ]);
    let out = run(&reg, &["next"]).output;
    let sky: Vec<&str> = out
        .lines()
        .find(|l| l.trim_end().ends_with(" sky"))
        .unwrap_or_default()
        .split_whitespace()
        .collect();
    assert_eq!(sky[sky.len() - 4 ..], ["2", "0", "1", "sky"], "{out}");
}

#[test]
fn the_subject_a_tenet_names_is_not_a_relation_between_tenets() {
    // Every tenet names its subject, so counting that edge makes every row look
    // connected. An island is a tenet citing no tenet and cited by none.
    let reg = sample_canon();
    let crates = std::collections::BTreeSet::new();
    let dirs: Vec<PathBuf> = Vec::new();
    let ctx = ToolContext {
        mock_dir:   Path::new("/nonexistent-mock-dir"),
        repo_root:  Path::new("/"),
        all_crates: &crates,
        src_dirs:   &dirs,
        args:       &[],
        stdin:      None,
        registry:   &reg,
    };
    let subjects: Vec<String> = ["sky", "weather", "workflow"].map(String::from).to_vec();
    let (raws, ..) = gather(&ctx, &subjects, &about());
    assert_eq!(
        raws["weather"].edges, 0,
        "a lone tenet naming its subject is an island"
    );
    assert_eq!(
        raws["sky"].edges, 4,
        "two citations, each counted from both ends"
    );
}
