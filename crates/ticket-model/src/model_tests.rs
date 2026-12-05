//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! What the model reads of a typed value no default stands in for.

use super::{Fields, column_of};

fn column(text: &str) -> Fields {
    Fields::from([("column".to_string(), vec![text.to_string()])])
}

#[test]
fn a_column_is_the_whole_number_it_reads_as_and_never_a_default_for_one_that_does_not() {
    // Mutation: a column that does not read is place 0.
    assert_eq!(column_of(&column("-3")), Ok(-3));
    assert_eq!(column_of(&column("12")), Ok(12));
    for bad in ["{{ 1 }}", "left", "1.5", ""] {
        let said = column_of(&column(bad)).unwrap_err();
        assert!(said.contains(&format!("`{bad}`")), "{bad}: {said}");
    }
    assert!(column_of(&Fields::new()).is_err(), "no column is no place");
}
