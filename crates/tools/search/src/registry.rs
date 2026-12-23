//! The registry's side of a search: the rows that carry the question, the keywords they lend it,
//! the documents the rows cite, and the day the canon last spoke on the subject.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use corpus::Query;
use mockspace::tool::ToolContext;
use mockspace_registry::{Env, FileRef, Location, cache_scope, list};
use muisti::repo::RepoIndex;

/// Fields that are citations rather than prose. A hit in one says a document or a
/// row was named, not that a subject was discussed: `provenance` names the note a
/// row came from, and `cites`, `superseded_by` and `subject` name other rows.
///
/// **They are excluded from the text search and read for something else.** A
/// provenance entry names the file a row came from, so the set of them is the
/// set of research this registry has actually absorbed, and the difference
/// between that set and what a search returns is the transcription nobody has
/// done. That difference is the whole output of this tool.
pub(crate) const NOT_PROSE: &[&str] =
    &["provenance", "cites", "superseded_by", "subject", "related"];

/// How many registry keywords may join the question.
///
/// A cap rather than a filter on quality, because quality is not decidable here:
/// a keyword is a word somebody thought worth searching for, and the tool cannot
/// tell which of a row's fifteen bears on this question. What it can do is prefer
/// the rows that carry most of the question and stop at a number where the
/// ranking still discriminates.
pub(crate) const EXPANSION: usize = 24;

/// The day the canon last changed on this subject: the latest commit to any file that holds a
/// row binding it. A research note older than this was written before the canon last spoke.
pub(crate) fn canon_changed(index: &RepoIndex, binding: &[String]) -> Option<i64> {
    binding
        .iter()
        .filter_map(|q| index.row(q).ok().flatten())
        .map(|r| r.path)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter_map(|file| index.changed_day(&file))
        .max()
}

/// Each row as the report names it, a superseded tenet followed by what supersedes it.
///
/// A superseded tenet stays whole in the canon so its replacement is read with it in
/// view. Listed bare beside the rows that bind, it reads as one of them.
pub(crate) fn marked(ctx: &ToolContext<'_>, rows: &[String]) -> Vec<String> {
    rows.iter()
        .map(|q| {
            match ctx.registry.field(q, "superseded_by").map(str::trim) {
                Some(s) if !s.is_empty() => {
                    format!("{q}  superseded by {}", s.trim_matches(['[', ']', '"']))
                },
                _ => q.clone(),
            }
        })
        .collect()
}

/// Rows carrying the subject, and every keyword those rows declare.
///
/// The keywords come from the rows that matched, not from the whole registry. A
/// question about licensing should not be expanded with the vocabulary of the
/// boot chain, and expanding from everything is how a search stops
/// discriminating.
pub(crate) fn registry_pass(
    ctx: &ToolContext<'_>,
    index: &RepoIndex,
    probe: &Query,
) -> (Vec<String>, Vec<String>, Vec<String>) {
    // The same expansion the corpus gets, applied to rows. Matching the raw
    // phrase as a substring was the first version and it failed on the one
    // question this tool was built for: no row contains the string "two
    // surfaces data store", so nothing matched, nothing was harvested, and the
    // corpus search ran with no registry vocabulary at all. A row is a document
    // like any other and is matched like one.
    let mut scored: Vec<(usize, String, Vec<String>)> = Vec::new();

    let namespaces: Vec<String> = ctx.registry.namespaces().map(str::to_string).collect();
    for ns in &namespaces {
        for q in ctx.registry.rows_in(ns) {
            let Some(row) = ctx.registry.row(q) else {
                continue;
            };
            let mut prose = q.replace('_', " ");
            let mut declared: Vec<String> = Vec::new();
            for (name, value) in row {
                if NOT_PROSE.contains(&name.as_str()) {
                    continue;
                }
                if name == "keywords" {
                    // A `string[]` arrives as one rendered value, so both
                    // separators are split and the quoting stripped.
                    for k in value.split(['\n', ',']) {
                        let k = k.trim().trim_matches(['"', '[', ']', ' ']);
                        if k.len() > 2 {
                            declared.push(k.to_lowercase());
                        }
                    }
                }
                prose.push(' ');
                prose.push_str(value);
            }
            let prose = prose.to_lowercase();
            let hits = probe
                .terms
                .iter()
                .filter(|t| !Query::find(&t.stem, &prose).is_empty())
                .count();
            if hits > 0 {
                scored.push((hits, q.clone(), declared));
            }
        }
    }

    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let rows: Vec<String> = scored.iter().map(|(_, q, _)| q.clone()).collect();

    // Keywords come only from the rows that carry most of the question. A row
    // matching one common word of it is not about the subject, and harvesting
    // from every such row is how a search stops discriminating: on this
    // registry, taking keywords from every partial match produced ninety terms
    // and a ranking indistinguishable from a word count.
    let best = scored.first().map_or(0, |(h, ..)| *h);
    let floor = best.saturating_sub(1).max(1);
    let binding: Vec<String> = scored
        .iter()
        .filter(|(h, ..)| *h >= floor)
        .map(|(_, q, _)| q.clone())
        .collect();
    // Ranked by how much of the question their own row carries, then capped.
    // Uncapped, one broad row's keyword list put `cars`, `guitars` and `kitchen
    // appliances` into a search about a data store, and ninety terms is a
    // ranking that no longer discriminates.
    let mut ranked: Vec<(usize, String)> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for (hits, _, declared) in &scored {
        if *hits < floor {
            continue;
        }
        for k in declared {
            if seen.insert(k.clone()) {
                ranked.push((*hits, k.clone()));
            }
        }
    }
    // How many documents carry a keyword, asked of the same index the ranking
    // will use. A phrase is not a key there, so it is measured on its rarest
    // word: `mere aggregation` is as rare as `aggregation` at worst, and taking
    // the rarest is the closest single-key answer available without scanning.
    let df = |k: &str| {
        corpus::terms::words(k)
            .iter()
            .map(|w| index.doc_frequency(w).unwrap_or(0))
            .min()
            .unwrap_or(0)
    };
    (rows, rank_keywords(ranked, df, EXPANSION), binding)
}

