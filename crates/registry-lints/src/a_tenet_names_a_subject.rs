//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! `a-tenet-names-a-subject`: every tenet names a subject that is a row.
//!
//! A tenet is `tenet::<id>` and what it is about is its `subject` field, which is what the registry's
//! graph reads. The file a tenet is written in is no part of that: any number of files, under any
//! names, may hold tenets, and moving a tenet to another file changes nothing about it.

use std::path::Path;

use mockspace::{Lint, LintError, RepoContext, RepoLint, Severity, View};

use crate::canon_rows::tenet_rows;

pub fn repo_lint() -> Box<dyn RepoLint> {
    Box::new(ATenetNamesASubject)
}

const NAME: &str = "a-tenet-names-a-subject";

struct ATenetNamesASubject;

impl Lint for ATenetNamesASubject {
    fn name(&self) -> &'static str {
        NAME
    }

    fn default_severity(&self) -> Severity {
        Severity::HARD_ERROR
    }
}

impl RepoLint for ATenetNamesASubject {
    fn check_repo(&self, ctx: &RepoContext) -> Vec<LintError> {
        check(ctx.view(), ctx.mock_dir, ctx.registry())
    }
}

fn check(view: &View<'_>, mock_dir: &Path, reg: &mockspace::RegistryView) -> Vec<LintError> {
    let is_subject = |s: &str| reg.row(&format!("subject::{s}")).is_some();
    let rows = tenet_rows(view, mock_dir);
    // every row a file writes, a second one by the same id among them, each judged where it stands
    rows.iter()
        .filter_map(|row| {
            let q = &row.name;
            let message = match row.text("subject") {
                None => format!("`{q}` names no subject; give it `subject = \"<subject>\"`"),
                Some(subject) if !is_subject(subject) => format!(
                    "`{q}` names `{subject}`, which is not a subject; name a `subject` row, or add the subject"
                ),
                Some(_) => return None,
            };
            Some(row.finding(NAME, message))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canon_rows::testkit::{check, scratch, view, write};

    fn reg() -> mockspace::RegistryView {
        view(&[
            ("subject::sky", &[("what", "The sky.")]),
            ("subject::time", &[("what", "The clock.")]),
        ])
    }

    fn findings(d: &Path) -> Vec<String> {
        let r = reg();
        check(&ATenetNamesASubject, d, &r)
            .into_iter()
            .map(|e| e.message)
            .collect()
    }

    #[test]
    fn a_tenet_passes_in_any_file_under_any_name_at_any_depth() {
        let d = scratch("names-anywhere");
        write(
            &d,
            "registry/tenet/sky.toml",
            "[[tenet]]\nid = \"a\"\nsubject = \"time\"\n",
        );
        write(
            &d,
            "registry/tenet.toml",
            "[[tenet]]\nid = \"b\"\nsubject = \"sky\"\n",
        );
        write(
            &d,
            "registry/tenet/weather.toml",
            "[[tenet]]\nid = \"c\"\nsubject = \"sky\"\n",
        );
        write(
            &d,
            "registry/a/b/c/anything.toml",
            "[[tenet]]\nid = \"d\"\nsubject = \"time\"\n",
        );
        assert!(findings(&d).is_empty(), "{:?}", findings(&d));
    }

    #[test]
    fn a_file_holding_no_tenet_is_no_finding() {
        let d = scratch("names-empty");
        write(&d, "registry/tenet/weather.toml", "# nothing yet\n");
        assert!(findings(&d).is_empty(), "{:?}", findings(&d));
    }

    #[test]
    fn a_tenet_naming_no_subject_is_reported() {
        let d = scratch("names-none");
        write(&d, "registry/tenet/sky.toml", "[[tenet]]\nid = \"a\"\n");
        let f = findings(&d);
        assert_eq!(f.len(), 1, "{f:?}");
        assert!(
            f[0].contains("tenet::a") && f[0].contains("names no subject"),
            "{f:?}"
        );
    }

    #[test]
    fn a_subject_that_is_not_a_row_is_reported() {
        let d = scratch("names-unknown");
        write(
            &d,
            "registry/tenet/sky.toml",
            "[[tenet]]\nid = \"a\"\nsubject = \"weather\"\n",
        );
        let f = findings(&d);
        assert!(
            f.iter().any(|m| {
                m.contains("tenet::a") && m.contains("`weather`") && m.contains("not a subject")
            }),
            "{f:?}"
        );
    }
    #[test]
    fn a_second_row_by_the_same_id_is_reported_where_it_stands() {
        let d = scratch("names-twice");
        write(&d, "registry/x.toml", "[[tenet]]\nid = \"a\"\nsubject = \"sky\"\n");
        write(&d, "registry/y.toml", "\n[[tenet]]\nid = \"a\"\n");
        let r = reg();
        let f = check(&ATenetNamesASubject, &d, &r);
        assert_eq!(f.len(), 1, "{f:?}");
        assert_eq!((f[0].path.as_deref(), f[0].line), (Some("registry/y.toml"), 2));
    }

    #[test]
    fn a_quote_line_that_opens_with_a_bracket_ends_no_row() {
        let d = scratch("names-bracket");
        write(
            &d,
            "registry/x.toml",
            "[[tenet]]\nid = \"a\"\nwhat = \"\"\"\n[[the shape]] of a row\n[a table]\n[[tenet]]\n\"\"\"\nsubject = \"sky\"\n",
        );
        assert_eq!(findings(&d), Vec::<String>::new());
    }

    #[test]
    fn a_quote_over_lines_that_writes_like_a_field_is_no_field() {
        let d = scratch("names-quote");
        write(
            &d,
            "registry/x.toml",
            "[[tenet]]\nid = \"a\"\nwhat = \"\"\"\nsubject = \"nowhere\"\n\"\"\"\nsubject = \"sky\" # up there\n",
        );
        assert!(findings(&d).is_empty(), "{:?}", findings(&d));
    }
}
