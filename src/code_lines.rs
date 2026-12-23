//! The reading the bare-type lints share: every line of a crate's source, as the code on it.
//!
//! A line scan reaches what a walk of signatures would miss, a cast, a let binding, a bound in a
//! `where` clause, and it reads a signature the same on one line or many. What a
//! line scan cannot tell on its own is code from the text around it, so each file is masked first:
//! comments and the insides of literals are blanked in place, which leaves every line its own number.
//!
//! The type of a const generic parameter is blanked too, the one position a bare primitive is
//! permitted in. Only the primitive names are ever blanked there, so a lint that refuses something
//! else reads the same either way.

use mockspace_lint_rules::{LintContext, LintError};
use tree_sitter::Tree;

use crate::const_generic_parameters::without_const_generic_parameter_types;
use crate::util::{Category, err_in_file};

/// One finding of `lint` for each line of the crate's code `refused` has a message for.
///
/// Nothing is read in a crate the lint does not hold for `category`. A `lint:allow(<lint>)` is the
/// engine's to honour, over the line reported here.
pub(crate) fn findings(
    ctx: &LintContext,
    lint: &'static str,
    category: Category,
    refused: impl Fn(&str) -> Option<String>,
) -> Vec<LintError> {
    findings_in_place(ctx, lint, category, |line| refused(line.code))
}

/// [`findings`] for a lint whose refused form a line alone does not tell.
pub(crate) fn findings_in_place(
    ctx: &LintContext,
    lint: &'static str,
    category: Category,
    refused: impl Fn(Line<'_>) -> Option<String>,
) -> Vec<LintError> {
    if !crate::nature::is_held_to(ctx, category) || ctx.should_skip_proc_macro_source_lint() {
        return Vec::new();
    }

    let mut out = Vec::new();
    for (rel_path, source, tree) in sources(ctx) {
        let code = mockspace_extra_mask::masked(&without_const_generic_parameter_types(source, tree));
        let mut start = 0;
        for (at, line) in code.split_inclusive('\n').enumerate() {
            let place = Line {
                code: line.trim_end_matches(['\r', '\n']),
                start,
                file: &code,
                tree,
            };
            if let Some(message) = refused(place) {
                out.push(err_in_file(ctx, &rel_path, at + 1, lint, message));
            }
            start += line.len();
        }
    }
    out
}

/// One line of a file's code, and where it stands in the file.
#[derive(Clone, Copy)]
pub(crate) struct Line<'a> {
    pub code:  &'a str,
    /// The offset the line starts at, in `file` and in `tree` alike.
    pub start: usize,
    /// The file's code whole, masked, so an offset reads the same in it as in the source.
    pub file:  &'a str,
    pub tree:  &'a Tree,
}

/// Every file under `src/` with its path, its text and its tree, or the one source of an engine that
/// hands over no others.
fn sources<'a>(ctx: &LintContext<'a>) -> Vec<(String, &'a str, &'a Tree)> {
    if ctx.all_sources().is_empty() {
        return vec![("src/lib.rs".to_string(), ctx.source(), ctx.tree())];
    }
    ctx.all_sources()
        .iter()
        .map(|f| (f.rel_path.display().to_string(), f.text, f.tree()))
        .collect()
}
