//! Every bare-type lint reads every shape a type can take in a signature.
//!
//! A shape is a template. `{B}` stands for the form the lint refuses and `{C}`
//! for the form beside it that it must leave alone, so the lines a lint reports
//! are exactly the lines the template writes `{B}` on. One table is crossed with
//! every lint that scans source, so a shape added here is asked of all of them.

use std::collections::BTreeSet;

use mockspace_extra_lints::lints::arvo_types_only::ArvoTypesOnly;
use mockspace_extra_lints::lints::no_bare_numeric::NoBareNumeric;
use mockspace_extra_lints::lints::no_bare_option::NoBareOption;
use mockspace_extra_lints::lints::no_bare_result::NoBareResult;
use mockspace_extra_lints::lints::no_bare_static_str::NoBareStaticStr;
use mockspace_extra_lints::lints::no_bare_string::NoBareString;
use mockspace_extra_lints::lints::no_public_raw_field::NoPublicRawField;
use mockspace_extra_lints::lints::no_vec_in_trait_sig::NoVecInTraitSig;
use mockspace_lint_rules::CrateLint;
use mockspace_lint_rules::testkit::LintFixture;

mod runner;

/// A crate every one of these lints holds: of arvo's family, reaching notko and the string crate.
const HELD: &str = "[package]\nname = \"arvo-fixture\"\n\n[dependencies]\nnotko = \"0.1\"\nhilavitkutin-str = \"0.1\"\n";

/// Shapes of a signature, and of what surrounds one, for a lint that reads source anywhere.
const SHAPES: &[(&str, &str)] = &[
    ("parameters on one line", "fn f(a: {B}) {}\nfn g(a: {C}) {}\n"),
    (
        "parameters on lines of their own",
        "fn f(\n    a: {B},\n    b: {C},\n) -> {C} {\n}\n",
    ),
    ("a return on a line of its own", "fn f(\n    a: {C},\n) -> {B}\n{\n}\n"),
    ("a reference", "fn f(a: &{B}) -> &{B} {}\nfn g(a: &{C}) {}\n"),
    ("a slice", "fn f(a: &[{B}]) {}\nfn g(a: &[{C}]) {}\n"),
    ("a tuple in a parameter", "fn f(a: ({C}, {B})) {}\nfn g(a: ({C}, {C})) {}\n"),
    ("a tuple in the return", "fn f() -> ({B}, {C}) {}\nfn g() -> ({C}, {C}) {}\n"),
    (
        "a nested generic in a parameter",
        "fn f(a: Held<Kept<{B}>>) {}\nfn g(a: Held<Kept<{C}>>) {}\n",
    ),
    (
        "a nested generic in the return",
        "fn f() -> Held<Kept<{B}>> {}\nfn g() -> Held<Kept<{C}>> {}\n",
    ),
    ("a method", "impl S {\n    fn f(&self, a: {B}) {}\n    fn g(&self, a: {C}) {}\n}\n"),
    ("a trait method", "trait T {\n    fn f(&self, a: {B});\n    fn g(&self) -> {C};\n}\n"),
    ("a closure parameter", "fn f() {\n    let _ = |a: {B}| a;\n    let _ = |a: {C}| a;\n}\n"),
    ("a bound in a where clause", "fn f<T>(a: T)\nwhere\n    T: Into<{B}>,\n    T: Into<{C}>,\n{\n}\n"),
    ("a lifetime declared before the type", "fn f<'a>(a: {B}) {}\nfn g<'a>(a: {C}) {}\n"),
    ("a lifetime of two letters", "fn f<'de>(a: {B}) {}\nfn g<'de>(a: {C}) {}\n"),
    (
        "a lifetime in the parameter before",
        "fn f(a: Seen<'de>, b: {B}) {}\nfn g(a: Seen<'de>, b: {C}) {}\n",
    ),
    (
        "a lifetime in a bound before the return",
        "fn f<V: Visit<'de>>(v: V) -> {B} {}\nfn g<V: Visit<'de>>(v: V) -> {C} {}\n",
    ),
    ("an anonymous lifetime", "fn f(a: Seen<'_>) -> {B} {}\nfn g(a: Seen<'_>) -> {C} {}\n"),
    ("a struct with a lifetime", "struct S<'a> { a: &'a (), b: {B} }\n"),
    ("a char literal before the type", "fn f() { let q = '\"'; let a: {B}; }\n"),
    (
        "code after a string that ran over lines",
        "fn f() {\n    let _ = \"one\n    two\"; let a: {B};\n}\n",
    ),
    (
        "code after a block comment on its line",
        "fn f(/* a \" quote */ a: {B}) {}\n",
    ),
];

