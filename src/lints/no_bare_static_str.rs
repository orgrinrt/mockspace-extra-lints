//! Lint: no bare `const` / `static` `&str` outside `#[cfg(debug_assertions)]` gates.
//!
//! The `str` is found wherever the type holds it, so a table of strings, a
//! tuple with one in it and a `str` behind a generic are reported like a lone
//! `&str`. A `fn` type or a trait object holds no text of its own, whatever it
//! is called with.
//!
//! Static / const `&str` literals occupy space in the release binary and
//! leak identity-bearing strings into runtime contexts where the arvo /
//! hilavitkutin stack does not want them. The rule:
//!
//! - Pre-`hilavitkutin-str` crates (arvo, notko, mockspace-*) must gate
//!   every `const NAME: &str` / `static NAME: &str` behind a
//!   `#[cfg(debug_assertions)]` attribute (directly on the item or on an
//!   enclosing item / module / file). Debug-only diagnostics and Debug
//!   impl bodies live there; release builds drop them.
//! - Post-`hilavitkutin-str` crates (hilavitkutin engine + consumers,
//!   vehje) use `hilavitkutin_str::Str` interning via `str_const!()` at
//!   the call site instead of a bare literal.
//!
//! `hilavitkutin-str` itself introduces the `static-string` category
//! and is exempt from the lint; it is the source-of-truth for
//! compile-time string handles.
//!
//! Implementation: tree-sitter walk of `const_item` and `static_item`
//! nodes. For each whose type holds a `str`, the item and
//! every enclosing scope is scanned for a `#[cfg(debug_assertions)]`
//! attribute (accepting `cfg(any(debug_assertions, ...))` and
//! `cfg(all(debug_assertions, ...))` variants). Fires when no gate is
//! present.
//!
//! Escape hatch: inline `// lint:allow(no-bare-static-str) reason: ...;
//! tracked: #N`: only when a foreign contract or macro-expansion path
//! genuinely requires a bare literal at runtime.
//!
//! Where it applies is the crate's own nature, read by `crate::nature`, never a list: every crate
//! of the stack, since the gate needs no other crate. Whether the crate reaches `hilavitkutin-str`
//! decides only whether the finding offers `Str`. A crate the workspace runs only at build time, from
//! a `build.rs` or as part of a procedural macro, puts no text into a binary and is left alone.

use mockspace_lint_rules::{CrateLint, Lint, LintContext, LintError, Severity};
use tree_sitter::Node;

use crate::util::{categories, err_in_file, last_segment, txt};

pub struct NoBareStaticStr;

impl Lint for NoBareStaticStr {
    /// Walks `all_sources` itself, so the dispatcher must hand it the crate
    /// once rather than once per file. Left at the default it would report
    /// every finding once per file in the crate.
    fn per_file(&self) -> bool {
        false
    }

    fn name(&self) -> &'static str {
        "no-bare-static-str"
    }

    fn default_severity(&self) -> Severity {
        Severity::HARD_ERROR
    }
}

impl CrateLint for NoBareStaticStr {
    fn check(&self, ctx: &LintContext) -> Vec<LintError> {
        // Only a crate built on the stack's vocabulary can be held to it.
        if !crate::nature::is_of_the_stack(ctx) {
            return Vec::new();
        }
        if ctx.should_skip_proc_macro_source_lint() {
            return Vec::new();
        }
        // hilavitkutin-str introduces this category; it is the interning
        // home and its own internals are the legitimate site for static
        // string tables.
        if ctx.introduces(categories::STATIC_STRING.name) {
            return Vec::new();
        }
        // The ban keeps text out of a binary, and nothing of this crate reaches one.
        if crate::nature::runs_only_at_build(ctx) {
            return Vec::new();
        }
        // The gate is the fix everywhere; `Str` is one only where the
        // crate can name it.
        let fix = if crate::nature::reaches_the_owner(ctx, categories::STATIC_STRING.owner) {
            "use `hilavitkutin_str::Str::const!()`, or gate it behind `#[cfg(debug_assertions)]`"
        } else {
            "gate it behind `#[cfg(debug_assertions)]`"
        };

        let mut out = Vec::new();

        if ctx.all_sources().is_empty() {
            scan_source(ctx, "src/lib.rs", ctx.source(), fix, &mut out);
            return out;
        }

        for file in ctx.all_sources() {
            let rel_path = file.rel_path.display().to_string();
            walk(file.tree().root_node(), file.text, &rel_path, fix, &mut out, ctx);
        }

        out
    }
}

fn scan_source(ctx: &LintContext, rel_path: &str, source: &str, fix: &str, out: &mut Vec<LintError>) {
    let tree = ctx.view().parse(source);
    walk(tree.root_node(), source, rel_path, fix, out, ctx);
}

