//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! Adding a ticket: the id made from its title, and the rules a new ticket is refused by before
//! anything is written.

use mockspace_registry::is_valid_slug;

use super::{branch_holder, branch_taken, entry};
use crate::model::{Fields, Move, Store};

/// The longest id made from a title; a longer title is cut at a word.
const MAX_ID: usize = 60;

/// A slug from words: lowercase, anything else an underscore, runs of them one, cut at a word.
pub fn slugify(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    let mut out = out.trim_matches('_').to_string();
    if out.len() > MAX_ID {
        out.truncate(MAX_ID);
        if let Some(cut) = out.rfind('_') {
            out.truncate(cut);
        }
    }
    if !out.starts_with(|c: char| c.is_ascii_lowercase()) {
        out.insert_str(0, "t_");
    }
    out
}

/// What adding a ticket is asked for. The caller makes the first move's id, since the clock and the
/// nonce it is made of are not this crate's.
#[derive(Debug, Clone, Default)]
pub struct NewRequest {
    pub title:   String,
    pub id:      Option<String>,
    pub kind:    String,
    pub state:   Option<String>,
    pub holder:  String,
    pub by:      String,
    pub at:      String,
    pub move_id: String,
    pub why:     String,
    pub fields:  Fields,
    /// The file the ticket is to be written to, which a finding about it names; empty names it as
    /// the ticket being added.
    pub file:    String,
}

/// A ticket a request made: its id, its fields with the title and the kind among them, its first
/// move, and the text of its two rows, which is what the registry checked and what is written.
#[derive(Debug, Clone, PartialEq)]
pub struct NewTicket {
    pub id:     String,
    pub fields: Fields,
    pub first:  Move,
    pub text:   String,
}

/// The id a request makes: the one it names, or a slug of its title.
pub fn ticket_id(r: &NewRequest) -> String {
    r.id.clone().unwrap_or_else(|| slugify(&r.title))
}

/// The ticket a request makes, or the sentence that refuses it: the id is a slug no ticket holds, the
/// registry takes the rows as they are written, every field of its declared type and every reference
/// naming a row, the branch is no other ticket's, and `entry` accepts the first state. Nothing is
/// written.
///
/// # Errors
///
/// A sentence naming the rule that refuses it.
pub fn new_ticket(store: &Store, r: &NewRequest) -> Result<NewTicket, String> {
    if r.title.trim().is_empty() {
        return Err("a ticket needs a title".to_string());
    }
    let id = ticket_id(r);
    if !is_valid_slug(&id) {
        return Err(format!(
            "`{id}` is not a slug: lowercase letters, digits and underscores, starting with a letter"
        ));
    }
    if store.tickets.contains_key(&id) {
        return Err(format!(
            "`{id}` is a ticket already; name another with `--id`"
        ));
    }
    let mut asked = r.fields.clone();
    asked.insert("title".to_string(), vec![r.title.clone()]);
    asked.insert("kind".to_string(), vec![r.kind.clone()]);
    let file = if r.file.is_empty() { format!("the ticket `{id}`") } else { r.file.clone() };
    let ticket = crate::render::ticket(&id, &asked);
    // the kind, a field's type, the needs, the parent and the held kinds, by the registry's check of
    // the row as it is written
    let Some(kind) = store.kinds.get(&r.kind) else {
        crate::schema::refuse(store, &file, &ticket)?;
        return Err(format!("`{}` was let through with no kind row", r.kind));
    };
    let to = r.state.clone().unwrap_or_else(|| kind.initial.clone());
    let first = Move {
        id: r.move_id.clone(),
        ticket: id.clone(),
        to,
        by: r.by.clone(),
        at: r.at.clone(),
        holder: r.holder.clone(),
        why: r.why.clone(),
        answer: String::new(),
        picks: Vec::new(),
    };
    // the ticket and its first move, the move's state among what the check names
    let text = format!("{ticket}\n{}", crate::render::moved(&first));
    let after = crate::schema::refuse_into(store, &file, &text)?;
    // what the registry read back from the text is what is written: an integer as its number, an
    // empty member left out, an expression as the registry spells it; the rules below judge the
    // request as it was asked, so a value left out of the text is still refused where it was
    let Some(written) = after.tickets.get(&id) else {
        return Err(format!(
            "`{id}` was let through and is not in the store it was written to"
        ));
    };
    let written = written.fields.clone();
    let fields = asked;
    crate::contracts::check_fields(&fields)?;
    crate::choice::check(
        fields.get(crate::choice::FIELD).map_or(&[], Vec::as_slice),
        fields.get(crate::options::FIELD).map_or(&[], Vec::as_slice),
    )?;
    let in_set = fields
        .get("set")
        .and_then(|s| s.first())
        .map_or("", String::as_str);
    if let Some(other) = fields
        .get("branch")
        .and_then(|b| b.first())
        .and_then(|b| branch_holder(store, b, &id, in_set))
    {
        return Err(branch_taken(&fields["branch"][0], &other.id));
    }
    // a new ticket needs what it names and the open gates that hold its kind back
    let mut needs = fields.get("needs").cloned().unwrap_or_default();
    for g in store.gates_for(&id, &r.kind) {
        if !needs.iter().any(|n| n == g) {
            needs.push(g.to_string());
        }
    }
    entry(store, kind, &fields, &needs, &first.to, &r.holder)?;
    Ok(NewTicket {
        id,
        fields: written,
        first,
        text,
    })
}
