//! Lint: no bare `Option<T>` anywhere in source. Use `notko::Maybe<T>`.
//!
//! Scans every line of code, comments and the insides of literals aside. Any
//! appearance of the `Option` type name (word boundary, followed by `<` or used
//! as the standalone type) is drift, regardless of context: pub API, private
//! impl, let bindings, struct fields, match arms with
//! `Option::Some(...)`, etc. The only form that passes silently is
//! an explicit `lint:allow(no-bare-option)` on the offending line.
//!
//! Allowed via line-local exemption when implementing a std trait
//! method whose signature is fixed externally
//! (`fn next(&mut self) -> Option<Self::Item>`).
//!
//! Where it applies is the crate's own nature, read by `crate::nature`, never a list.

use mockspace_lint_rules::{CrateLint, Lint, LintContext, LintError, Severity};

use crate::util::{categories, names_type};

pub struct NoBareOption;

impl Lint for NoBareOption {
    /// Walks `all_sources` itself, so the dispatcher must hand it the crate
    /// once rather than once per file. Left at the default it would report
    /// every finding once per file in the crate.
    fn per_file(&self) -> bool {
        false
    }

    fn name(&self) -> &'static str {
        "no-bare-option"
    }

    fn default_severity(&self) -> Severity {
        Severity::HARD_ERROR
    }
}

impl CrateLint for NoBareOption {
    fn check(&self, ctx: &LintContext) -> Vec<LintError> {
        crate::code_lines::findings(ctx, "no-bare-option", categories::FALLIBILITY, |code| {
            names_type(code, "Option").then(|| "bare `Option`; use `notko::Maybe<T>`".to_string())
        })
    }
}
