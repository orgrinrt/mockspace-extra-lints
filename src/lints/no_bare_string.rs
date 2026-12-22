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

use crate::util::{categories, names_type};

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
        crate::code_lines::findings(ctx, "no-bare-string", categories::STRING, |code| {
            if names_type(code, "String") {
                Some("bare `String`; use `hilavitkutin_str::Str`".to_string())
            } else {
                contains_non_static_str_ref(code).then(|| {
                    "non-static `&str`; use `&'static str` or `hilavitkutin_str::Str`".to_string()
                })
            }
        })
    }
}

/// Whether `code` writes a reference to `str` that is not `'static`: `&str`, `&'a str`, `&mut str`
/// and `&'a mut str` alike.
fn contains_non_static_str_ref(code: &str) -> bool {
    code.split('&').skip(1).any(|rest| {
        // a reference is written `& 'lifetime mut type`, the middle two each optional
        let mut rest = rest.trim_start();
        let mut lifetime = "";
        if let Some(name) = rest.strip_prefix('\'') {
            let end = name.find(|c| !is_ident(c)).unwrap_or(name.len());
            lifetime = &name[.. end];
            rest = name[end ..].trim_start();
        }
        rest = after_word(rest, "mut").map_or(rest, str::trim_start);
        lifetime != "static" && after_word(rest, "str").is_some()
    })
}

/// What follows `word` where `text` opens with it as a whole identifier.
fn after_word<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    text.strip_prefix(word)
        .filter(|rest| !rest.starts_with(is_ident))
}

fn is_ident(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}
