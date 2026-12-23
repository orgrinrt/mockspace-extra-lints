//! Whether a crate is run at build time only, so that nothing it holds is in what is shipped.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use mockspace_lint_rules::LintContext;

use super::{manifest, names_under, own_name, read_toml, workspace_dependencies, workspace_root};
use crate::util::glob_matches;

/// Whether its workspace runs the crate at build time only, so that nothing it holds is in what the
/// workspace ships: some crate of it builds on this one, and each one that does runs it from its
/// `build.rs` or as a procedural macro.
///
/// A crate none of them takes, one that is linked into something of its own, one in no workspace, and
/// one whose workspace cannot be read whole say nothing of the kind, so none of them is taken for one.
/// An edge under `[dev-dependencies]` counts neither way, since a test is not shipped. What another
/// workspace builds from the crate is not seen from here unless a path leads there.
#[must_use]
pub fn runs_only_at_build(ctx: &LintContext) -> bool {
    let Some(own) = manifest(ctx) else {
        return false;
    };
    let (Some(name), Some(fellows), false) = (own_name(own), fellows(ctx, own), is_linked(ctx, ctx.crate_dir(), own))
    else {
        return false;
    };
    let workspace = workspace_dependencies(ctx, own);
    let mut taken = false;
    for (dir, fellow) in &fellows {
        let takes = |kind| names_under(kind, fellow, workspace, |package| package == name);
        if takes("dependencies") {
            if !is_proc_macro(fellow) || is_linked(ctx, dir, fellow) {
                return false;
            }
            taken = true;
        }
        taken |= takes("build-dependencies");
    }
    taken
}

/// Whether the crate in `dir` builds something of its own that is shipped: a binary, or a library linked
/// from outside Rust.
fn is_linked(ctx: &LintContext, dir: &Path, manifest: &toml::Table) -> bool {
    let foreign = manifest
        .get("lib")
        .and_then(|lib| lib.get("crate-type").or_else(|| lib.get("crate_type")))
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .any(|kind| matches!(kind.as_str(), Some("bin" | "cdylib" | "dylib" | "staticlib")));
    foreign
        || manifest.contains_key("bin")
        || ["src/main.rs", "src/bin"]
            .iter()
            .any(|f| ctx.view().exists(dir.join(f)))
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

/// The crates asked, each by its directory: the workspace's root, each member it lists, each crate
/// beside this one, and each a `path` edge or a `[patch]` of one of them leads to. Nothing where there
/// is no workspace, or where one of them cannot be read or is of another.
fn fellows<'a>(ctx: &LintContext<'a>, own: &toml::Table) -> Option<BTreeMap<PathBuf, &'a toml::Table>> {
    let (root, workspace) = workspace_root(ctx, ctx.crate_dir(), own)?;
    let table = workspace.get("workspace")?;
    let mut asked = vec![root.clone()];
    let members = table.get("members").and_then(toml::Value::as_array);
    for member in members.into_iter().flatten() {
        let member = member.as_str()?;
        if member.contains(['*', '?', '[']) {
            asked.extend(matching(ctx, &root, member)?);
        } else {
            asked.push(root.join(member));
        }
    }
    asked.extend(matching(ctx, ctx.crate_dir().parent()?, "*")?);
    asked.extend(paths_of(table.get("dependencies"), &root));
    let patches = workspace.get("patch").and_then(toml::Value::as_table);
    for patch in patches.into_iter().flat_map(toml::Table::values) {
        asked.extend(paths_of(Some(patch), &root));
    }

    let mut fellows = BTreeMap::new();
    while let Some(dir) = asked.pop() {
        let dir = folded(&dir);
        if fellows.contains_key(&dir) {
            continue;
        }
        let manifest = read_toml(ctx, &dir.join("Cargo.toml"))?;
        // a crate of another workspace inherits its edges from there, which are not read here
        if folded(&workspace_root(ctx, &dir, manifest)?.0) != folded(&root) {
            return None;
        }
        let per_target = manifest.get("target").and_then(toml::Value::as_table);
        let tables = per_target
            .into_iter()
            .flat_map(|targets| targets.values().filter_map(toml::Value::as_table))
            .chain([manifest]);
        for table in tables {
            for kind in ["dependencies", "build-dependencies", "dev-dependencies"] {
                asked.extend(paths_of(table.get(kind), &dir));
            }
        }
        fellows.insert(dir, manifest);
    }
    Some(fellows)
}

/// The directories the `path` edges of a dependency table lead to, each written from `dir`.
fn paths_of(dependencies: Option<&toml::Value>, dir: &Path) -> Vec<PathBuf> {
    dependencies
        .and_then(toml::Value::as_table)
        .into_iter()
        .flat_map(toml::Table::values)
        .filter_map(|spec| spec.get("path")?.as_str())
        .map(|path| dir.join(path))
        .collect()
}

/// `path` with `.` and `..` folded away by name, so one directory has one name.
fn folded(path: &Path) -> PathBuf {
    path.components().fold(PathBuf::new(), |mut out, part| {
        match part {
            Component::CurDir => {},
            Component::ParentDir => {
                out.pop();
            },
            part => out.push(part),
        }
        out
    })
}

/// The crates under `root` a member pattern names, each part of it matched against one name. Nothing
/// where the pattern is written in a way this does not match, a character class, a `**` or a step
/// upwards.
fn matching(ctx: &LintContext, root: &Path, pattern: &str) -> Option<Vec<PathBuf>> {
    if pattern.contains('[') || pattern.split('/').any(|part| part == ".." || part == "**") {
        return None;
    }
    let mut dirs = vec![root.to_path_buf()];
    for part in pattern.split('/').filter(|part| !part.is_empty() && *part != ".") {
        dirs = dirs
            .iter()
            .filter_map(|dir| Some((dir, ctx.view().list(dir)?)))
            .flat_map(|(dir, listing)| {
                listing
                    .entries()
                    .iter()
                    .filter(|entry| glob_matches(part, entry.name()))
                    .map(|entry| dir.join(entry.name()))
            })
            .collect();
    }
    dirs.retain(|dir| ctx.view().is_file(dir.join("Cargo.toml")));
    Some(dirs)
}
