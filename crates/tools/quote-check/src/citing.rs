//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The words of a line, apart from the comments closing it that only cite rows.
//!
//! A document cites the row a passage states by a comment at the end of the line,
//! `<!-- tenet::a_rule -->`, and the passage says the same with it and without it. A comment is one of
//! these where everything in it is a reference as the reference syntax reads one, separated by commas or
//! space, so any path of names counts, `std::fmt` among them. One saying anything more is words.

use mockspace_refnames::{root_in_host_naming, standard_names};
use mockspace_registry::FileRef;

/// A line without the comments closing it that hold references and nothing else, and without the space
/// before them. A comment with words after it is words of the line.
pub(crate) fn words_of(line: &str) -> &str {
    let mut rest = line;
    while let Some((before, comment)) = closing_comment(rest) {
        let mut cited = comment
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|t| !t.is_empty())
            .peekable();
        if cited.peek().is_none() || !cited.all(is_reference) {
            break;
        }
        rest = before.trim_end();
    }
    rest
}

/// The comment a line ends on, and what stands before it. A comment runs from the first `<!--` that no
/// earlier comment holds, so one written inside another opens nothing.
fn closing_comment(line: &str) -> Option<(&str, &str)> {
    let open = line.trim_end().strip_suffix("-->")?;
    let from = open.rfind("-->").map_or(0, |at| at + "-->".len());
    let at = from + open[from ..].find("<!--")?;
    Some((&open[.. at], &open[at + "<!--".len() ..]))
}

/// Whether a text names a row, or a place in a document by a heading, a line or a span of lines.
fn is_reference(text: &str) -> bool {
    FileRef::parse(text).is_some()
        || standard_names(text)
            .or_else(|| root_in_host_naming(text))
            .is_some_and(|names| names.len() > 1)
}
