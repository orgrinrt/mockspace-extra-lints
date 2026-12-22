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

fn contains_non_static_str_ref(hay: &str) -> bool {
    let bytes = hay.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'&' {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            // Optionally `mut`.
            if j + 3 <= bytes.len() && &bytes[j .. j + 3] == b"mut" {
                let k = j + 3;
                if k < bytes.len() && !is_ident(bytes[k]) {
                    j = k;
                    while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                        j += 1;
                    }
                }
            }
            let lifetime_start = j;
            if j < bytes.len() && bytes[j] == b'\'' {
                j += 1;
                while j < bytes.len() && is_ident(bytes[j]) {
                    j += 1;
                }
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
            }
            if j + 3 <= bytes.len() && &bytes[j .. j + 3] == b"str" {
                let after = j + 3;
                let after_ok = after >= bytes.len() || !is_ident(bytes[after]);
                if after_ok {
                    let lifetime = core::str::from_utf8(&bytes[lifetime_start .. j])
                        .unwrap_or("")
                        .trim();
                    if lifetime != "'static" {
                        return true;
                    }
                }
            }
        }
        i += 1;
    }
    false
}

fn is_ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}
