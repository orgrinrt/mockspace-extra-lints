//! Lint: no bare numeric primitive anywhere in source.
//!
//! Scans the whole source rather than public signatures alone, because
//! the rule it enforces is that arvo is where every numeric comes from.
//! Bare `u*`/`i*`/`f*`/`usize`/`isize`/`bool` do not exist
//! in this stack, not in pub API, not in private fields, not in
//! expressions and not in casts. A literal suffix is the one the line
//! scan cannot reach, because it always carries a digit or an
//! underscore in front of the name; the gap is catalogued in
//! `tests/the_const_generic_parameter_is_excepted.rs`.
//!
//! One position is excepted, and only one: the type of a const generic
//! parameter, where the bare form buys a smoother API and there is
//! nothing else to write. The exception reaches the parameter
//! declaration and nothing else, so an associated constant, an item
//! constant, a field and a cast all still report. A literal suffix
//! does not, for the reason given above, which is a property of the
//! scan rather than of the exception.
//!
//! This lint is retained alongside `arvo-types-only` so configs that
//! named it still apply; the two are semantically equivalent today.
//! Prefer `arvo-types-only` in new configs.
//!
//! Where it applies is the crate's own nature, read by `crate::nature`, never a list.

use mockspace_lint_rules::{CrateLint, Lint, LintContext, LintError, Severity};

use crate::util::{bare_primitive, categories};

pub struct NoBareNumeric;

impl Lint for NoBareNumeric {
    /// Walks `all_sources` itself, so the dispatcher must hand it the crate
    /// once rather than once per file. Left at the default it would report
    /// every finding once per file in the crate.
    fn per_file(&self) -> bool {
        false
    }

    fn name(&self) -> &'static str {
        "no-bare-numeric"
    }

    fn default_severity(&self) -> Severity {
        Severity::HARD_ERROR
    }
}

impl CrateLint for NoBareNumeric {
    fn check(&self, ctx: &LintContext) -> Vec<LintError> {
        crate::code_lines::findings(ctx, "no-bare-numeric", categories::NUMERIC, |code| {
            bare_primitive(code).map(|prim| {
                format!("bare `{prim}`; wrap in an arvo type or a domain alias grounded on one")
            })
        })
    }
}