/// Which of the harvested keywords are worth a slot in the question.
///
/// **Ordered by the row's own hits first, then by how much a keyword
/// discriminates.** The row score stays the primary key because a keyword from a
/// row carrying two words of the question is about the subject, while a rare word
/// from a row that barely matched is a coincidence.
///
/// The tie-break is what this fixes. It was alphabetical, and on a one-word
/// subject every matching row ties at one hit, so the tie-break decided the whole
/// expansion and the cap fell wherever the alphabet ran out. A licensing question
/// searched `aggregate`, `bundling` and `copyleft`, and never searched `gpl`,
/// `licence`, `mpl` or `spdx`, which sit on the same rows and are the words the
/// subject is actually argued in.
///
/// **Rarest first among the terms the corpus carries, and terms it carries
/// nowhere go last.** Rarity is the discriminating power the ranker already
/// weighs, so this picks the keywords that will decide a placement rather than
/// the ones that will match everything. Sorting purely by rarity would fill every
/// slot with terms present in no document, which searches for nothing.
pub(crate) fn rank_keywords(
    mut candidates: Vec<(usize, String)>,
    df: impl Fn(&str) -> usize,
    cap: usize,
) -> Vec<String> {
    let mut ranked: Vec<(usize, usize, String)> = candidates
        .drain(..)
        .map(|(hits, k)| {
            let d = df(&k);
            // A term in no document is dead: last, and ordered among its own
            // kind by the alphabet so a run is reproducible.
            (hits, if d == 0 { usize::MAX } else { d }, k)
        })
        .collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    ranked.truncate(cap);
    ranked.into_iter().map(|(_, _, k)| k).collect()
}

/// Every document the registry cites, by its path from the repository's root, and how many rows cite
/// it.
///
/// **The join that makes this tool answer a question rather than list files.** A
/// document the registry already cites has been read by somebody who wrote a row
/// from it; one it has never cited is material this canon has not absorbed, and
/// telling those apart is the difference between a search and a worklist.
///
/// A citation is read and followed by the engine's own reader of one, over the roots
/// `mockspace.toml` declares. A document counts as cited wherever a citation reaches it: one whose
/// heading is gone, or that names an extension it need not, still says the row came from there, and the
/// engine's own check is what reports the citation.
///
/// # Errors
///
/// A `mockspace.toml` that does not read, since every document would come back uncited.
pub(crate) fn cited_files(ctx: &ToolContext<'_>) -> Result<BTreeMap<String, usize>, String> {
    let env = Env::from_dir(ctx.mock_dir)?;
    let root = resolved(ctx.repo_root)?;
    // each directory a citation walks through is listed once for all of them
    let _listed = cache_scope();
    let mut cited: BTreeMap<String, usize> = BTreeMap::new();
    for ns in ctx.registry.namespaces() {
        for q in ctx.registry.rows_in(ns) {
            // a row citing one document at two places is one row that cites it
            let of_row: BTreeSet<String> = NOT_PROSE
                .iter()
                .filter_map(|field| ctx.registry.field(q, field))
                .flat_map(list)
                .filter_map(|entry| cited_file(&env, &root, entry))
                .collect();
            for path in of_row {
                *cited.entry(path).or_insert(0) += 1;
            }
        }
    }
    Ok(cited)
}

/// A path with its links and its `..` followed, as every path here is compared.
fn resolved(path: &Path) -> Result<PathBuf, String> {
    path.canonicalize()
        .map_err(|e| format!("`{}` cannot be followed: {e}", path.display()))
}

/// The file a citation reaches, from `repo_root` as [`resolved`] gives it, or nothing where the entry
/// cites no file of the repository: another row, a root nobody declares, a document that is not there,
/// or one outside the repository, which no index of it holds.
fn cited_file(env: &Env, repo_root: &Path, entry: &str) -> Option<String> {
    let citation = FileRef::parse(entry)?;
    let root = env.repo_root.join(env.roots.get(&citation.root)?);
    let (Location::Found(file) | Location::NeedlessExtension(file)) = citation.locate(&root) else {
        return None;
    };
    let file = resolved(&file).ok()?;
    let file = file.strip_prefix(repo_root).ok()?;
    Some(file.to_string_lossy().replace('\\', "/"))
}
