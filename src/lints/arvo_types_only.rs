//! Lint: arvo-types-only. The headline.
//!
//! arvo is where every numeric in this stack comes from. Bare core primitives
//! (`u8..u128`, `i8..i128`, `f32`, `f64`, `usize`, `isize`, `bool`)
//! do not exist in this stack: "as if they don't exist". Any
//! appearance of such a token anywhere in source is drift, not just
//! in public API.
//!
//! The lint scans every line of code, comments and the insides of literals
//! aside, for any word-boundary occurrence of a bare primitive identifier. This
//! includes (non-exhaustive):
//!
//! - fn signatures (params, return type, trait method sigs)
//! - struct fields (pub or private)
//! - enum discriminants and variant fields
//! - let / const / static bindings
//! - type aliases
//! - array element types (`[u32; N]`)
//! - cast expressions (`x as u32`)
//! - associated paths (`u32::MAX`, `bool::from_str`)
//! - tuple-field declarations (`pub struct Str(u32)`)
//!
//! A literal suffix is not among them, and the list said it was. The
//! scan wants a non-identifier byte on each side of the name, and a
//! suffix always has a digit or an underscore in front of it, so
//! `0u32`, `1_usize` and `0.0_f32` go unreported. Reaching them wants
//! the parse rather than the line. The catalogued arm is
//! `a_literal_suffix_still_reports` in
//! `tests/the_const_generic_parameter_is_excepted.rs`.
//!
//! One position is excepted, and only one: the type of a const generic
//! parameter. `pub struct Signed<const BITS: u32>;` passes, because a
//! const generic is where the bare form buys a smoother API and there
//! is nothing else to write there. The exception reaches the parameter
//! declaration and nothing else: an associated constant, an item
//! constant, a field and a cast all still report, including on the
//! same line as a parameter that passed. A literal suffix does not,
//! for the reason given above, and the exception has nothing to do
//! with it. The other
//! half of the rule, that the bare form is used there only where the
//! alternative is genuinely painful, is not something a scan can
//! judge, so it stays with whoever reviews the code.
//!
//! Escape hatch (single line): `// lint:allow(arvo-types-only) reason: ...; tracked: #N`
//! is only appropriate for foreign-crate boundary where the crate
//! demands a specific primitive and no arvo impl of its contract is
//! possible. Prefer dropping the crate over a long-lived allowance.
//!
//! Where it applies is the crate's own nature, read by `crate::nature`, never a list: a crate of
//! the stack that reaches `arvo`.

use mockspace_lint_rules::{CrateLint, Lint, LintContext, LintError, Severity};

use crate::util::{bare_primitive, categories};

pub struct ArvoTypesOnly;

impl Lint for ArvoTypesOnly {
    /// Walks `all_sources` itself, so the dispatcher must hand it the crate
    /// once rather than once per file. Left at the default it would report
    /// every finding once per file in the crate.
    fn per_file(&self) -> bool {
        false
    }

    fn name(&self) -> &'static str {
        "arvo-types-only"
    }

    fn default_severity(&self) -> Severity {
        Severity::HARD_ERROR
    }
}

impl CrateLint for ArvoTypesOnly {
    fn check(&self, ctx: &LintContext) -> Vec<LintError> {
        crate::code_lines::findings(ctx, "arvo-types-only", categories::NUMERIC, |code| {
            bare_primitive(code)
                .map(|prim| format!("bare `{prim}`; use an arvo type or a domain alias grounded on one"))
        })
    }
}
