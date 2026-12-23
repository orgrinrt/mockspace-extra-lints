//! `no-bare-static-str` keeps text out of a binary, so it leaves alone a crate whose workspace runs
//! it at build time only, and holds every other.
//!
//! Each workspace is written to disk and read as the engine reads one, which hands the lint the
//! crates with a `src/lib.rs` and no others.

use std::collections::BTreeSet;
use std::path::Path;

use mockspace_lint_rules::{CrateInput, LintPack, Reading, RunInput, WorkspaceInput, run};

/// How many findings `arvo-build` has in a workspace of `files`, its own manifest being the package's
/// name and `own` after it.
fn held(own: &str, files: &[(&str, &str)]) -> usize {
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path().canonicalize().unwrap();
    let write = |rel: &str, text: &str| {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write("crates/arvo-build/Cargo.toml", &format!("[package]\nname = \"arvo-build\"\n{own}"));
    write("crates/arvo-build/src/lib.rs", "const KEY: &str = \"k\";\n");
    for (rel, text) in files {
        write(rel, text);
    }
    let crates = discovered(&root.join("crates"));
    let workspace = WorkspaceInput {
        all_crates: crates.iter().map(|c| c.name.clone()).collect::<BTreeSet<_>>(),
        workspace_root: root.clone(),
        ..WorkspaceInput::default()
    };
    let mut pack = LintPack::default();
    mockspace_extra_lints::collect(&mut pack);
    let reading = Reading::new(&root);
    let input = RunInput {
        reading: &reading,
        cache: None,
        overrides: None,
        doc_only: false,
        workspace: &workspace,
        crates: &crates,
        scope: None,
        repo: None,
        only: Some("no-bare-static-str"),
    };
    let found = run(&input, Some(&pack));
    assert!(found.iter().all(|e| e.crate_name == "arvo-build"), "{found:?}");
    found.len()
}

/// The crates the engine finds in a source directory: those with a `src/lib.rs`.
fn discovered(dir: &Path) -> Vec<CrateInput> {
    let mut dirs: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.join("src/lib.rs").is_file())
        .collect();
    dirs.sort();
    dirs.into_iter()
        .map(|dir| {
            let name = dir.file_name().unwrap().to_str().unwrap().to_string();
            CrateInput { short_name: name.clone(), name, deps: Vec::new(), dir }
        })
        .collect()
}

const ROOT: (&str, &str) = ("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n");
const BUILD: &str = "[build-dependencies]\narvo-build = \"1\"\n";
const NORMAL: &str = "[dependencies]\narvo-build = \"1\"\n";
const DEV: &str = "[dev-dependencies]\narvo-build = \"1\"\n";
const MACRO: &str = "[lib]\nproc-macro = true\n[dependencies]\narvo-build = \"1\"\n";

/// The findings where `crates/a` and `crates/b` are the other two crates, neither with a library.
fn held_beside(a: &str, b: &str) -> usize {
    held("", &[ROOT, ("crates/a/Cargo.toml", a), ("crates/b/Cargo.toml", b)])
}

#[test]
fn a_crate_taken_at_build_time_only_is_left_alone() {
    assert_eq!(held_beside(BUILD, ""), 0);
    assert_eq!(held_beside(BUILD, BUILD), 0);
    assert_eq!(held_beside(MACRO, ""), 0, "a procedural macro is run by the compiler");
    assert_eq!(held_beside(BUILD, DEV), 0, "a test is not shipped");
    let per_target = "[target.'cfg(unix)'.build-dependencies]\narvo-build = \"1\"\n";
    assert_eq!(held_beside(per_target, ""), 0);
    let renamed = "[build-dependencies]\nscripts = { package = \"arvo-build\", version = \"1\" }\n";
    assert_eq!(held_beside(renamed, ""), 0);
}

#[test]
fn a_crate_something_shipped_is_built_from_is_held() {
    assert_eq!(held_beside("", ""), 1, "nobody takes it, so nothing says it only builds");
    assert_eq!(held_beside(DEV, ""), 1, "a test edge says nothing of where it ships");
    assert_eq!(held_beside(NORMAL, ""), 1);
    assert_eq!(held_beside(BUILD, NORMAL), 1, "one normal edge is enough");
    let per_target = "[target.'cfg(unix)'.dependencies]\narvo-build = \"1\"\n";
    assert_eq!(held_beside(BUILD, per_target), 1);
}

#[test]
fn a_crate_linked_into_something_of_its_own_is_held() {
    let fellow = ("crates/a/Cargo.toml", BUILD);
    assert_eq!(held("", &[ROOT, fellow]), 0, "the control");
    assert_eq!(held("[[bin]]\nname = \"b\"\npath = \"b.rs\"\n", &[ROOT, fellow]), 1);
    assert_eq!(held("", &[ROOT, fellow, ("crates/arvo-build/src/main.rs", "fn main() {}\n")]), 1);
    assert_eq!(held("[lib]\ncrate-type = [\"cdylib\"]\n", &[ROOT, fellow]), 1);
    assert_eq!(held("[lib]\ncrate-type = [\"rlib\"]\n", &[ROOT, fellow]), 0);
}

