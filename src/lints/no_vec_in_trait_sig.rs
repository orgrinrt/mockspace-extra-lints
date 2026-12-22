//! Lint: no `Vec<T>` (or equivalent heap container) in trait method
//! signatures. Traits are contracts; callers provide a sink/iterator,
//! implementers don't return an owned heap container.
//!
//! The signature is the whole head of the method after its name, generic
//! bounds and `where` clause among it, comments and the insides of literals
//! aside.

use mockspace_lint_rules::{CrateLint, Lint, LintContext, LintError, Severity};
use tree_sitter::Node;

use crate::util::{err, for_each_trait, line_lint_allowed, names_type, txt};

const FORBIDDEN_IN_TRAIT: &[&str] =
    &["Vec<", "HashMap<", "BTreeMap<", "HashSet<", "BTreeSet<", "VecDeque<", "String"];

pub struct NoVecInTraitSig;

impl Lint for NoVecInTraitSig {
    fn name(&self) -> &'static str {
        "no-vec-in-trait-sig"
    }

    fn default_severity(&self) -> Severity {
        Severity::HARD_ERROR
    }
}

impl CrateLint for NoVecInTraitSig {
    fn check(&self, ctx: &LintContext) -> Vec<LintError> {
        if ctx.should_skip_proc_macro_source_lint() {
            return Vec::new();
        }
        let mut out = Vec::new();
        // the mask keeps every offset, so a node's range reads the same code in it
        let code = mockspace_extra_mask::masked(ctx.source());
        for_each_trait(ctx.tree().root_node(), |node| {
            check_trait(node, ctx, &code, &mut out);
        });
        out
    }
}

fn check_trait(node: Node, ctx: &LintContext, code: &str, out: &mut Vec<LintError>) {
    let body = match node.child_by_field_name("body") {
        Some(b) => b,
        None => return,
    };

    let mut cursor = body.walk();
    for item in body.children(&mut cursor) {
        if item.kind() != "function_item" && item.kind() != "function_signature_item" {
            continue;
        }
        let line = item.start_position().row + 1;
        let src_line = ctx
            .source()
            .lines()
            .nth(item.start_position().row)
            .unwrap_or("");
        if line_lint_allowed(src_line, "no-vec-in-trait-sig") {
            continue;
        }

        let Some(name_node) = item.child_by_field_name("name") else {
            continue;
        };
        let name = txt(name_node, ctx.source());

        // everything between the name and the body: generics, parameters, return and bounds
        let end = item
            .child_by_field_name("body")
            .map_or(item.end_byte(), |body| body.start_byte());
        let sig = &code[name_node.end_byte() .. end];

        for forbidden in FORBIDDEN_IN_TRAIT {
            if names_type(sig, forbidden) {
                out.push(err(
                    ctx,
                    line,
                    "no-vec-in-trait-sig",
                    format!("trait method `{name}` signature contains `{forbidden}`; use `&[T]`, `impl Iterator`, `&mut impl Collector<T>` or `&mut impl Sink`"),
                ));
                break;
            }
        }
    }
}
