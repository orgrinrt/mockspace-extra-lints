//! The rows of a registry as its files write them.
//!
//! The view a lint is handed holds every field as one string, a list joined with a comma and a
//! space, and says nothing of where a row is. So an entry holding a comma cannot be told from two,
//! and a finding has no line to stand on. [`Rows`] reads both off the files, through the registry's
//! own reader of a table file: [`Rows::list`] parts a list field as it was written, and
//! [`Rows::finding`] makes a finding at the line its row opens on.

use std::collections::BTreeMap;
use std::path::Path;

use mockspace::reading::Entry;
use mockspace::{LintError, RegistryView, View};
use mockspace_registry::{Carrier, Expr, Raw, Table};

/// The separator the engine joins a list field with.
const JOIN: &str = ", ";

/// The rows read, in the order of their files, and the first of each `namespace::id`.
#[derive(Debug, Default)]
pub struct Rows {
    rows:  Vec<Row>,
    first: BTreeMap<String, usize>,
}

/// One row as its file writes it.
#[derive(Debug)]
pub struct Row {
    /// Its `namespace::id`.
    pub name: String,
    /// The path of its file from the repository's root.
    file:     String,
    line:     usize,
    fields:   Vec<(String, Raw)>,
}

impl Row {
    /// A field written as a string, or nothing where it is absent or anything else.
    #[must_use]
    pub fn text(&self, field: &str) -> Option<&str> {
        match self.field(field)? {
            Raw::Str(s) => Some(s),
            _ => None,
        }
    }

    /// A finding of `lint` about this row, at the line it opens on.
    #[must_use]
    pub fn finding(&self, lint: &'static str, message: String) -> LintError {
        let mut e = LintError::error("registry".to_string(), self.line, lint, message);
        e.path = Some(self.file.clone());
        e
    }

    fn field(&self, field: &str) -> Option<&Raw> {
        self.fields
            .iter()
            .find(|(name, _)| name == field)
            .map(|(_, value)| value)
    }

    /// The entries of a field written as an array of strings.
    fn entries(&self, field: &str) -> Option<Vec<&str>> {
        let Raw::Array(items) = self.field(field)? else {
            return None;
        };
        items
            .iter()
            .map(|item| match item {
                Raw::Str(s) => Some(s.as_str()),
                _ => None,
            })
            .collect()
    }
}

impl Rows {
    /// No rows, so every list is parted at the join and every finding stands on the registry.
    #[must_use]
    pub const fn none() -> Self {
        Self {
            rows:  Vec::new(),
            first: BTreeMap::new(),
        }
    }

    /// The rows of `namespaces` written in any table file under the directory `registry` that the
    /// engine reads, which is none under a directory whose name opens with a dot. A file that does not
    /// read as one gives none, and the engine's own reading of the registry refuses it.
    #[must_use]
    pub fn read(view: &View<'_>, registry: &Path, namespaces: &[&str]) -> Self {
        let root = view.root();
        let mut out = Self::none();
        for path in view.walk(registry, |_, entry| Entry::is_dir(entry) && entry.name().starts_with('.')) {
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
                let namespace = folded(&row.kind);
                let Some(Raw::Str(id)) = row.id.filter(|_| namespaces.contains(&namespace.as_str()))
                else {
                    continue;
                };
                let name = format!("{namespace}::{id}");
                // of two rows by one id the first stands, and the engine refuses the second
                out.first.entry(name.clone()).or_insert(out.rows.len());
                out.rows.push(Row {
                    name,
                    file: file.clone(),
                    line: row.place.line().try_into().unwrap_or_default(),
                    fields: row.fields,
                });
            }
        }
        out
    }

    /// Every row read, a second one by the same id among them.
    pub fn iter(&self) -> impl Iterator<Item = &Row> {
        self.rows.iter()
    }

    fn get(&self, name: &str) -> Option<&Row> {
        self.first.get(name).map(|at| &self.rows[*at])
    }

    /// The entries of the list field `field` of the row `name`, trimmed, the blank ones left out.
    ///
    /// The view in `reg` is what the row holds, and the file says where it parts. A row no file read
    /// here writes, or one the view holds otherwise than the file writes it, is parted at the join.
    #[must_use]
    pub fn list<'a>(&self, reg: &'a RegistryView, name: &str, field: &str) -> Vec<&'a str> {
        let Some(held) = reg.field(name, field) else {
            return Vec::new();
        };
        self.get(name)
            .and_then(|row| parted(held, &row.entries(field)?))
            .unwrap_or_else(|| held.split(JOIN).collect())
            .into_iter()
            .map(str::trim)
            .filter(|e| !e.is_empty())
            .collect()
    }

    /// A finding of `lint` about the row `name`, at the line it opens on. One about a row no file read
    /// here writes stands on the registry as a whole, and its message names the row either way.
    #[must_use]
    pub fn finding(&self, lint: &'static str, name: &str, message: String) -> LintError {
        match self.get(name) {
            Some(row) => row.finding(lint, message),
            None => LintError::error("registry".to_string(), 0, lint, message),
        }
    }
}

/// `held` parted into as many entries as `written` has, each written one found where it stands. An
/// entry holding an expression is held as its answer, so it reaches to the next written one. Nothing
/// where the two do not match, or where an answer's end cannot be told: two such entries on end,
/// or the next written one found more than once.
fn parted<'a>(held: &'a str, written: &[&str]) -> Option<Vec<&'a str>> {
    let mut out = Vec::with_capacity(written.len());
    let mut rest = held;
    for (at, entry) in written.iter().enumerate() {
        let next = written.get(at + 1);
        let end = match next {
            _ if !is_expression(entry) => rest.starts_with(entry).then_some(entry.len())?,
            None => rest.len(),
            Some(next) if is_expression(next) => return None,
            Some(next) => {
                let next = format!("{JOIN}{next}");
                let end = rest.find(&next)?;
                // from one byte on, the separator's comma, so one overlapping the first is seen too
                if rest[end + 1 ..].contains(&next) {
                    return None;
                }
                end
            },
        };
        out.push(&rest[.. end]);
        rest = &rest[end ..];
        if next.is_some() {
            rest = rest.strip_prefix(JOIN)?;
        }
    }
    rest.is_empty().then_some(out)
}

/// Whether the registry answers a written string rather than holding it as it is.
fn is_expression(entry: &str) -> bool {
    Expr::of(entry).is_some()
}

/// A namespace as the engine names it, whatever the header's case and separators.
fn folded(kind: &str) -> String {
    mockspace_refnames::fold(kind).map_or_else(|| kind.to_string(), |name| name.to_string())
}

/// Whether a line of `text` opens a table of an array and may name one of `namespaces`.
fn heads_any(text: &str, namespaces: &[&str]) -> bool {
    text.lines()
        .filter_map(|line| line.trim_start().strip_prefix("[["))
        .map(|header| header.to_ascii_lowercase().replace('-', "_"))
        .any(|header| namespaces.iter().any(|n| header.contains(n)))
}

#[cfg(test)]
mod tests;
