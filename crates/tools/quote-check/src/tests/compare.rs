//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

use super::Memory;
use crate::compare::{Verdict, compare};
use crate::locator::parse;

const DOC: &str =
    "# Title\n\nThe first line of prose.\nThe second line of prose.  \n\n## Next\nA third line.\n";

fn check(doc: &str, quote: &str) -> Verdict {
    let mut src = Memory::default().with("r1", "seed/DOC.md", DOC);
    let cited = parse(doc, "seed").expect("the locator reads");
    compare(&mut src, "r1", &cited, quote, "---")
}

#[test]
fn a_quote_that_is_the_lines_is_exact() {
    assert_eq!(
        check(
            "DOC.md:3-4",
            "The first line of prose.\nThe second line of prose.  \n"
        ),
        Verdict::Exact
    );
}

#[test]
fn space_dropped_at_a_line_end_is_trailing_and_never_exact() {
    assert_eq!(
        check(
            "DOC.md:3-4",
            "The first line of prose.\nThe second line of prose.\n"
        ),
        Verdict::Trailing
    );
}

#[test]
fn a_carriage_return_reads_as_trailing_space() {
    assert_eq!(
        check(
            "DOC.md:3-4",
            "The first line of prose.\r\nThe second line of prose.\r\n"
        ),
        Verdict::Trailing
    );
}

#[test]
fn a_blank_line_closing_the_range_dropped_is_edge_blank_and_never_trailing() {
    assert_eq!(
        check(
            "DOC.md:3-5",
            "The first line of prose.\nThe second line of prose.\n"
        ),
        Verdict::EdgeBlank
    );
}

#[test]
fn two_ranges_joined_by_the_separator_are_joined() {
    let quote = "The first line of prose.\n---\nA third line.\n";
    assert_eq!(check("DOC.md:3-3, DOC.md:7-7", quote), Verdict::Joined);
}

#[test]
fn a_separator_inside_one_range_is_a_difference_and_never_joined() {
    let quote = "The first line of prose.\n---\nThe second line of prose.\n";
    assert!(matches!(check("DOC.md:3-4", quote), Verdict::Differs {
        at: 2,
        ..
    }));
}

#[test]
fn tabs_and_doubled_spaces_inside_a_line_are_spacing() {
    assert_eq!(
        check("DOC.md:3-3", "The\tfirst  line of prose.\n"),
        Verdict::Spacing
    );
}

#[test]
fn a_changed_word_differs_at_its_line_and_names_both_sides() {
    let v = check(
        "DOC.md:3-4",
        "The first line of prose.\nThe second line of verse.\n",
    );
    assert_eq!(v, Verdict::Differs {
        at:     2,
        cited:  "The second line of prose.".to_owned(),
        quoted: "The second line of verse.".to_owned(),
    });
    assert!(!v.faithful());
}

#[test]
fn a_quote_short_of_its_range_differs_where_it_stops() {
    assert!(matches!(
        check("DOC.md:3-4", "The first line of prose.\n"),
        Verdict::Differs {
            at: 2,
            ..
        }
    ));
}

#[test]
fn a_file_the_revision_lacks_is_no_file() {
    assert_eq!(
        check("GONE.md:1-1", "x\n"),
        Verdict::NoFile("seed/GONE.md".to_owned())
    );
}

#[test]
fn a_range_past_the_end_is_past_end_and_the_line_after_the_last_is_not() {
    assert!(matches!(
        check("DOC.md:7-9", "A third line.\n"),
        Verdict::PastEnd {
            last: 9,
            lines: 7,
            ..
        }
    ));
    assert_eq!(check("DOC.md:7-8", "A third line.\n"), Verdict::Exact);
}

#[test]
fn the_faithful_verdicts_are_the_five_quirks_and_exact() {
    for v in [
        Verdict::Exact,
        Verdict::Trailing,
        Verdict::EdgeBlank,
        Verdict::Joined,
        Verdict::Spacing,
    ] {
        assert!(v.faithful(), "{} is faithful", v.name());
    }
    assert!(!Verdict::NoFile(String::new()).faithful());
    assert!(
        !Verdict::PastEnd {
            path:  String::new(),
            last:  2,
            lines: 1,
        }
        .faithful()
    );
}

