use std::collections::BTreeMap;

use mockspace::RegistryView;
use mockspace::reading::Reading;

use super::Rows;

/// The rows of `tenet` in a repository whose registry holds `files`.
fn read(files: &[(&str, &str)]) -> Rows {
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path().canonicalize().unwrap();
    for (rel, text) in files {
        let path = root.join("mock/registry").join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let reading = Reading::new(&root);
    Rows::read(&reading.view(), &root.join("mock/registry"), &["tenet"])
}

/// A view of `tenet::a` with one field, joined as the engine joins it.
fn joined(field: &str, value: &str) -> RegistryView {
    let row = BTreeMap::from([(field.to_string(), value.to_string())]);
    RegistryView::new(BTreeMap::from([("tenet::a".to_string(), row)]), BTreeMap::new())
}

#[test]
fn an_entry_holding_a_comma_is_one_entry() {
    let rows = read(&[(
        "tenet/a.toml",
        "[[tenet]]\nid = \"a\"\nrules_out = [\n    \"the fold runs per (phase, morsel), not per frame\",\n    \" village \",\n    \"\",\n]\n",
    )]);
    let reg = joined("rules_out", "the fold runs per (phase, morsel), not per frame,  village , ");
    assert_eq!(rows.list(&reg, "tenet::a", "rules_out"), [
        "the fold runs per (phase, morsel), not per frame",
        "village"
    ]);
}

#[test]
fn a_row_no_file_writes_is_read_from_the_view() {
    let reg = joined("cites", "b, c");
    assert_eq!(Rows::default().list(&reg, "tenet::a", "cites"), ["b", "c"]);
    let elsewhere = read(&[("x.toml", "[[tenet]]\nid = \"b\"\ncites = [\"d\"]\n")]);
    assert_eq!(elsewhere.list(&reg, "tenet::a", "cites"), ["b", "c"]);
    assert!(elsewhere.list(&reg, "tenet::a", "related").is_empty());
    let written = read(&[("x.toml", "[[tenet]]\nid = \"a\"\ncites = [\"{which}\"]\n")]);
    assert_eq!(written.list(&reg, "tenet::a", "cites"), ["b", "c"], "the view answered it");
}

#[test]
fn a_finding_stands_on_the_line_its_row_opens_on() {
    let rows = read(&[
        ("tenet/a.toml", "# the sky\n\n[[tenet]]\nid = \"z\"\n\n[[tenet]]\nwhat = \"x\"\nid = \"a\"\n"),
        ("subject.toml", "[[subject]]\nid = \"a\"\nwhat = \"a tenet is not here\"\n"),
        ("broken.toml", "[[tenet]\nid = \"b\"\n"),
    ]);
    let at = |q: &str| {
        let e = rows.finding("a-lint", q, "m".to_string());
        (e.path, e.line)
    };
    let file = Some("mock/registry/tenet/a.toml".to_string());
    assert_eq!(at("tenet::z"), (file.clone(), 3));
    assert_eq!(at("tenet::a"), (file, 6));
    assert_eq!(at("subject::a"), (None, 0), "a namespace that was not asked for");
    assert_eq!(at("tenet::b"), (None, 0), "a file that does not read");
}

#[test]
fn an_entry_beside_an_expression_keeps_its_comma() {
    let rows = read(&[(
        "a.toml",
        "[[tenet]]\nid = \"a\"\nrules_out = [\"x, y\", \"{{ term::c }}\", \"z, w\"]\ncites = [\"{{ a }}\", \"{{ b }}\"]\n",
    )]);
    let reg = joined("rules_out", "x, y, one, two, z, w");
    assert_eq!(rows.list(&reg, "tenet::a", "rules_out"), ["x, y", "one, two", "z, w"]);
    let reg = joined("cites", "one, two");
    assert_eq!(rows.list(&reg, "tenet::a", "cites"), ["one", "two"], "no telling, so at the join");
    let twice = read(&[("a.toml", "[[tenet]]\nid = \"a\"\ncites = [\"{{ e }}\", \"b\", \"{{ f }}\"]\n")]);
    let reg = joined("cites", "a, b, b, z");
    assert_eq!(twice.list(&reg, "tenet::a", "cites"), ["a", "b", "b", "z"], "nor here");
    let over = read(&[("a.toml", "[[tenet]]\nid = \"a\"\ncites = [\"{{ e }}\", \"a, a\", \"{{ f }}\"]\n")]);
    let reg = joined("cites", "v, a, a, a, z");
    assert_eq!(over.list(&reg, "tenet::a", "cites").len(), 5, "one overlapping the first is a second");
}

#[test]
fn a_directory_the_engine_does_not_read_is_not_read() {
    let rows = read(&[
        (".old/t.toml", "\n[[tenet]]\nid = \"a\"\n"),
        ("t.toml", "[[tenet]]\nid = \"a\"\n"),
    ]);
    let e = rows.finding("a-lint", "tenet::a", String::new());
    assert_eq!((e.path.as_deref(), e.line), (Some("mock/registry/t.toml"), 1));
    assert_eq!(rows.iter().count(), 1);
}

#[test]
fn a_namespace_is_read_under_any_spelling_the_engine_folds() {
    let rows = read(&[("t.toml", "[[Tenet]]\nid = \"a\"\ncites = [\"b, c\"]\n")]);
    assert_eq!(rows.list(&joined("cites", "b, c"), "tenet::a", "cites"), ["b, c"]);
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path().canonicalize().unwrap();
    std::fs::write(root.join("r.toml"), "[[design-rule]]\nid = \"a\"\n").unwrap();
    let reading = Reading::new(&root);
    let rows = Rows::read(&reading.view(), &root, &["design_rule"]);
    assert_eq!(rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["design_rule::a"]);
}
