//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! What a write leaves alone: every row the registry holds, as it held it before, but for the
//! fields a write was asked to set and the move it appends.
//!
//! A ticket's file is edited as text, so a line the edit takes for the row's own can sit in another
//! field of the row or in another row of the file. The registry's reading of the file after the
//! write is held against its reading before, so such an edit is refused whether or not the fields
//! asked for read as asked.

use std::collections::{BTreeMap, BTreeSet};

use ticket_model::model::{Fields, Move, Store, Ticket};

/// The rows of a store as they were read, kept to be held against the store after a write.
pub struct Held {
    tickets:  BTreeMap<String, Ticket>,
    moves:    Vec<Move>,
    withheld: BTreeSet<String>,
}

impl Held {
    /// What `store` holds now.
    pub fn of(store: &Store) -> Self {
        Held {
            tickets:  store.tickets.clone(),
            moves:    store.moves.clone(),
            withheld: store.withheld.keys().cloned().collect(),
        }
    }

    /// Whether `after` holds what was held, but for the fields of `ticket` named in `links` and the
    /// move `moved`, the one a write appended, if it appended one.
    ///
    /// # Errors
    ///
    /// A sentence naming the first row or field that the write changes, withholds or loses, and the
    /// write it refuses.
    pub fn kept_by(
        &self,
        after: &Store,
        ticket: &str,
        links: &Fields,
        moved: &str,
    ) -> Result<(), String> {
        let said = |what: String| {
            format!(
                "the edit would change {what}, which it was not asked to touch, so nothing is written"
            )
        };
        if let Some(name) = after.withheld.keys().find(|n| !self.withheld.contains(*n)) {
            return Err(said(format!("`{name}`, which the registry would withhold")));
        }
        if let Some(name) = self
            .withheld
            .iter()
            .find(|n| !after.withheld.contains_key(*n))
        {
            return Err(said(format!("`{name}`, which the registry withholds")));
        }
        if let Some(id) = after
            .tickets
            .keys()
            .find(|id| !self.tickets.contains_key(*id))
        {
            return Err(said(format!("the rows, with a row for `{id}` added")));
        }
        for (id, was) in &self.tickets {
            let Some(now) = after.tickets.get(id) else {
                return Err(said(format!("the row of `{id}`, which would be gone")));
            };
            let own = id == ticket;
            let mut keys: BTreeSet<&String> = was.fields.keys().chain(now.fields.keys()).collect();
            if own {
                keys.retain(|k| !links.contains_key(*k));
            }
            if let Some(key) = keys
                .into_iter()
                .find(|k| was.fields.get(*k) != now.fields.get(*k))
            {
                return Err(said(format!("the `{key}` of `{id}`")));
            }
            if was.file != now.file {
                return Err(said(format!("the file of `{id}`")));
            }
        }
        let moves: Vec<&Move> = after.moves.iter().filter(|m| m.id != moved).collect();
        if moves.len() != self.moves.len()
            || moves.iter().zip(&self.moves).any(|(now, was)| *now != was)
        {
            return Err(said("the moves of the registry".to_string()));
        }
        Ok(())
    }
}
