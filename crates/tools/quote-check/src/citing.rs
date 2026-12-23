//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The words of a line, apart from the comments closing it that only cite rows.
//!
//! A document cites the row a passage states by a comment at the end of the line,
//! `<!-- tenet::a_rule -->`, and the passage says the same with it and without it. A comment is one of
//! these where everything in it is a reference as the reference syntax reads one, separated by commas or
//! space, so any path of lower-case names counts, `std::fmt` among them. One saying anything more is
//! words.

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

/// The comment a line ends on, and what stands before it. The line is read from its start, so a `<!--`
/// in a code span or inside an earlier comment opens nothing.
fn closing_comment(line: &str) -> Option<(&str, &str)> {
    let line = line.trim_end();
    let mut at = 0;
    while let Some(step) = line[at ..].find(['`', '<']) {
        let here = at + step;
        let rest = &line[here ..];
        at = if rest.starts_with('`') {
            here + code_span(rest)
        } else if let Some(comment) = rest.strip_prefix("<!--") {
            let end = comment.find("-->")?;
            if comment.len() == end + "-->".len() {
                return Some((&line[.. here], &comment[.. end]));
            }
            here + "<!--".len() + end + "-->".len()
        } else {
            here + 1
        };
    }
    None
}

/// How far the code span opening `text` reaches: to the end of the next run of as many backticks, or
/// past its own run where none closes it, since the backticks are then words.
fn code_span(text: &str) -> usize {
    let run = |s: &str| s.len() - s.trim_start_matches('`').len();
    let opened = run(text);
    let mut at = opened;
    while let Some(step) = text[at ..].find('`') {
        let here = at + step;
        let ticks = run(&text[here ..]);
        if ticks == opened {
            return here + ticks;
        }
        at = here + ticks;
    }
    opened
}

/// Whether a text names a row, or a place in a document by a heading, a line or a span of lines.
fn is_reference(text: &str) -> bool {
    FileRef::parse(text).is_some()
        || standard_names(text)
            .or_else(|| root_in_host_naming(text))
            .is_some_and(|names| names.len() > 1)
}
