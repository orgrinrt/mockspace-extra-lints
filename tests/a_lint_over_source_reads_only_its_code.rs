//! A lint that looks for a name in Rust source reads the code of it: a comment and the inside of a
//! literal name nothing, wherever they stand on the line.

use std::collections::BTreeSet;

use mockspace_extra_lints::lints::no_alloc::NoAlloc;
use mockspace_extra_lints::lints::no_dyn_dispatch::NoDynDispatch;
use mockspace_extra_lints::lints::no_runtime_registration::NoRuntimeRegistration;
use mockspace_extra_lints::lints::no_runtime_spawn::NoRuntimeSpawn;
use mockspace_extra_lints::lints::no_std::NoStd;
use mockspace_extra_lints::lints::semantic_alias_nudge::SemanticAliasNudge;
use mockspace_extra_lints::lints::strategy_marker_required::StrategyMarkerRequired;
use mockspace_extra_lints::lints::trait_first_signatures::TraitFirstSignatures;
use mockspace_lint_rules::CrateLint;
use mockspace_lint_rules::testkit::LintFixture;

/// The lines `lint` reports, counted from one.
fn reported(lint: &dyn CrateLint, source: &str) -> BTreeSet<usize> {
    let fixture = LintFixture::new(source);
    lint.check(&fixture.ctx()).iter().map(|e| e.line).collect()
}

/// Each lint with a statement it refuses.
const REFUSED: &[(&dyn CrateLint, &str)] = &[
    (&NoAlloc, "let a: Vec<Width> = b;"),
    (&NoStd, "use std::fmt;"),
    (&NoDynDispatch, "let a: &dyn Held = b;"),
    (&NoRuntimeSpawn, "tokio::spawn(b);"),
    (&NoRuntimeRegistration, "inventory::submit(b);"),
];

#[test]
fn a_statement_is_reported_in_code_and_nowhere_else() {
    let mut misses = Vec::new();
    for (lint, refused) in REFUSED {
        let source = format!(
            "#![no_std]
fn f() {{ {refused} }}
fn g() {{}} // {refused}
fn h() {{ /* {refused} */ }}
/*
 {refused}
*/
fn i() {{ let _ = \"( {refused}\"; }}
fn j() {{ let _ = r#\"
{refused}
\"#; }}
fn k() {{ {refused} }} // and why
"
        );
        let got = reported(*lint, &source);
        if got != BTreeSet::from([2, 12]) {
            misses.push(format!("{}: {got:?}", lint.name()));
        }
    }
    assert!(misses.is_empty(), "expected lines 2 and 12 of each:\n{}", misses.join("\n"));
}

/// Each lint over a public signature with a parameter type it refuses.
const REFUSED_PARAMETER: &[(&dyn CrateLint, &str)] = &[
    (&TraitFirstSignatures, "Vec<Width>"),
    (&StrategyMarkerRequired, "UFixed<I, F>"),
    (&SemanticAliasNudge, "QWord"),
];

#[test]
fn a_type_named_in_a_comment_of_a_signature_is_not_in_the_signature() {
    let mut misses = Vec::new();
    for (lint, refused) in REFUSED_PARAMETER {
        let source = format!(
            "pub fn f(a: {refused}) {{}}
pub fn g(
    a: Width, // once a: {refused}
) {{}}
pub fn h(a: Width /* a: {refused} */) -> /* {refused} */ Width {{}}
pub fn i(
    a: Width, // a comment first
    b: {refused},
) {{}}
pub fn j() -> {refused} {{}}
"
        );
        let got = reported(*lint, &source);
        if got != BTreeSet::from([1, 6, 10]) {
            misses.push(format!("{}: {got:?}", lint.name()));
        }
    }
    assert!(misses.is_empty(), "expected lines 1, 6 and 10 of each:\n{}", misses.join("\n"));
}

/// Two arguments are two however rustfmt wraps them, and a type whose name ends in the fixed-point
/// one's is another type.
#[test]
fn a_strategy_is_counted_among_the_arguments_the_type_is_written_with() {
    let source = "pub fn a(x: UFixed<
    I,
    F,
>) {}
pub fn b(x: UFixed<
    I, // the integer part, and
    F, // the fraction, and
    S,
>) {}
pub fn c(x: MyUFixed<I, F>) {}
pub fn d(x: arvo::IFixed<I, F>) {}
pub fn e(x: Held<UFixed<I, { F + 1 }>>) {}
pub fn f(x: UFixed<I, Held<F, G>>) {}
pub fn g(x: UFixed<I, F, Hot>) -> IFixed<I, F, Hot> {}
";
    assert_eq!(reported(&StrategyMarkerRequired, source), BTreeSet::from([1, 11, 12, 13]));
}
