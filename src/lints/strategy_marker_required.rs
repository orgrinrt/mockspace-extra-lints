//! Lint: every public `UFixed<I, F>` / `IFixed<I, F>` numeric type
//! position must carry an explicit `S: Strategy` marker (`Hot`, `Warm`,
//! `Cold`, `Precise`, or a bound). A bare `UFixed<I32, F0>` without `S`
//! signals a sloppy signature where the caller can't choose container
//! speed.

use mockspace_lint_rules::{CrateLint, Lint, LintContext, LintError, Severity};
use tree_sitter::Node;

use crate::util::{err, for_each_fn, is_public, last_segment, txt};

pub struct StrategyMarkerRequired;

impl Lint for StrategyMarkerRequired {
    fn name(&self) -> &'static str {
        "strategy-marker-required"
    }

    fn default_severity(&self) -> Severity {
        Severity::HARD_ERROR
    }
}

impl CrateLint for StrategyMarkerRequired {
    fn check(&self, ctx: &LintContext) -> Vec<LintError> {
        if ctx.should_skip_proc_macro_source_lint() {
            return Vec::new();
        }
        let mut out = Vec::new();
        for_each_fn(ctx.tree().root_node(), |node| {
            if !is_public(node, ctx.source()) {
                return;
            }
            check_fn(node, ctx, &mut out);
        });
        out
    }
}

fn check_fn(node: Node, ctx: &LintContext, out: &mut Vec<LintError>) {
    let source = ctx.source();
    let unmarked = ["parameters", "return_type"]
        .iter()
        .filter_map(|field| node.child_by_field_name(field))
        .find_map(|part| unmarked_fixed(part, source));
    let Some(ty) = unmarked else {
        return;
    };
    let name = node
        .child_by_field_name("name")
        .map_or("<unknown>", |n| txt(n, source));
    out.push(err(
        ctx,
        node.start_position().row + 1,
        "strategy-marker-required",
        format!("`{name}` uses `{ty}<...>` without a Strategy marker; bound `S: Strategy` or name Hot, Warm, Cold or Precise"),
    ));
}

/// The first fixed-point type in `node` written with fewer than its three arguments,
/// `UFixed<I, F, S>`. The arguments are counted in the parse, so a trailing comma or a comment among
/// them is no argument.
fn unmarked_fixed(node: Node, source: &str) -> Option<&'static str> {
    if matches!(node.kind(), "generic_type" | "generic_type_with_turbofish")
        && let Some(path) = node.child_by_field_name("type")
        && let Some(arguments) = node.child_by_field_name("type_arguments")
        && let Some(ty) = ["UFixed", "IFixed"]
            .into_iter()
            .find(|ty| last_segment(path, source) == *ty)
    {
        let mut cursor = arguments.walk();
        let written = arguments
            .named_children(&mut cursor)
            .filter(|argument| !argument.is_extra())
            .count();
        if written < 3 {
            return Some(ty);
        }
    }
    let mut cursor = node.walk();
    node.named_children(&mut cursor)
        .find_map(|child| unmarked_fixed(child, source))
}
