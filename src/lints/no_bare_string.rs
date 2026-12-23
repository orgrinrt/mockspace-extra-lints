//! Lint: no bare `String` or non-static `&str` anywhere in source.
//!
//! Use `hilavitkutin_str::Str` (interned handle) or a `&'static str`
//! (compile-time literal). Bare `String` is heap-allocated and
//! forbidden by the no_alloc rule; non-static `&str` leaks unowned
//! borrowed state across API boundaries.
//!
//! Scans every line of code, comments and the insides of literals aside; any
//! appearance in any position is drift. Line-local `lint:allow(no-bare-string)`
//! is the only escape hatch, for foreign-crate boundaries.
//!
//! Where it applies is the crate's own nature, read by `crate::nature`, never a list.

use mockspace_lint_rules::{CrateLint, Lint, LintContext, LintError, Severity};

use crate::util::{categories, names_type, non_static_str_ref};

pub struct NoBareString;

impl Lint for NoBareString {
    /// Walks `all_sources` itself, so the dispatcher must hand it the crate
    /// once rather than once per file. Left at the default it would report
    /// every finding once per file in the crate.
    fn per_file(&self) -> bool {
        false
    }

    fn name(&self) -> &'static str {
        "no-bare-string"
    }

    fn default_severity(&self) -> Severity {
        Severity::HARD_ERROR
    }
}

impl CrateLint for NoBareString {
    fn check(&self, ctx: &LintContext) -> Vec<LintError> {
        crate::code_lines::findings_with_rest(ctx, "no-bare-string", categories::STRING, |code, rest| {
            if names_type(code, "String") {
                Some("bare `String`; use `hilavitkutin_str::Str`".to_string())
            } else {
                opens_non_static_str_ref(code, rest).then(|| {
                    "non-static `&str`; use `&'static str` or `hilavitkutin_str::Str`".to_string()
                })
            }
        })
    }
}

/// Whether a reference to a `str` that is not `'static` opens on the line `code`. `rest` is the code
/// from the line's start to the end of the file, so a reference broken over lines is read whole and
/// reported where its `&` stands.
fn opens_non_static_str_ref(code: &str, rest: &str) -> bool {
    code.match_indices('&')
        .any(|(at, _)| non_static_str_ref(&rest[at ..]).is_some())
}
