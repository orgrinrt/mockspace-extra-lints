//! Lint: no bare `Result<T, E>` anywhere in source. Use
//! `notko::Outcome<T, E>` (cold path) or `notko::Just<T>` (hot path).
//!
//! Scans every line of code, comments and the insides of literals aside, for
//! the `Result` token as a type/path identifier. `fmt::Result`,
//! `std::fmt::Result`, `io::Result`, `std::io::Result` are recognised and
//! allowed (fixed-signature std trait-method parity).
//!
//! `#[optimize_for(...)]` rewrites `Result` to the correct fallibility
//! tier at compile time via notko-macros. Attributed items should
//! carry `lint:allow(no-bare-result)` since the textual form still
//! mentions `Result`.
//!
//! Where it applies is the crate's own nature, read by `crate::nature`, never a list.

use mockspace_lint_rules::{CrateLint, Lint, LintContext, LintError, Severity};

use crate::util::categories;

pub struct NoBareResult;

impl Lint for NoBareResult {
    /// Walks `all_sources` itself, so the dispatcher must hand it the crate
    /// once rather than once per file. Left at the default it would report
    /// every finding once per file in the crate.
    fn per_file(&self) -> bool {
        false
    }

    fn name(&self) -> &'static str {
        "no-bare-result"
    }

    fn default_severity(&self) -> Severity {
        Severity::HARD_ERROR
    }
}

impl CrateLint for NoBareResult {
    fn check(&self, ctx: &LintContext) -> Vec<LintError> {
        crate::code_lines::findings(ctx, "no-bare-result", categories::FALLIBILITY, |code| {
            contains_bare_result(code).then(|| {
                "bare `Result`; use `notko::Outcome<T, E>` (cold) or `notko::Just<T>` (hot)"
                    .to_string()
            })
        })
    }
}

fn contains_bare_result(hay: &str) -> bool {
    let bytes = hay.as_bytes();
    let needle = b"Result";
    let mut i = 0;
    while i + needle.len() <= bytes.len() {
        if &bytes[i .. i + needle.len()] == needle {
            let before_ok = i == 0 || !is_ident(bytes[i - 1]);
            let after_pos = i + needle.len();
            let after_ok = after_pos >= bytes.len() || !is_ident(bytes[after_pos]);
            if before_ok && after_ok {
                if is_path_prefixed(&bytes[.. i], &["fmt", "io"]) {
                    i += needle.len();
                    continue;
                }
                return true;
            }
        }
        i += 1;
    }
    false
}

/// True when the text immediately preceding `idx` ends in one of the
/// listed module segment prefixes followed by `::`. Used to accept
/// `fmt::Result` / `io::Result` / `std::fmt::Result` / `std::io::Result`.
fn is_path_prefixed(prefix: &[u8], mods: &[&str]) -> bool {
    let text = match core::str::from_utf8(prefix) {
        Ok(s) => s,
        Err(_) => return false,
    };
    let trimmed = text.trim_end();
    for m in mods {
        let pat = format!("{m}::");
        if trimmed.ends_with(&pat) {
            return true;
        }
    }
    false
}

fn is_ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}