/// Text that only looks like code, which no lint may report.
const NOT_CODE: &[(&str, &str)] = &[
    ("a line comment", "// {B}\nfn f() {}\n"),
    ("a trailing comment", "fn f() {} // {B}\n"),
    ("a doc comment", "/// Takes a {B}.\nfn f() {}\n"),
    ("a block comment", "/*\n {B}\n*/\nfn f() {}\n"),
    ("a comment among parameters", "fn f(\n    a: {C}, /* {B} */\n) {}\n"),
    ("a string", "fn f() { let _ = \"{B}\"; }\n"),
    ("a string over lines", "fn f() {\n    let _ = \"one\n    {B}\n    two\";\n}\n"),
    ("a raw string", "fn f() { let _ = r#\"a \" {B}\"#; }\n"),
];

type Run = fn(&LintFixture) -> Vec<mockspace_lint_rules::LintError>;

/// Each lint with the forms it refuses and a form it leaves alone.
const LINTS: &[(&str, Run, &[&str], &str)] = &[
    ("arvo-types-only", |f| ArvoTypesOnly.check(&f.ctx()), &["u32", "bool"], "Width"),
    ("no-bare-numeric", |f| NoBareNumeric.check(&f.ctx()), &["u32", "bool"], "Width"),
    (
        "no-bare-option",
        |f| NoBareOption.check(&f.ctx()),
        &["Option<Width>"],
        "Maybe<Width>",
    ),
    (
        "no-bare-result",
        |f| NoBareResult.check(&f.ctx()),
        &["Result<Width, Gap>"],
        "fmt::Result",
    ),
    (
        "no-bare-string",
        |f| NoBareString.check(&f.ctx()),
        &["&str", "String", "&'b str", "&mut str", "&'b mut str"],
        "&'static str",
    ),
    (
        "no-bare-string",
        |f| NoBareString.check(&f.ctx()),
        &["& 'b mut str"],
        "&'static mut str",
    ),
];

fn fixture(source: &str, manifest: &str) -> LintFixture {
    LintFixture::new(source)
        .with_doc("Cargo.toml", manifest)
        .with_workspace_root(std::path::Path::new("/tmp"))
}

/// The lines `run` reports on `source`, counted from one.
fn reported(run: Run, source: &str) -> BTreeSet<usize> {
    run(&fixture(source, HELD)).iter().map(|e| e.line).collect()
}

/// The lines of `template` that write the refused form.
fn refused_lines(template: &str) -> BTreeSet<usize> {
    template
        .lines()
        .enumerate()
        .filter(|(_, line)| line.contains("{B}"))
        .map(|(at, _)| at + 1)
        .collect()
}

/// Every lint over every row, gathering the misses so that one run names them all.
fn misreadings(rows: &[(&str, &str)], expected: impl Fn(&str) -> BTreeSet<usize>) -> Vec<String> {
    let mut misses = Vec::new();
    for (shape, template) in rows {
        for (lint, run, refused, good) in LINTS {
            for bad in *refused {
                let source = template.replace("{B}", bad).replace("{C}", good);
                let (want, got) = (expected(template), reported(*run, &source));
                if want != got {
                    misses.push(format!(
                        "{lint}, {shape}, `{bad}`: expected lines {want:?}, reported {got:?}"
                    ));
                }
            }
        }
    }
    misses
}

