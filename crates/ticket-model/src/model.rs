//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The rows of the four ticket namespaces, read by the registry from the texts of its files.
//!
//! Read from the files' texts, because a maker has to see what it wrote a moment ago, the lint has
//! to see the same rows the maker refused by, and a page that shows the board has the texts it fetched and no disk.
//! The registry is the one reader of a row, so none of them can disagree about what a ticket is.

use std::collections::BTreeMap;

use crate::rules::Finding;

/// A row's fields, every value a list: a scalar is a list of one, an absent field is an empty list.
pub type Fields = BTreeMap<String, Vec<String>>;

fn first<'a>(f: &'a Fields, field: &str) -> &'a str {
    f.get(field)
        .and_then(|v| v.first())
        .map_or("", String::as_str)
}

fn every<'a>(f: &'a Fields, field: &str) -> &'a [String] {
    f.get(field).map_or(&[], Vec::as_slice)
}

/// A column of the board.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    pub id:           String,
    pub column:       i64,
    pub needs_holder: bool,
    pub needs_met:    bool,
    pub closed:       bool,
    pub satisfies:    bool,
    pub fields:       Fields,
}

impl State {
    /// The first value of a field of the row, or empty.
    pub fn one(&self, field: &str) -> &str {
        first(&self.fields, field)
    }
}

/// A kind of ticket and what it is held to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kind {
    pub id:           String,
    pub states:       Vec<String>,
    pub initial:      String,
    pub requires:     Vec<String>,
    /// The move fields of which a move to a state that satisfies carries at least one; none asks
    /// nothing of such a move.
    pub satisfied_by: Vec<String>,
    pub fields:       Fields,
}

impl Kind {
    /// The first value of a field of the row, or empty.
    pub fn one(&self, field: &str) -> &str {
        first(&self.fields, field)
    }
}

/// A ticket, and the file its row sits in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ticket {
    pub id:     String,
    pub fields: Fields,
    pub file:   String,
}

impl Ticket {
    /// The first value of a field, or empty.
    pub fn one(&self, field: &str) -> &str {
        first(&self.fields, field)
    }

    /// Whether the question it puts may be answered with several options: its `choice` is `many`.
    pub fn takes_many(&self) -> bool {
        self.one(crate::choice::FIELD) == crate::choice::MANY
    }

    /// Every value of a field.
    pub fn many(&self, field: &str) -> &[String] {
        every(&self.fields, field)
    }

    /// The ticket's rank as a whole number, or nothing where it holds none or holds something else.
    pub fn rank(&self) -> Option<i64> {
        parse_rank(self.one("rank"))
    }
}

/// A rank read as the whole number it is written as, the one reading the board and the makers share.
pub fn parse_rank(text: &str) -> Option<i64> {
    text.parse().ok()
}

/// One change of state and holder.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Move {
    pub id:     String,
    pub ticket: String,
    pub to:     String,
    pub by:     String,
    pub at:     String,
    /// Empty when nobody holds the ticket from this move.
    pub holder: String,
    pub why:    String,
    /// The words a question was answered with, empty where none were given.
    pub answer: String,
    /// The options chosen, in the order they were chosen.
    pub picks:  Vec<String>,
}

impl Move {
    /// Whether the move gives the move field `field`: `answer` its words, `picks` at least one.
    pub fn gives(&self, field: &str) -> bool {
        match field {
            "answer" => !self.answer.is_empty(),
            "picks" => self.picks.iter().any(|p| !p.is_empty()),
            _ => false,
        }
    }
}

/// Every ticket row the registry holds, and what it refused of them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Store {
    pub states:   BTreeMap<String, State>,
    pub kinds:    BTreeMap<String, Kind>,
    pub tickets:  BTreeMap<String, Ticket>,
    /// Oldest first, by `at`, and in the order read where two share a second.
    pub moves:    Vec<Move>,
    /// Every finding of the registry about a row of the four namespaces: a refusal of the row, a
    /// reference of it that points nowhere, and a reference to a row the registry withheld.
    pub refused:  Vec<Finding>,
    /// Each row the registry withheld, by `namespace::id`, with the findings saying why. A withheld
    /// row is in none of the maps above.
    pub withheld: BTreeMap<String, Vec<Finding>>,
    /// The files read, each its path and its text, in the order they were handed in.
    texts:        Vec<(String, String)>,
}

fn flag(f: &Fields, name: &str) -> bool {
    first(f, name) == "true"
}

fn text(f: &Fields, name: &str) -> String {
    first(f, name).to_string()
}

/// The place of a state's column as the whole number the registry typed it as, or why it is none:
/// no default stands in for a value that does not read.
fn column_of(f: &Fields) -> Result<i64, String> {
    let written = first(f, "column");
    written
        .parse()
        .map_err(|_| format!("holds `{written}` in its `column`, which is read as a whole number"))
}

