//! A finding about a row stands on the line its file opens the row on, in every lint over the tenets.

use mockspace::RepoLint;

use crate::canon_rows::testkit::{check_in, scratch, view, write};

/// A tenet file with a finding of each lint about `a`, which opens on line 5.
const TENETS: &str = "# the sky

[[tenet]]
id = \"old\"
[[tenet]]
id = \"a\"
subject = \"nowhere\"
what = \"As old says.\"
related = [\"tenet::a\"]
";

#[test]
fn a_finding_about_a_tenet_stands_on_its_row() {
    let d = scratch("finding-place");
    write(&d, "mock/registry/tenet/sky.toml", TENETS);
    let reg = view(&[
        ("tenet::old", &[("superseded_by", "a"), ("subject", "sky")]),
        ("tenet::a", &[
            ("subject", "nowhere"),
            ("what", "As old says."),
            ("related", "tenet::a"),
        ]),
    ]);
    let lints: [Box<dyn RepoLint>; 4] = [
        crate::a_live_row_names_no_replaced_row_without_lineage::repo_lint(),
        crate::a_relation_adds_what_the_words_do_not::repo_lint(),
        crate::a_tenet_cites_what_its_words_name::repo_lint(),
        crate::a_tenet_names_a_subject::repo_lint(),
    ];
    for lint in lints {
        let found = check_in(lint.as_ref(), &d, &d.join("mock"), &reg);
        let about_a = found
            .iter()
            .find(|e| e.message.starts_with("`tenet::a`"))
            .unwrap_or_else(|| panic!("{}: {found:?}", lint.name()));
        assert_eq!(about_a.path.as_deref(), Some("mock/registry/tenet/sky.toml"), "{}", lint.name());
        assert_eq!(about_a.line, 5, "{}", lint.name());
    }
}