#[test]
fn every_shape_is_reported_on_the_lines_that_write_the_refused_form() {
    let misses = misreadings(SHAPES, refused_lines);
    assert!(misses.is_empty(), "{} misread:\n{}", misses.len(), misses.join("\n"));
}

#[test]
fn what_only_looks_like_code_is_left_alone() {
    let misses = misreadings(NOT_CODE, |_| BTreeSet::new());
    assert!(misses.is_empty(), "{} misread:\n{}", misses.len(), misses.join("\n"));
}

#[test]
fn a_marker_on_the_reported_line_still_silences_it() {
    for (lint, _, refused, _) in LINTS {
        let bad = refused[0];
        let lines = |marker: &str| -> Vec<usize> {
            let source = format!("fn f<'a>(\n    a: {bad}, {marker}\n) {{}}\n");
            let found = runner::found_by(lint, &[fixture(&source, HELD)]);
            found.iter().map(|e| e.line).collect()
        };
        assert_eq!(lines(&format!("// lint:allow({lint}) reason: a boundary")), [0usize; 0], "{lint}");
        assert_eq!(lines("// lint:allow(another) reason: a boundary"), [2], "the control: {lint}");
    }
}

/// A `const` or `static` whose type holds a `str` reference anywhere keeps that text in the binary.
#[test]
fn a_static_string_is_reported_wherever_it_sits_in_the_type() {
    let source = "const A: &str = \"a\";
const B: &[&str] = &[\"a\"];
static C: [&str; 1] = [\"a\"];
const D: (&str, Width) = (\"a\", ONE);
const E: Held<Kept<&'static str>> = Held::EMPTY;
const F: &'static [(&'static str, Width)] = &[];
const G: &[Width] = &[];
const H: fn(&str) -> Width = len;
const I: Held<fn(&str)> = Held::EMPTY;
const J: Width = ONE;
const K: PhantomData<str> = PhantomData;
const L: <str as Named>::Out = ONE;
const M: [Width; { let a: &str = \"a\"; 1 }] = [ONE];
const N: Held<{ let a: &str = \"a\"; 1 }> = Held::EMPTY;
const O: core::marker::PhantomData<str> = PhantomData;
const P: MyPhantomData<str> = MyPhantomData::NEW;
const Q: held::NotPhantomData<&str> = held::NotPhantomData::NEW;
";
    let run: Run = |f| NoBareStaticStr.check(&f.ctx());
    assert_eq!(reported(run, source), BTreeSet::from([1, 2, 3, 4, 5, 6, 16, 17]));
}

/// A reference broken between its parts is read whole and reported where its `&` stands.
#[test]
fn a_reference_broken_over_lines_is_reported_where_it_opens() {
    let source = "fn f<'a>(
    a: &'a
        str,
    b: &
        mut str,
    c: &'static
        str,
    d: & // a comment between
        'a mut
        str,
    e: &'a
        strand,
) {
}
";
    let run: Run = |f| NoBareString.check(&f.ctx());
    assert_eq!(reported(run, source), BTreeSet::from([2, 4, 8]));
}

/// A field that is a reference to a `str` is the same raw string in each way it is written, and
/// `&'static str` is the one that is not.
#[test]
fn a_string_reference_is_a_raw_field_however_it_is_written() {
    let source = "struct S<'a> {
    a: &'a str,
    b: &mut str,
    c: &'a mut str,
    d: &&str,
    e: &'a &str,
    f: &'static str,
    g: &'a Str,
    h: &'a strand,
    i: &'a *const &str,
}
struct T<'a>(&'a str, Width);
";
    let run: Run = |f| NoPublicRawField.check(&f.ctx());
    assert_eq!(reported(run, source), BTreeSet::from([2, 3, 4, 5, 6, 10, 12]));
}

/// The trait lint reads the whole head of a method, and only the code in it.
#[test]
fn a_heap_container_is_reported_anywhere_in_a_trait_methods_head() {
    let source = "trait T {
    fn a(&self, x: Vec<Width>);
    fn b(
        &self,
        x: Vec<Width>,
    );
    fn c(&self) -> (Width, Vec<Width>);
    fn d(&self, x: Held<Kept<Vec<Width>>>);
    fn e<I: Into<Vec<Width>>>(&self, x: I);
    fn f<I>(&self, x: I)
    where
        I: Into<Vec<Width>>;
    fn g(
        &self,
        x: &[Width], // not a Vec<Width> or a String
    );
    fn h(&self, x: &[Width]) {
        let _: Vec<Width>;
    }
}
";
    let run: Run = |f| NoVecInTraitSig.check(&f.ctx());
    // the finding stands on the line the method opens on
    assert_eq!(reported(run, source), BTreeSet::from([2, 3, 7, 8, 9, 10]));
}

