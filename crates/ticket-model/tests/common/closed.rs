//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A closed ticket of the scratch registry, for the binaries that write one.

use crate::common::Row;

pub fn closed<'a>(id: &'a str, lines: &'a str) -> Row<'a> {
    Row {
        id,
        lines,
        closed: true,
    }
}
