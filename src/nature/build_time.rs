//! Whether a crate is run at build time only, so that nothing it holds is in what is shipped.

use std::path::{Path, PathBuf};

use mockspace_lint_rules::LintContext;

use super::{manifest, names_under, own_name, read_toml, workspace_dependencies, workspace_root};
use crate::util::glob_matches;

/// Whether nothing the crate holds reaches a binary somebody ships: some crate of its workspace
/// builds on it, and each one that does runs it at build time only, from its `build.rs` or as a
/// procedural macro.
///
/// The crates asked are the members the workspace lists and every crate beside this one, listed or
/// not. A crate none of them takes, one that is linked into something of its own, one in no
/// workspace, and one with a listed member that cannot be read say nothing of the kind, so none of
/// them is taken for one. An edge under `[dev-dependencies]` counts neither way, since a test is not
/// shipped.
#[must_use]
pub fn runs_only_at_build(ctx: &LintContext) -> bool {
    let Some(own) = manifest(ctx) else {
        return false;
    };
    let (Some(name), Some(fellows), false) = (own_name(own), fellows(ctx, own), is_linked(ctx, own))
    else {
        return false;
    };
    let workspace = workspace_dependencies(ctx, own);
    let mut taken = false;
    for fellow in fellows {
        let takes = |kind| names_under(kind, fellow, workspace, |package| package == name);
        if takes("dependencies") {
            if !is_proc_macro(fellow) {
                return false;
            }
            taken = true;
        }
        taken |= takes("build-dependencies");
    }
    taken
}

/// Whether the crate builds something of its own that is shipped: a binary, or a library linked
/// from outside Rust.
fn is_linked(ctx: &LintContext, own: &toml::Table) -> bool {
    let foreign = own
        .get("lib")
        .and_then(|lib| lib.get("crate-type").or_else(|| lib.get("crate_type")))
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .any(|kind| matches!(kind.as_str(), Some("bin" | "cdylib" | "dylib" | "staticlib")));
    foreign
        || own.contains_key("bin")
        || ["src/main.rs", "src/bin"]
            .iter()
            .any(|f| ctx.view().exists(ctx.crate_dir().join(f)))
}

/// Whether the manifest declares its library a procedural macro, which the compiler loads and
/// nothing links.
fn is_proc_macro(manifest: &toml::Table) -> bool {
    manifest
        .get("lib")
        .and_then(|lib| lib.get("proc-macro").or_else(|| lib.get("proc_macro")))
        .and_then(toml::Value::as_bool)
        .unwrap_or(false)
}

/// The manifests of the crate's workspace: its root, each member it lists and each crate beside this
/// one. Nothing where there is no workspace or a listed member cannot be read.
fn fellows<'a>(ctx: &LintContext<'a>, own: &toml::Table) -> Option<Vec<&'a toml::Table>> {
    let (root, workspace) = workspace_root(ctx, own)?;
    let mut manifests = vec![workspace];
    let members = workspace
        .get("workspace")
        .and_then(|w| w.get("members"))
        .and_then(toml::Value::as_array);
    for member in members.into_iter().flatten() {
        // a character class is not matched here, so a pattern with one is not read
        let member = member.as_str().filter(|m| !m.contains('['))?;
        if member.contains(['*', '?']) {
            manifests.extend(crates_among(ctx, &matching(ctx, &root, member)));
        } else {
            manifests.push(read_toml(ctx, &root.join(member).join("Cargo.toml"))?);
        }
    }
    let beside = ctx.crate_dir().parent()?;
    manifests.extend(crates_among(ctx, &matching(ctx, beside, "*")));
    Some(manifests)
}

/// The manifests of those of `dirs` that are crates.
fn crates_among<'a>(ctx: &LintContext<'a>, dirs: &[PathBuf]) -> Vec<&'a toml::Table> {
    dirs.iter()
        .filter_map(|dir| read_toml(ctx, &dir.join("Cargo.toml")))
        .collect()
}

/// The directories under `root` a member pattern names, each part of it matched against one name.
fn matching(ctx: &LintContext, root: &Path, pattern: &str) -> Vec<PathBuf> {
    pattern
        .split('/')
        .filter(|part| !part.is_empty() && *part != ".")
        .fold(vec![root.to_path_buf()], |dirs, part| {
            dirs.iter()
                .filter_map(|dir| Some((dir, ctx.view().list(dir)?)))
                .flat_map(|(dir, listing)| {
                    listing
                        .entries()
                        .iter()
                        .filter(|entry| glob_matches(part, entry.name()))
                        .map(|entry| dir.join(entry.name()))
                })
                .collect()
        })
}