fn walk(node: Node, source: &str, rel_path: &str, fix: &str, out: &mut Vec<LintError>, ctx: &LintContext) {
    match node.kind() {
        "const_item" | "static_item" => {
            if let Some(ty) = node.child_by_field_name("type")
                && holds_str(ty, source) {
                    // Check if this item or any enclosing scope has a
                    // `cfg(debug_assertions)` gate.
                    if !is_debug_gated(node, source) {
                        let line = node.start_position().row + 1;
                        let name = node
                            .child_by_field_name("name")
                            .map(|n| txt(n, source).to_string())
                            .unwrap_or_else(|| "<anon>".to_string());
                        let keyword =
                            if node.kind() == "const_item" { "const" } else { "static" };
                        out.push(err_in_file(
                            ctx,
                            rel_path,
                            line,
                            "no-bare-static-str",
                            format!("bare `str` in `{keyword} {name}`; {fix}"),
                        ));
                    }
                }
        },
        _ => {},
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        walk(child, source, rel_path, fix, out, ctx);
    }
}

/// Whether a value of the type `ty` keeps text: the type names `str` in it, through any reference,
/// array, slice, tuple or generic argument.
///
/// Some places name a type the value does not keep: what a `fn` type or a trait object is called
/// with, what a `PhantomData` stands for, the self type of a qualified path such as
/// `<str as Trait>::Out`, the expression that sizes an array and the block of a braced const argument.
fn holds_str(ty: Node, source: &str) -> bool {
    match ty.kind() {
        "function_type" | "dynamic_type" | "abstract_type" | "bracketed_type" | "block" => false,
        "primitive_type" | "type_identifier" => txt(ty, source) == "str",
        "array_type" => ty
            .child_by_field_name("element")
            .is_some_and(|element| holds_str(element, source)),
        "generic_type"
            if ty
                .child_by_field_name("type")
                .is_some_and(|name| last_segment(name, source) == "PhantomData") =>
        {
            false
        },
        _ => {
            let mut cursor = ty.walk();
            ty.named_children(&mut cursor)
                .any(|child| holds_str(child, source))
        },
    }
}

/// Whether `node` or any ancestor carries a `cfg(debug_assertions)`
/// attribute (direct or inside `any` / `all`).
fn is_debug_gated(node: Node, source: &str) -> bool {
    // Check the item itself first.
    if item_has_debug_gate(node, source) {
        return true;
    }
    // Walk ancestors; any item-like ancestor with the gate covers this item.
    let mut current = node.parent();
    while let Some(n) = current {
        if item_has_debug_gate(n, source) {
            return true;
        }
        current = n.parent();
    }
    false
}

/// Whether the given node has an `attribute_item` child (or precedes one
/// via sibling relation at module scope) naming `cfg(debug_assertions)`.
fn item_has_debug_gate(node: Node, source: &str) -> bool {
    // Inner attributes (source_file / mod_item use `#![cfg(...)]`).
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if (child.kind() == "attribute_item" || child.kind() == "inner_attribute_item")
            && attribute_is_debug_gate(child, source)
        {
            return true;
        }
    }
    // Outer attributes are siblings preceding the item in the parent's
    // child list. Scan preceding siblings.
    if let Some(parent) = node.parent() {
        let mut cursor = parent.walk();
        let mut prev: Option<Node> = None;
        for sibling in parent.children(&mut cursor) {
            if sibling.id() == node.id() {
                // Walk back over contiguous attribute_item siblings.
                let mut p = prev;
                while let Some(s) = p {
                    if s.kind() != "attribute_item" {
                        break;
                    }
                    if attribute_is_debug_gate(s, source) {
                        return true;
                    }
                    // Climb to the previous sibling by walking children again.
                    let mut c2 = parent.walk();
                    let mut found_before: Option<Node> = None;
                    for s2 in parent.children(&mut c2) {
                        if s2.id() == s.id() {
                            break;
                        }
                        found_before = Some(s2);
                    }
                    p = found_before;
                }
                break;
            }
            prev = Some(sibling);
        }
    }
    false
}

/// Whether the attribute's body references `debug_assertions` in a cfg
/// position (`cfg(debug_assertions)` / `cfg(any(debug_assertions, ...))` /
/// `cfg(all(debug_assertions, ...))` / `cfg(not(not(debug_assertions)))`).
fn attribute_is_debug_gate(attr: Node, source: &str) -> bool {
    let text = txt(attr, source);
    if !text.contains("cfg") {
        return false;
    }
    if !text.contains("debug_assertions") {
        return false;
    }
    // Reject `#[cfg(not(debug_assertions))]`: opposite meaning.
    if text.contains("not(debug_assertions)") {
        return false;
    }
    true
}
