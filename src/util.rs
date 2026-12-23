//! Shared helpers for stack lints.

use mockspace_lint_rules::{LintContext, LintError, Severity};
use tree_sitter::Node;

/// The categories the ecosystem's primitives group into. Each lint in
/// this pack declares which category (or categories) it protects via
/// the `Lint::categories` helper; the `[primitive-introductions]`
/// section in a consumer's mockspace.toml lists the categories that
/// each crate introduces. When the two intersect, the lint self-exempts
/// for that crate. The crate is the one bringing those primitives to
/// the table, so whatever it does internally to define them is
/// legitimate.
///
/// Categories (not specific arvo type names) keep the map stable as
/// the stack evolves. Adding a new arvo type (e.g. a new strategy
/// marker, a new arithmetic kind, a new opaque-bit container) just
/// means tagging its introducing crate with the right category. No
/// lint pack change, no recompile. Categories change only when a
/// genuinely new domain appears (rare; e.g. if a temporal layer ever
/// joined, a new lint would carry its own domain).
///
/// The current stable categories:
///
/// | Category      | What it covers                                              | Typical introducers |
/// |---------------|-------------------------------------------------------------|---------------------|
/// | `numeric`     | Numeric + bool wrappers (UFixed, USize, Bool, Bits, …)      | arvo, arvo-bits, arvo-hash |
/// | `fallibility` | Hot/warm/cold fallibility tier (Maybe, Outcome, Just)       | notko |
/// | `string`      | Interned / static string identity (Str)                     | hilavitkutin-str |
///
/// Future direction (task #119): auto-derive the categories a crate
/// introduces from its DESIGN.md.tmpl / source parse, eliminating the
/// manual TOML declaration entirely.
pub mod categories {
    use super::Category;
    use crate::nature::Owner;

    pub const NUMERIC: Category = Category { name: "numeric", owner: Owner::ARVO };
    pub const FALLIBILITY: Category = Category { name: "fallibility", owner: Owner::NOTKO };
    pub const STRING: Category = Category { name: "string", owner: Owner::HILAVITKUTIN_STR };
    /// Compile-time static string identity. The introducing crate
    /// (hilavitkutin-str) defines interned string handles that replace
    /// bare `const NAME: &str` / `static NAME: &str` across the stack;
    /// other crates must gate any remaining static-string literals
    /// behind `#[cfg(debug_assertions)]` so release builds drop them.
    pub const STATIC_STRING: Category = Category { name: "static-string", owner: Owner::HILAVITKUTIN_STR };
}

/// A category of primitives the stack replaces: the name a crate's
/// `[primitive-introductions]` entry lists it by, and the crate its
/// replacement lives in.
///
/// Matching the name is exact string compare against the crate's
/// list. Adding an unknown category to a crate's list has no effect;
/// no lint watches that category. Adding `"numeric"` or
/// `"fallibility"` to a crate's list is an auditable architectural
/// claim (the crate must actually define those types) rather than a
/// list of forbidden tokens to bypass. Where a bare-type lint holds a
/// crate at all is `crate::nature::is_held_to`, which reads both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Category {
    pub name: &'static str,
    pub owner: crate::nature::Owner,
}

/// The primitive names the numeric lints refuse, and the ones a const generic parameter may still
/// be typed with.
pub const BARE_PRIMITIVES: [&str; 15] = [
    "u8", "u16", "u32", "u64", "u128", "i8", "i16", "i32", "i64", "i128", "f32", "f64", "usize",
    "isize", "bool",
];

/// The first of [`BARE_PRIMITIVES`] that `code` names, if it names one.
///
/// A literal suffix is not reached: `0u32` has a digit in front of the name.
pub fn bare_primitive(code: &str) -> Option<&'static str> {
    BARE_PRIMITIVES.into_iter().find(|p| names_type(code, p))
}

/// Slice of source for a node.
pub fn txt<'a>(node: Node<'a>, src: &'a str) -> &'a str {
    &src[node.byte_range()]
}

/// The name a type path ends in: `Kept` of `held::Kept`, and of `Kept` alone.
pub fn last_segment<'a>(path: Node, src: &'a str) -> &'a str {
    let name = path.child_by_field_name("name").unwrap_or(path);
    &src[name.byte_range()]
}

/// Build a blocking error with the standard (crate, line, lint, message) shape.
pub fn err(ctx: &LintContext, line: usize, lint_name: &'static str, message: String) -> LintError {
    LintError::with_severity(
        ctx.crate_name.to_string(),
        line,
        lint_name,
        message,
        Severity::HARD_ERROR,
    )
}

/// Visit every `function_item` / `function_signature_item` in the tree and
/// call `visit` for each one.
pub fn for_each_fn<F: FnMut(Node)>(root: Node, mut visit: F) {
    walk(root, &mut visit);
}

fn walk<F: FnMut(Node)>(node: Node, visit: &mut F) {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        match child.kind() {
            "function_item" | "function_signature_item" => visit(child),
            _ => {},
        }
        if child.named_child_count() > 0 {
            walk(child, visit);
        }
    }
}

/// Visit every `struct_item` in the tree.
pub fn for_each_struct<F: FnMut(Node)>(root: Node, mut visit: F) {
    walk_kind(root, "struct_item", &mut visit);
}

