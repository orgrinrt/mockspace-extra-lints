//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A scratch registry for the lists over the tickets: two states, one open and one closed, and a task
//! kind that is either.

use mockspace_extra_ticket_model::Store;

const VOCABULARY: &str = r#"
[[ticket_state]]
id = "backlog"
column = 1
title = "backlog"
what = "backlog."
needs_holder = false
needs_met = false
closed = false
satisfies = false

[[ticket_state]]
id = "done"
column = 2
closed = true
satisfies = true
title = "done"
what = "done."
needs_holder = false
needs_met = false

[[ticket_kind]]
id = "task"
states = ["backlog", "done"]
initial = "backlog"
title = "task"
what = "task."
"#;

/// One ticket: its id, the lines of its row, and whether it is closed.
pub struct Row<'a> {
    pub id:     &'a str,
    pub lines:  &'a str,
    pub closed: bool,
}

pub fn open<'a>(id: &'a str, lines: &'a str) -> Row<'a> {
    Row {
        id,
        lines,
        closed: false,
    }
}

/// A `title` line for a row whose lines write none, since every ticket holds one.
pub fn title_unless_written(id: &str, lines: &str) -> String {
    if lines.contains("title =") {
        String::new()
    } else {
        format!("title = \"{id}\"\n")
    }
}

fn text(r: &Row<'_>) -> String {
    let to = if r.closed { "done" } else { "backlog" };
    format!(
        "[[ticket]]\nid = \"{id}\"\n{title}kind = \"task\"\n{lines}\n\n[[ticket_move]]\nid = \"m_{id}\"\nticket = \"{id}\"\nto = \"{to}\"\nby = \"coord\"\nat = \"2026-11-02T10:00:00Z\"\n",
        id = r.id,
        lines = r.lines,
        title = title_unless_written(r.id, r.lines),
    )
}

pub fn store(rows: &[Row<'_>]) -> Store {
    let texts: Vec<(String, String)> = rows
        .iter()
        .map(|r| (format!("items/{}.toml", r.id), text(r)))
        .chain([("vocabulary.toml".to_string(), VOCABULARY.to_string())])
        .collect();
    Store::from_texts(texts.iter().map(|(p, s)| (p.as_str(), s.as_str()))).unwrap()
}
