//! `no-bare-static-str` keeps text out of a binary, so it leaves alone a crate whose fellows run it
//! at build time only, and holds every other.

use mockspace_lint_rules::testkit::LintFixture;

mod runner;

/// A crate of the workspace, with its `manifest` after the package's name.
fn krate(name: &str, manifest: &str, source: &str) -> LintFixture {
    LintFixture::new(source)
        .with_crate_name(name, name)
        .with_doc("Cargo.toml", &format!("[package]\nname = \"{name}\"\n{manifest}"))
}

/// How many findings `arvo-build` has, taken by a crate for each of `fellows`' manifests.
fn held_beside(own: &str, fellows: &[&str]) -> usize {
    let mut crates = vec![krate("arvo-build", own, "const KEY: &str = \"k\";\n")];
    for (at, manifest) in fellows.iter().enumerate() {
        crates.push(krate(&format!("fellow-{at}"), manifest, "fn f() {}\n"));
    }
    runner::found_by("no-bare-static-str", &crates).len()
}

const BUILD: &str = "[build-dependencies]\narvo-build = \"1\"\n";
const NORMAL: &str = "[dependencies]\narvo-build = \"1\"\n";
const DEV: &str = "[dev-dependencies]\narvo-build = \"1\"\n";
const MACRO: &str = "[lib]\nproc-macro = true\n[dependencies]\narvo-build = \"1\"\n";

#[test]
fn a_crate_taken_at_build_time_only_is_left_alone() {
    assert_eq!(held_beside("", &[BUILD]), 0);
    assert_eq!(held_beside("", &[BUILD, BUILD, ""]), 0);
    assert_eq!(held_beside("", &[MACRO]), 0, "a procedural macro is run by the compiler");
    assert_eq!(held_beside("", &[BUILD, DEV]), 0, "a test is not shipped");
    let per_target = "[target.'cfg(unix)'.build-dependencies]\narvo-build = \"1\"\n";
    assert_eq!(held_beside("", &[per_target]), 0);
    let renamed = "[build-dependencies]\nscripts = { package = \"arvo-build\", version = \"1\" }\n";
    assert_eq!(held_beside("", &[renamed]), 0);
}

#[test]
fn a_crate_that_reaches_a_binary_is_held() {
    assert_eq!(held_beside("", &[]), 1, "nobody takes it, so nothing says it only builds");
    assert_eq!(held_beside("", &[""]), 1);
    assert_eq!(held_beside("", &[DEV]), 1, "a test edge says nothing of where it ships");
    assert_eq!(held_beside("", &[NORMAL]), 1);
    assert_eq!(held_beside("", &[BUILD, NORMAL]), 1, "one normal edge is enough");
    let per_target = "[build-dependencies]\narvo-build = \"1\"\n[target.'cfg(unix)'.dependencies]\narvo-build = \"1\"\n";
    assert_eq!(held_beside("", &[per_target]), 1);
    assert_eq!(held_beside("[[bin]]\nname = \"b\"\n", &[BUILD]), 1, "a binary of its own");
}

#[test]
fn a_fellow_whose_manifest_cannot_be_read_leaves_the_crate_held() {
    let crates = [
        krate("arvo-build", "", "const KEY: &str = \"k\";\n"),
        krate("fellow-0", BUILD, "fn f() {}\n"),
        LintFixture::new("fn f() {}\n").with_crate_name("unread", "unread"),
    ];
    assert_eq!(runner::found_by("no-bare-static-str", &crates).len(), 1);
}