#[test]
fn a_member_away_from_the_crates_is_asked_too() {
    let fellow = ("crates/a/Cargo.toml", BUILD);
    let app = ("apps/app/Cargo.toml", NORMAL);
    let listed = ("Cargo.toml", "[workspace]\nmembers = [\"crates/*\", \"apps/app\"]\n");
    assert_eq!(held("", &[listed, fellow, app]), 1);
    assert_eq!(held("", &[("Cargo.toml", "[workspace]\nmembers = [\"*/*\"]\n"), fellow, app]), 1);
    assert_eq!(held("", &[listed, fellow]), 1, "a listed member that cannot be read");
    let classed = ("Cargo.toml", "[workspace]\nmembers = [\"crates/*\", \"app[s]/*\"]\n");
    assert_eq!(held("", &[classed, fellow, app]), 1, "a pattern that is not matched");
    let root_package = ("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n[dependencies]\narvo-build = \"1\"\n");
    assert_eq!(held("", &[root_package, fellow]), 1, "the package at the root");
    assert_eq!(held("", &[fellow]), 1, "no workspace says who the members are");
}

#[test]
fn a_crate_a_path_leads_to_is_asked_wherever_it_is() {
    let a = "[dependencies]\nfoo = { path = \"../../libs/foo\" }\n[build-dependencies]\narvo-build = \"1\"\n";
    let plain = ("libs/foo/Cargo.toml", "[package]\nname = \"foo\"\n");
    let takes = ("libs/foo/Cargo.toml", NORMAL);
    assert_eq!(held("", &[ROOT, ("crates/a/Cargo.toml", a), plain]), 0, "the control");
    assert_eq!(held("", &[ROOT, ("crates/a/Cargo.toml", a), takes]), 1);
    assert_eq!(held("", &[ROOT, ("crates/a/Cargo.toml", a)]), 1, "a path that leads nowhere");
    let further = ("libs/foo/Cargo.toml", "[target.'cfg(unix)'.dependencies]\nbar = { path = \"../bar\" }\n");
    let bar = ("libs/bar/Cargo.toml", NORMAL);
    assert_eq!(held("", &[ROOT, ("crates/a/Cargo.toml", a), further, bar]), 1, "two paths on");
    let inherited = ("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n[workspace.dependencies]\nfoo = { path = \"libs/foo\" }\n");
    let a = "[dependencies]\nfoo.workspace = true\n[build-dependencies]\narvo-build = \"1\"\n";
    assert_eq!(held("", &[inherited, ("crates/a/Cargo.toml", a), takes]), 1);
}

#[test]
fn a_member_pattern_that_steps_upwards_is_not_read() {
    let up = ("Cargo.toml", "[workspace]\nmembers = [\"crates/*\", \"crates/../apps/*\"]\n");
    let fellow = ("crates/a/Cargo.toml", BUILD);
    assert_eq!(held("", &[up, fellow, ("apps/app/Cargo.toml", NORMAL)]), 1);
}

#[test]
fn a_procedural_macro_with_a_program_beside_it_is_no_macro_alone() {
    let fellow = ("crates/a/Cargo.toml", MACRO);
    assert_eq!(held("", &[ROOT, fellow, ("crates/a/src/main.rs", "fn main() {}\n")]), 1);
}

#[test]
fn a_crate_a_patch_puts_in_is_asked() {
    let root = |patch: &str| format!("[workspace]\nmembers = [\"crates/*\"]\n{patch}");
    let a = ("crates/a/Cargo.toml", "[dependencies]\nfoo = \"1\"\n[build-dependencies]\narvo-build = \"1\"\n");
    let foo = ("vendor/foo/Cargo.toml", NORMAL);
    let patched = root("[patch.crates-io]\nfoo = { path = \"vendor/foo\" }\n");
    assert_eq!(held("", &[("Cargo.toml", &patched), a, foo]), 1);
    assert_eq!(held("", &[("Cargo.toml", &root("")), a, foo]), 0, "the control");
}

#[test]
fn a_path_into_another_workspace_leaves_the_crate_held() {
    let a = ("crates/a/Cargo.toml", "[dependencies]\nfoo = { path = \"../../libs/foo\" }\n[build-dependencies]\narvo-build = \"1\"\n");
    let foo = ("libs/foo/Cargo.toml", "[dependencies]\nbar.workspace = true\n");
    let libs = ("libs/Cargo.toml", "[workspace]\nmembers = [\"foo\"]\n");
    let root = ("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\nexclude = [\"libs\"]\n");
    assert_eq!(held("", &[root, a, foo, libs]), 1);
    assert_eq!(held("", &[root, a, foo]), 0, "the control, in this workspace");
}
