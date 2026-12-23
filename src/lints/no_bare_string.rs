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
use tree_sitter::Node;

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
/// argument of another type or of a bound, or alone.
fn names_str_behind_no_reference(line: Line) -> bool {
    names_type(line.code, "str")
        && line.code.match_indices("str").any(|(at, word)| {
            let at = line.start + at;
            let (before, after) = (&line.file[.. at], &line.file[at + word.len() ..]);
            line.tree
                .root_node()
                .descendant_for_byte_range(at, at + word.len())
                .filter(|node| node.kind() == "primitive_type" && node.byte_range().len() == word.len())
                .is_some_and(|node| !is_among_tokens(node) || is_a_type_among_tokens(before, after))
                && !is_referred_to(before)
        })
}

/// Whether the node is in a macro's call or body or in an attribute, which the parse holds as tokens. It
/// marks the word `str` there whatever it is: a type, the module, a variable or a field.
fn is_among_tokens(node: Node) -> bool {
    std::iter::successors(node.parent(), |n| n.parent()).any(|n| {
        matches!(
            n.kind(),
            "token_tree" | "token_tree_pattern" | "token_repetition" | "token_repetition_pattern"
        )
    })
}

/// Whether a `str` among tokens stands where a type is written: closed in by an angle bracket with no
/// space between, behind a raw pointer or as what is returned. A comparison is written with spaces, and
/// in any other place the word may as well be a variable, so there it is left alone.
fn is_a_type_among_tokens(before: &str, after: &str) -> bool {
    let opened = ["->", "*const", "*mut"].iter().any(|t| before.trim_end().ends_with(t));
    let bracketed = before.ends_with('<') || after.starts_with('>');
    let after = after.trim_start();
    (opened || bracketed) && !after.starts_with("::") && !after.starts_with('.')
}

/// Whether the code before a type ends in a reference the type is settled by: one written `&`, a
/// lifetime and `mut` in that order, the last two each optional, which [`opens_non_static_str_ref`]
/// reads, or one to a type in parentheses that is `'static`.
fn is_referred_to(before: &str) -> bool {
    let direct = before.trim_end();
    let before = direct.trim_end_matches(|c: char| c == '(' || c.is_whitespace());
    let before = before
        .strip_suffix("mut")
        .filter(|rest| rest.ends_with(|c: char| c.is_whitespace() || c == '&'))
        .unwrap_or(before)
        .trim_end();
    let unnamed = before.trim_end_matches(is_ident_char);
    let lifetime = &before[unnamed.len() ..];
    let refers = unnamed.strip_suffix('\'').unwrap_or(before).trim_end().ends_with('&');
    refers && (lifetime == "static" || !direct.ends_with('('))
}
