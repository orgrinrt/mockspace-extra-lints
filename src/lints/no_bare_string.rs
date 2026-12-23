//! Lint: no bare `String` or non-static `&str` anywhere in source.
//!
//! Use `hilavitkutin_str::Str` (interned handle) or a `&'static str`
//! (compile-time literal). Bare `String` is heap-allocated and
//! forbidden by the no_alloc rule; non-static `&str` leaks unowned
//! borrowed state across API boundaries. A `str` with no reference before it is
//! refused in every position too: `Cow<'a, str>`, `Box<str>`, `*const str`, an
//! alias of it, and a bound that names it, such as `AsRef<str>`.
//!
//! Scans every line of code, comments and the insides of literals aside; any
//! appearance in any position is drift. Line-local `lint:allow(no-bare-string)`
//! is the only escape hatch, for foreign-crate boundaries.
//!
//! Where it applies is the crate's own nature, read by `crate::nature`, never a list.

use mockspace_lint_rules::{CrateLint, Lint, LintContext, LintError, Severity};

use crate::code_lines::Line;
use crate::util::{categories, is_ident_char, names_type, non_static_str_ref};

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
        crate::code_lines::findings_in_place(ctx, "no-bare-string", categories::STRING, |line| {
            if names_type(line.code, "String") {
                Some("bare `String`; use `hilavitkutin_str::Str`".to_string())
            } else if opens_non_static_str_ref(line) {
                Some("non-static `&str`; use `&'static str` or `hilavitkutin_str::Str`".to_string())
            } else {
                names_str_behind_no_reference(line).then(|| {
                    "`str` behind no `&'static`; use `&'static str` or `hilavitkutin_str::Str`".to_string()
                })
            }
        })
    }
}

/// Whether a reference to a `str` that is not `'static` opens on the line. It is read to its end
/// wherever that is, so one broken over lines is reported where its `&` stands.
fn opens_non_static_str_ref(line: Line) -> bool {
    line.code
        .match_indices('&')
        .any(|(at, _)| non_static_str_ref(&line.file[line.start + at ..]).is_some())
}

/// Whether the line names the type `str` with no reference to it: owned, behind a raw pointer, as an
/// argument of another type or of a bound, or alone. The parse tells the type from a variable and
/// from the module of the same name, inside a macro call as well.
fn names_str_behind_no_reference(line: Line) -> bool {
    names_type(line.code, "str")
        && line.code.match_indices("str").any(|(at, word)| {
            let at = line.start + at;
            line.tree
                .root_node()
                .descendant_for_byte_range(at, at + word.len())
                .is_some_and(|node| node.kind() == "primitive_type" && node.byte_range().len() == word.len())
                && !is_referred_to(&line.file[.. at])
        })
}

/// Whether the code before a type ends in a reference to it, `&`, a lifetime and `mut` in that order,
/// the last two each optional.
fn is_referred_to(before: &str) -> bool {
    let before = before.trim_end();
    let before = before
        .strip_suffix("mut")
        .filter(|rest| rest.ends_with(|c: char| c.is_whitespace() || c == '&' || c == '*'))
        .unwrap_or(before)
        .trim_end();
    let name = before.trim_end_matches(is_ident_char);
    name.strip_suffix('\'').unwrap_or(before).trim_end().ends_with('&')
}
