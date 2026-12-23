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