/// Where a crate reaches no crate that owns the replacement, the lint holds nothing of it, however
/// its signatures are laid out. A marker in such a crate silences nothing.
#[test]
fn a_crate_that_cannot_name_the_replacement_is_not_held_whatever_the_shape() {
    let source = "#![no_std]
pub const fn name<'s, 'b>(
    segment: &'s str,
    spelling: &'b mut [u8],
) -> Held<'s> {
}
pub const fn split(key: &str) -> (&str, &str) {}
";
    let notko_only = "[package]\nname = \"held\"\n\n[dependencies]\nnotko = \"0.1\"\n";
    let with_str = "[package]\nname = \"held\"\n\n[dependencies]\nnotko = \"0.1\"\nhilavitkutin-str = \"0.1\"\n";
    let lines = |manifest| -> BTreeSet<usize> {
        NoBareString
            .check(&fixture(source, manifest).ctx())
            .iter()
            .map(|e| e.line)
            .collect()
    };
    assert_eq!(lines(notko_only), BTreeSet::new());
    assert_eq!(lines(with_str), BTreeSet::from([3, 7]));
}

/// A `str` behind no `&'static` is the banned string in every position, one that only names it as a
/// bound's argument among them, and a variable or the module of that name is neither.
#[test]
fn a_str_with_no_reference_before_it_is_reported_in_every_position() {
    let source = "fn a(x: Cow<'a, str>) {}
fn b(x: Box<str>) -> Rc<str> {}
fn c(x: *const str, y: *mut str) {}
fn d(x: impl AsRef<str>) {}
fn e<T>(x: T) where T: Borrow<str> {}
type F = str;
impl Named for str {}
fn g() { let y = held!(Box<str>); }
fn h(x: &'static str, y: &'static mut str) {}
fn i(x: Cow<'static, &'static str>) {}
fn j(str: Width) -> Width { str }
use core::str;
fn k() { let y = str::from_utf8(x); let z = core::str::len; }
fn l(x: strand, y: my_str) {} // a Box<str>
fn m(x: &'static
    str) {}
fn n(x: &'a
    mut str) {}
";
    let run: Run = |f| NoBareString.check(&f.ctx());
    assert_eq!(reported(run, source), BTreeSet::from([1, 2, 3, 4, 5, 6, 7, 8, 17]));
}

/// Among the tokens of a macro the word is a type only where one is written: a variable is compared with spaces.
#[test]
fn a_str_among_a_macros_tokens_is_reported_only_where_it_is_written_as_a_type() {
    let source = "fn a() { held!(Cow<'a, str>); }
fn b() { held!(x as *const str); }
macro_rules! c { () => { fn d() -> Box<str> {} } }
fn e() { assert!(str::from_utf8(x).is_ok() && core::str::from_utf8(x).is_ok()); }
fn f() { println!(\"{}\", str); assert_eq!(str.len(), 3); dbg!(self.str); }
fn g() { vec![S { str: x }]; }
#[case(str)]
fn h(x: &'static (str), y: &'static mut (str)) {}
fn i(x: &'a (str)) {}
fn j(x: &'static fn(str)) {}
fn k() { assert!(n < str); assert!(str > n); assert!(str >= n); assert!(1 << str == 4); }
";
    let run: Run = |f| NoBareString.check(&f.ctx());
    assert_eq!(reported(run, source), BTreeSet::from([1, 2, 3, 9, 10]));
}
