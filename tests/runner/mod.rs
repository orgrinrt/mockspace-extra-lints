//! What a lint of the pack comes to as the engine runs it, the `lint:allow` markers honoured.

use mockspace_lint_rules::testkit::{LintFixture, run};
use mockspace_lint_rules::{LintError, LintPack};

/// The findings of the pack's lint `lint` over the crates `fixtures` describe.
pub fn found_by(lint: &str, fixtures: &[LintFixture]) -> Vec<LintError> {
    let mut pack = LintPack::default();
    mockspace_extra_lints::collect(&mut pack);
    let mut found = run(fixtures, None, Some(&pack));
    found.retain(|e| e.lint_name == lint);
    found
}
