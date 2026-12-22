//! The reading the bare-type lints share: every line of a crate's source, as the code on it.
//!
//! A line scan reaches what a walk of signatures would miss, a cast, a let binding, a bound in a
//! `where` clause, and it reads a signature the same on one line or many, as long as each type's own
//! tokens stay together: a `&'a` with its `str` on the next line, which rustfmt does not write, is
//! not seen. What a line scan cannot tell on its own is code from the text around it, so each file
//! is masked first: comments and the insides of literals are blanked in place, which leaves every
//! line its own number.
//!
//! The type of a const generic parameter is blanked too, the one position a bare primitive is
//! permitted in. Only the primitive names are ever blanked there, so a lint that refuses something
//! else reads the same either way.

use mockspace_lint_rules::{LintContext, LintError};
use tree_sitter::Tree;

use crate::const_generic_parameters::without_const_generic_parameter_types;
use crate::util::{Category, err_in_file, line_lint_allowed};

/// One finding of `lint` for each line of the crate's code `refused` has a message for.
///
/// Nothing is read in a crate the lint does not hold for `category`. A `lint:allow(<lint>)` on the
/// reported line silences it.
pub(crate) fn findings(
    ctx: &LintContext,
    lint: &'static str,
    category: Category,
    refused: impl Fn(&str) -> Option<String>,
) -> Vec<LintError> {
    if !crate::nature::is_held_to(ctx, category) || ctx.should_skip_proc_macro_source_lint() {
        return Vec::new();
    }

    // every file under `src/`, or the one source of an engine that hands over no others
    let sources: Vec<(String, &str, &Tree)> = if ctx.all_sources().is_empty() {
        vec![("src/lib.rs".to_string(), ctx.source(), ctx.tree())]
    } else {
        ctx.all_sources()
            .iter()
            .map(|f| (f.rel_path.display().to_string(), f.text, f.tree()))
            .collect()
    };

    let mut out = Vec::new();
    for (rel_path, source, tree) in sources {
        let code = mockspace_extra_mask::masked(&without_const_generic_parameter_types(source, tree));
        for (at, (raw, code)) in source.lines().zip(code.lines()).enumerate() {
            if line_lint_allowed(raw, lint) {
                continue;
            }
            if let Some(message) = refused(code) {
                out.push(err_in_file(ctx, &rel_path, at + 1, lint, message));
            }
        }
    }
    out
}
