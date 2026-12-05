//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The fields read as a value and the fields kept as text, held to what the pack declares.

use super::READ;
use crate::schema::{HELD, declared};

/// The fields of each namespace that are display text: a rule reads their text and no more.
const TEXT: [(&str, &[&str]); 4] = [
    ("ticket_state", &["title", "what"]),
    ("ticket_kind", &["title", "what", "view"]),
    ("ticket", &["title", "what", "brief", "preview", "answers"]),
    ("ticket_move", &["why", "answer"]),
];

#[test]
fn every_declared_field_is_read_as_a_value_or_kept_as_text_and_none_is_both() {
    // Mutation: a field added to a namespace is in neither list, so an expression in it is read as
    // the text of one by a rule that reads it, and nothing says so.
    let kinds = declared().unwrap();
    for namespace in HELD {
        let read = READ.iter().find(|(n, _)| *n == namespace).unwrap().1;
        let text = TEXT.iter().find(|(n, _)| *n == namespace).unwrap().1;
        let kind = kinds.get(namespace).unwrap();
        let mut named: Vec<&str> = read.iter().chain(text).copied().collect();
        named.sort_unstable();
        let mut declared: Vec<&str> = kind.fields.iter().map(|f| f.name.as_str()).collect();
        declared.sort_unstable();
        assert_eq!(
            named, declared,
            "{namespace}: read and text together are what it declares, each once"
        );
    }
}

#[test]
fn the_control_a_field_missing_from_the_lists_fails_the_comparison() {
    // THE CONTROL: the comparison above is not one that every list passes.
    let kinds = declared().unwrap();
    let kind = kinds.get("ticket_state").unwrap();
    let mut declared: Vec<&str> = kind.fields.iter().map(|f| f.name.as_str()).collect();
    declared.sort_unstable();
    let mut named: Vec<&str> = READ[0].1.iter().chain(TEXT[0].1).copied().collect();
    named.pop();
    named.sort_unstable();
    assert_ne!(named, declared);
}