/// The verdict of a quote against one line of a source.
fn against(line: &str, quote: &str) -> Verdict {
    let mut src =
        Memory::default().with("r1", "seed/CITED.md", &format!("{line}\nThe next line.\n"));
    let cited = parse("CITED.md:1-2", "seed").expect("the locator reads");
    compare(
        &mut src,
        "r1",
        &cited,
        &format!("{quote}\nThe next line.\n"),
        "---",
    )
}

#[test]
fn a_comment_that_only_cites_rows_is_no_words_of_the_line_it_closes() {
    for comment in [
        "<!-- tenet::a_rule -->",
        "<!-- tenet::a_rule, tenet::b_rule -->",
        "<!--research::a_note::the_heading-->",
        "<!-- ember-renderer::a_row -->",
        "<!-- tenet::a_rule --> <!-- tenet::b_rule -->",
        "<!-- research::a_note::12 -->",
        "<!-- research::a_note::3..9 -->",
        "<!-- research::a_note<md>::the_heading -->",
    ] {
        assert_eq!(
            against(&format!("A rule holds. {comment}"), "A rule holds."),
            Verdict::Exact,
            "{comment}"
        );
        // a quote taken while the line cited another row
        assert_eq!(
            against(
                &format!("A rule holds. {comment}"),
                "A rule holds. <!-- tenet::old_rule -->"
            ),
            Verdict::Exact,
            "{comment}"
        );
        assert_eq!(
            against("A rule holds.", &format!("A rule holds. {comment}")),
            Verdict::Exact,
            "{comment}"
        );
    }
}

#[test]
fn a_comment_that_says_anything_else_is_words_and_so_is_one_inside_a_line() {
    for line in [
        "A rule holds. <!-- see tenet::a_rule -->",
        "A rule holds. <!-- a_rule -->",
        "A rule holds. <!-- -->",
        "A rule holds. <!-- tenet::a_rule",
        "A rule holds. <!-- see <!-- tenet::a_rule -->",
        "A rule <!-- tenet::a_rule --> holds.",
    ] {
        assert!(
            matches!(against(line, "A rule holds."), Verdict::Differs { .. }),
            "{line}"
        );
        assert_eq!(against(line, line), Verdict::Exact, "{line}");
    }
}

#[test]
fn words_that_differ_beside_a_citing_comment_are_told_without_it() {
    assert_eq!(
        against("A rule holds. <!-- tenet::a_rule -->", "A rule held."),
        Verdict::Differs {
            at:     1,
            cited:  "A rule holds.".into(),
            quoted: "A rule held.".into(),
        }
    );
}

#[test]
fn a_comment_the_first_one_opens_is_read_from_where_it_opens() {
    // the second `<!--` is inside the comment the first one opened, so the comment says more
    let line = "A rule holds. <!-- see <!-- tenet::a_rule -->";
    assert_eq!(against(line, "A rule holds. <!-- see"), Verdict::Differs {
        at:     1,
        cited:  line.into(),
        quoted: "A rule holds. <!-- see".into(),
    });
}

#[test]
fn a_comment_written_as_code_opens_nothing_and_the_citing_one_after_it_is_still_read() {
    for words in [
        "A comment opens with `<!--`.",
        "It opens with ``<!-- ` `` and closes with `-->`.",
        "A tick ` alone, then words.",
        "An aside <!-- not a citation --> and words.",
    ] {
        assert_eq!(
            against(&format!("{words} <!-- tenet::a_rule -->"), words),
            Verdict::Exact,
            "{words}"
        );
    }
    // THE CONTROL: a citing comment that is itself code is what the line says.
    let line = "Cite a row as `<!-- tenet::a_rule -->`";
    assert!(matches!(
        against(line, "Cite a row as"),
        Verdict::Differs { .. }
    ));
}
