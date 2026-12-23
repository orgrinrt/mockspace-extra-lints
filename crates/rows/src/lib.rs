//! The rows of a registry as its files write them.
//!
//! The view a lint is handed holds every field as one string, a list joined with a comma and a
//! space, and says nothing of where a row is. So an entry holding a comma cannot be told from two,
//! and a finding has no line to stand on. [`Rows`] reads both off the files, through the registry's
//! own reader of a table file: [`Rows::list`] is a list field as the entries it was written with, and
//! [`Rows::finding`] a finding at the line its row opens on.

use std::collections::BTreeMap;
use std::path::Path;

use mockspace::{LintError, RegistryView, View};
use mockspace_registry::{Carrier, Raw, Table};

/// The separator the engine joins a list field with.
const JOIN: &str = ", ";

/// What the files say of each row, by `namespace::id`.
#[derive(Debug, Default)]
pub struct Rows(BTreeMap<String, Row>);

#[derive(Debug)]
struct Row {
    /// The path of its file from the repository's root.
    file:  String,
    line:  usize,
    lists: BTreeMap<String, Vec<String>>,
}

impl Rows {
    /// No rows, so every list is the view's and every finding stands on the registry as a whole.
    #[must_use]
    pub const fn none() -> Self {
        Self(BTreeMap::new())
    }

    /// The rows of `namespaces` written in any table file under the directory `registry`. A file that
    /// does not read as one gives none, which the engine's own reading of the registry refuses.
    #[must_use]
    pub fn read(view: &View<'_>, registry: &Path, namespaces: &[&str]) -> Self {
        let root = view.root();
        let mut rows = BTreeMap::new();
        for path in view.walk(registry, |_, _| false) {
            if path.extension().is_none_or(|e| e != "toml") {
                continue;
            }
            // a file with no header of a wanted namespace is not parsed: most of a registry is others'
            let Some(text) = view.text(&path).filter(|t| heads_any(t, namespaces)) else {
                continue;
            };
            let file = path.strip_prefix(root).unwrap_or(&path);
            let file = file.to_string_lossy().replace('\\', "/");
            for row in Table.read(&file, text.as_bytes()).rows {
                let Some(Raw::Str(id)) = row.id.filter(|_| namespaces.contains(&row.kind.as_str()))
                else {
                    continue;
                };
                let lists = row
                    .fields
                    .into_iter()
                    .filter_map(|(name, value)| Some((name, entries(value)?)))
                    .collect();
                // of two rows by one id the first stands, and the engine refuses the second
                rows.entry(format!("{}::{id}", row.kind)).or_insert(Row {
                    file: file.clone(),
                    line: row.place.line().try_into().unwrap_or_default(),
                    lists,
                });
            }
        }
        Self(rows)
    }

    /// The entries of the list field `field` of the row `q`, trimmed, the blank ones left out.
    ///
    /// The view in `reg` is what the row holds, and the file says where it parts: the written entries
    /// are taken where they join to the view's string. A row no file read here writes, or one whose
    /// view holds something else, an expression answered among it, is the view's string split again.
    #[must_use]
    pub fn list<'a>(&'a self, reg: &'a RegistryView, q: &str, field: &str) -> Vec<&'a str> {
        let Some(held) = reg.field(q, field) else {
            return Vec::new();
        };
        let written = self
            .0
            .get(q)
            .and_then(|row| row.lists.get(field))
            .filter(|entries| entries.join(JOIN) == held);
        let entries: Vec<&str> = match written {
            Some(entries) => entries.iter().map(String::as_str).collect(),
            None => held.split(JOIN).collect(),
        };
        entries
            .into_iter()
            .map(str::trim)
            .filter(|e| !e.is_empty())
            .collect()
    }

    /// A finding of `lint` about the row `q`, at the line the row opens on. One about a row no file
    /// read here writes stands on the registry as a whole, and its message names the row either way.
    #[must_use]
    pub fn finding(&self, lint: &'static str, q: &str, message: String) -> LintError {
        let row = self.0.get(q);
        let mut e = LintError::error("registry".to_string(), row.map_or(0, |r| r.line), lint, message);
        e.path = row.map(|r| r.file.clone());
        e
    }
}

/// Whether a line of `text` opens a table of an array and names one of `namespaces`.
fn heads_any(text: &str, namespaces: &[&str]) -> bool {
    text.lines()
        .map(str::trim_start)
        .any(|l| l.starts_with("[[") && namespaces.iter().any(|n| l.contains(n)))
}

/// The entries of an array of strings, or nothing for any other value.
fn entries(value: Raw) -> Option<Vec<String>> {
    let Raw::Array(items) = value else {
        return None;
    };
    items
        .into_iter()
        .map(|item| match item {
            Raw::Str(s) => Some(s),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests;