impl Store {
    /// Reads every ticket row of `files`, each a file's path and its text, wherever in the registry it
    /// sits: the files are gathered through the registry's carrier of table files against the pack's
    /// declarations and the registry is closed, and the rows of the four namespaces it holds are the
    /// store's. A row it refuses is withheld, with the registry's reason, and gives no row.
    ///
    /// # Errors
    ///
    /// When a file is no table file at all, in the registry's sentence.
    pub fn from_texts<'a>(
        files: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Result<Self, String> {
        let texts: Vec<(String, String)> = files
            .into_iter()
            .map(|(p, t)| (p.to_string(), t.to_string()))
            .collect();
        let read = crate::schema::read(texts.iter().map(|(p, t)| (p.as_str(), t.as_str())))?;
        let order: BTreeMap<&str, usize> = texts
            .iter()
            .enumerate()
            .map(|(i, (p, _))| (p.as_str(), i))
            .collect();
        let mut store = Store::default();
        let mut moves: Vec<(usize, u32, Move)> = Vec::new();
        let mut unread: Vec<Finding> = Vec::new();
        for row in read.rows {
            let f = row.fields;
            match row.namespace.as_str() {
                "ticket_state" => {
                    match column_of(&f) {
                        Ok(column) => {
                            store.states.insert(row.id.clone(), State {
                                id: row.id,
                                column,
                                needs_holder: flag(&f, "needs_holder"),
                                needs_met: flag(&f, "needs_met"),
                                closed: flag(&f, "closed"),
                                satisfies: flag(&f, "satisfies"),
                                fields: f,
                            });
                        },
                        Err(why) => {
                            let name = format!("ticket_state::{}", row.id);
                            let finding = Finding {
                                row:     name.clone(),
                                message: format!("`{name}` {why}"),
                                place:   Some(row.place.clone()),
                            };
                            unread.push(finding);
                        },
                    }
                },
                "ticket_kind" => {
                    store.kinds.insert(row.id.clone(), Kind {
                        id:           row.id,
                        states:       every(&f, "states").to_vec(),
                        initial:      text(&f, "initial"),
                        requires:     every(&f, "requires").to_vec(),
                        satisfied_by: every(&f, "satisfied_by").to_vec(),
                        fields:       f,
                    });
                },
                "ticket" => {
                    store.tickets.insert(row.id.clone(), Ticket {
                        id:     row.id,
                        fields: f,
                        file:   row.place.file().to_string(),
                    });
                },
                _ => {
                    let at = order.get(row.place.file()).copied().unwrap_or(usize::MAX);
                    moves.push((at, row.place.line(), Move {
                        ticket: text(&f, "ticket"),
                        to:     text(&f, "to"),
                        by:     text(&f, "by"),
                        at:     text(&f, "at"),
                        holder: text(&f, "holder"),
                        why:    text(&f, "why"),
                        answer: text(&f, "answer"),
                        picks:  every(&f, "picks").to_vec(),
                        id:     row.id,
                    }));
                },
            }
        }
        // by `at` alone, and where two share a second in the order they were read, the file handed in
        // first and the line higher up first, which is the order they were written; an id's nonce
        // orders nothing
        moves.sort_by(|a, b| (&a.2.at, a.0, a.1).cmp(&(&b.2.at, b.0, b.1)));
        store.moves = moves.into_iter().map(|(_, _, m)| m).collect();
        for finding in unread {
            store
                .withheld
                .entry(finding.row.clone())
                .or_default()
                .push(finding.clone());
            store.refused.push(finding);
        }
        store.refused.extend(read.findings);
        for (name, why) in read.withheld {
            store.withheld.entry(name).or_default().extend(why);
        }
        store.texts = texts;
        Ok(store)
    }

    /// The store read again with the file at `path` holding `text`, a file of the store or a new one.
    ///
    /// # Errors
    ///
    /// When a file is no table file at all, in the registry's sentence.
    pub fn with_text(&self, path: &str, text: &str) -> Result<Store, String> {
        let mut texts = self.texts.clone();
        match texts.iter_mut().find(|(p, _)| p == path) {
            Some((_, t)) => *t = text.to_string(),
            None => texts.push((path.to_string(), text.to_string())),
        }
        Store::from_texts(texts.iter().map(|(p, t)| (p.as_str(), t.as_str())))
    }

    /// The text of the file at `path` as the store read it.
    pub fn text_of(&self, path: &str) -> Option<&str> {
        self.texts
            .iter()
            .find(|(p, _)| p == path)
            .map(|(_, t)| t.as_str())
    }

    /// One line for each row the registry withheld, naming it and saying why, for a tool to print
    /// beside what it reads, so a withheld row is never left out without a word.
    pub fn withheld_lines(&self) -> Vec<String> {
        self.withheld
            .iter()
            .map(|(row, why)| withheld_line(row, why))
            .collect()
    }

    /// A ticket's moves, oldest first.
    pub fn moves_of<'a>(&'a self, ticket: &'a str) -> impl Iterator<Item = &'a Move> + 'a {
        self.moves.iter().filter(move |m| m.ticket == ticket)
    }

    /// A ticket's newest move: its state and its holder.
    pub fn now_of(&self, ticket: &str) -> Option<&Move> {
        self.moves.iter().rev().find(|m| m.ticket == ticket)
    }

    /// The state row a ticket is in now.
    pub fn state_of(&self, ticket: &str) -> Option<&State> {
        self.now_of(ticket).and_then(|m| self.states.get(&m.to))
    }

    /// The tickets whose `branch` is `branch`, in id order. An empty name is no branch, so no ticket
    /// holds it.
    pub fn with_branch<'a>(&'a self, branch: &'a str) -> impl Iterator<Item = &'a Ticket> + 'a {
        self.tickets
            .values()
            .filter(move |t| !branch.is_empty() && t.one("branch") == branch)
    }

    /// The tickets that need `ticket`, by their `needs` or as a gate holding them back: what it blocks,
    /// asked and not written.
    pub fn dependents<'a>(&'a self, ticket: &'a str) -> impl Iterator<Item = &'a Ticket> + 'a {
        let gate = self.tickets.get(ticket);
        self.tickets.values().filter(move |t| {
            t.many("needs").iter().any(|n| n == ticket)
                || gate.is_some_and(|g| self.holds(g, &t.id, t.one("kind")))
        })
    }
}

/// The line saying the row `row` is withheld by the registry, with the findings saying why.
pub fn withheld_line(row: &str, why: &[Finding]) -> String {
    let why: Vec<&str> = why.iter().map(|f| f.message.as_str()).collect();
    format!("`{row}` is withheld by the registry: {}", why.join("; "))
}

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