/// Visit every `trait_item` in the tree.
pub fn for_each_trait<F: FnMut(Node)>(root: Node, mut visit: F) {
    walk_kind(root, "trait_item", &mut visit);
}

fn walk_kind<F: FnMut(Node)>(node: Node, kind: &str, visit: &mut F) {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == kind {
            visit(child);
        }
        if child.named_child_count() > 0 {
            walk_kind(child, kind, visit);
        }
    }
}

/// Whether a function is marked `pub` / `pub(crate)` / `pub(super)` / `pub(...)`.
pub fn is_public(node: Node, src: &str) -> bool {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == "visibility_modifier" {
            let text = txt(child, src);
            return text.starts_with("pub");
        }
    }
    false
}

/// The same as [`err`], for a lint that walks `all_sources` and therefore
/// knows which file it is reporting about.
///
/// Sets `LintError::path`, which the renderer needs to print a real location.
/// A lint that folds the path into its message instead leaves `path` empty, and
/// the rendered `{crate}:{line}` then points at nothing.
pub fn err_in_file(
    ctx: &LintContext,
    rel_path: impl AsRef<str>,
    line: usize,
    lint_name: &'static str,
    message: String,
) -> LintError {
    let mut e = err(ctx, line, lint_name, message);
    e.path = Some(rel_path.as_ref().to_string());
    e
}

/// Whether `hay` names the type `needle`, rather than merely containing its
/// letters.
///
/// A match counts only where the characters on each side cannot continue a Rust
/// identifier, and each side is gated on the needle itself: the leading
/// check applies when the needle starts with an identifier character, the
/// trailing check when it ends with one.
///
/// That gating is what makes the rule uniform. `String` gets both checks, so
/// `MyString` and `StringInterner` stop matching. `Vec<` gets a leading check
/// and no trailing one, because what follows its bracket is the generic
/// argument, so `MyVec<u8>` stops matching while `Vec<u8>` still does. Nothing
/// infers behaviour from a trailing character, so adding an entry to a
/// forbidden-type list cannot surprise whoever adds it.
pub fn names_type(hay: &str, needle: &str) -> bool {
    fn is_ident(b: u8) -> bool {
        b.is_ascii_alphanumeric() || b == b'_'
    }

    if needle.is_empty() {
        return false;
    }
    let (h, n) = (hay.as_bytes(), needle.as_bytes());
    let check_before = is_ident(n[0]);
    let check_after = is_ident(n[n.len() - 1]);

    let mut i = 0;
    while i + n.len() <= h.len() {
        if &h[i .. i + n.len()] == n {
            let before_ok = !check_before || i == 0 || !is_ident(h[i - 1]);
            let after = i + n.len();
            let after_ok = !check_after || after >= h.len() || !is_ident(h[after]);
            if before_ok && after_ok {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// What follows a reference to `str` that is not `'static`, where `code` opens with one: `&str`,
/// `&'a str`, `&mut str` and `&'a mut str` alike.
pub fn non_static_str_ref(code: &str) -> Option<&str> {
    let (lifetime, inner) = opened_reference(code)?;
    after_word(inner, "str").filter(|_| lifetime != "static")
}

/// The lifetime a reference is written with, empty where it names none, and what it refers to, where
/// `code` opens with one. A reference is written `& 'lifetime mut type`, the middle two each optional.
pub fn opened_reference(code: &str) -> Option<(&str, &str)> {
    let mut rest = code.strip_prefix('&')?.trim_start();
    let mut lifetime = "";
    if let Some(name) = rest.strip_prefix('\'') {
        let end = name.find(|c| !is_ident_char(c)).unwrap_or(name.len());
        lifetime = &name[.. end];
        rest = name[end ..].trim_start();
    }
    Some((lifetime, after_word(rest, "mut").map_or(rest, str::trim_start)))
}

/// What follows `word` where `text` opens with it as a whole identifier.
fn after_word<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    text.strip_prefix(word)
        .filter(|rest| !rest.starts_with(is_ident_char))
}

/// Whether a Rust identifier can hold the character.
pub fn is_ident_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Whether `value` matches `pattern`, a glob supporting `*` and `?`.
///
/// An empty pattern matches nothing, which is what makes "configure nothing" mean
/// "permit nothing" rather than "permit everything".
pub(crate) fn glob_matches(pattern: &str, value: &str) -> bool {
    if pattern.is_empty() {
        return false;
    }
    glob_rec(pattern.as_bytes(), value.as_bytes())
}

fn glob_rec(p: &[u8], v: &[u8]) -> bool {
    match (p.first(), v.first()) {
        (None, None) => true,
        (Some(b'*'), _) => {
            // match zero characters, or one more then retry
            glob_rec(&p[1 ..], v) || (!v.is_empty() && glob_rec(p, &v[1 ..]))
        },
        (Some(b'?'), Some(_)) => glob_rec(&p[1 ..], &v[1 ..]),
        (Some(a), Some(b)) if a.eq_ignore_ascii_case(b) => glob_rec(&p[1 ..], &v[1 ..]),
        _ => false,
    }
}
