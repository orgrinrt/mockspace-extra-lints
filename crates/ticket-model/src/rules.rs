//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The rules a schema cannot say, held here and nowhere else.
//!
//! The makers refuse by them before they write, and the lint finds the rows that break them after, so
//! a hand edit or a merge is held to what the tool is. A rule is a function of the rows read; none of
//! them touches a file.

use std::collections::{BTreeMap, BTreeSet};

use crate::gives::gives;
use crate::model::{Fields, Kind, Move, Store, Ticket};

mod new;
pub use new::{NewRequest, NewTicket, new_ticket, slugify, ticket_id};

/// A row that breaks a rule, addressed by the row and said in a sentence. A finding of the registry
/// carries the place of the row it is about, the file and the line, and its sentence names the row;
/// a finding of a rule here carries no place, and is said after its row.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Finding {
    pub row:     String,
    pub message: String,
    pub place:   Option<mockspace_registry::Place>,
}

impl std::fmt::Display for Finding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.place {
            Some(p) => write!(f, "{p}: {}", self.message),
            None => write!(f, "`{}`: {}", self.row, self.message),
        }
    }
}

/// The open tickets whose `needs` names `ticket`: what closing it unsatisfied would leave waiting on
/// nothing. A gate's hold is not among them, since it is an edge only while the gate is open, and
/// closing the gate ends it rather than leaving it unmet.
fn open_dependents<'a>(store: &'a Store, ticket: &'a str) -> Vec<&'a Ticket> {
    store
        .dependents(ticket)
        .filter(|d| d.many("needs").iter().any(|n| n == ticket))
        .filter(|d| store.state_of(&d.id).is_some_and(|s| !s.closed))
        .collect()
}

/// The tickets in `needs` that do not yet meet the edge, each with the state it is in.
fn unmet<'a>(store: &'a Store, needs: &'a [String]) -> Vec<String> {
    needs
        .iter()
        .filter(|n| !store.state_of(n).is_some_and(|s| s.satisfies))
        .map(|n| {
            match store.now_of(n) {
                Some(m) => format!("`{n}` (in `{}`)", m.to),
                None => format!("`{n}` (which does not exist)"),
            }
        })
        .collect()
}

/// The fields a kind requires before a ticket is held in `to`, each filled: the first that is not,
/// said in a sentence. `entry` asks it of a ticket being added or moved and `check_store` of one
/// committed, so the refusal and the finding are the one sentence.
fn required(kind: &Kind, fields: &Fields, to: &str) -> Result<(), String> {
    for need in &kind.requires {
        // `field` is filled when it holds a value; `field:ns` when it holds a link to a row of `ns`
        // (`related:subject` wants a `subject::<slug>` among the related rows).
        let (field, ns) = need
            .split_once(':')
            .map_or((need.as_str(), None), |(f, n)| (f, Some(n)));
        let filled = fields.get(field).is_some_and(|v| {
            match ns {
                None => v.iter().any(|s| !s.is_empty()),
                Some(ns) => {
                    v.iter().any(|s| {
                        s.strip_prefix(ns)
                            .is_some_and(|r| r.starts_with("::") && r.len() > 2)
                    })
                },
            }
        });
        if !filled {
            let what = ns.map_or_else(
                || format!("`{field}`"),
                |n| format!("a `{n}` link in `{field}`"),
            );
            return Err(format!(
                "a `{}` ticket needs its {what} filled before it is held in `{to}`",
                kind.id
            ));
        }
    }
    Ok(())
}

/// What entering `to` asks of a ticket of `kind` with these `fields` and `needs` and this `holder`:
/// the same for a ticket being added and one being moved.
///
/// # Errors
///
/// A sentence naming the rule that refuses it.
pub fn entry(
    store: &Store,
    kind: &Kind,
    fields: &Fields,
    needs: &[String],
    to: &str,
    holder: &str,
) -> Result<(), String> {
    let Some(state) = store.states.get(to) else {
        // the callers ran the registry's check of the move first, which refuses a state that is no row
        return Err(format!("`{to}` was let through with no state row"));
    };
    if !kind.states.iter().any(|s| s == to) {
        return Err(format!(
            "a `{}` ticket may be in {}, and `{to}` is not among them",
            kind.id,
            kind.states
                .iter()
                .map(|s| format!("`{s}`"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if state.needs_holder {
        if holder.is_empty() {
            return Err(format!("`{to}` needs a holder, and none is given"));
        }
        required(kind, fields, to)?;
    }
    if state.needs_met {
        let open = unmet(store, needs);
        if !open.is_empty() {
            return Err(format!(
                "`{to}` waits on {}, which has not met the need",
                open.join(", ")
            ));
        }
    }
    Ok(())
}

/// Whether the move `m` may be made: its ticket to its state, held by its holder, with the answer and
/// the picks it gives.
///
/// # Errors
///
/// A sentence naming the rule that refuses it.
pub fn check_move(store: &Store, m: &Move) -> Result<(), String> {
    let (ticket, to, holder) = (m.ticket.as_str(), m.to.as_str(), m.holder.as_str());
    refused_on(store, ticket)?;
    // a move the store holds already was checked as it was read; a new one is checked as written
    if !store.moves.iter().any(|held| held.id == m.id) {
        let (path, text) = moved_text(store, m);
        crate::schema::refuse(store, &path, &text)?;
    }
    // the registry's check above refused a ticket or a kind that is no row, so these find theirs
    let (Some(t), Some(kind)) = (
        store.tickets.get(ticket),
        store
            .tickets
            .get(ticket)
            .and_then(|t| store.kinds.get(t.one("kind"))),
    ) else {
        return Err(format!(
            "`{ticket}` was let through with no ticket row or kind row"
        ));
    };
    // FIXME(ticket_model_states_the_order_a_ticket_s_moves_keep): no design states the order of a ticket's moves; that a move earlier
    // than the newest is refused and one of the same second is not is stated nowhere but in this code.
    if let Some(newest) = store.now_of(ticket)
        && m.at < newest.at
    {
        return Err(format!(
            "a move of `{ticket}` at {} is earlier than its newest, at {}",
            m.at, newest.at
        ));
    }
    entry(store, kind, &t.fields, &store.needs_of(ticket), to, holder)?;
    gives(
        t,
        kind,
        store.states.get(to).is_some_and(|s| s.satisfies),
        m,
    )?;
    crate::gives::fit_the_choice(t, m)?;
    if store
        .states
        .get(to)
        .is_some_and(|s| s.closed && !s.satisfies)
    {
        let open = open_dependents(store, ticket);
        if !open.is_empty() {
            let names: Vec<String> = open.iter().map(|d| format!("`{}`", d.id)).collect();
            return Err(format!(
                "`{ticket}` cannot go to `{to}` while {} still need it",
                names.join(", ")
            ));
        }
    }
    Ok(())
}

/// A cycle in the edges `field` names, as the ids round it, or nothing. The `needs` edges are read
/// with the gates holding each ticket back, so two gates each holding the other's kind go round.
fn cycle(store: &Store, field: &str) -> Option<Vec<String>> {
    let edges: BTreeMap<&str, Vec<String>> = store
        .tickets
        .values()
        .map(|t| {
            let to = if field == "needs" { store.needs_of(&t.id) } else { t.many(field).to_vec() };
            (t.id.as_str(), to)
        })
        .collect();
    let mut done: BTreeSet<&str> = BTreeSet::new();
    for start in edges.keys() {
        let mut path: Vec<&str> = vec![start];
        let mut next: Vec<usize> = vec![0];
        let mut on: BTreeSet<&str> = BTreeSet::from([*start]);
        while let Some(&top) = path.last() {
            let i = next.last().copied().unwrap_or(0);
            let children = edges.get(top).map_or(&[][..], Vec::as_slice);
            if let Some(child) = children.get(i).map(String::as_str) {
                if let Some(n) = next.last_mut() {
                    *n += 1;
                }
                if on.contains(child) {
                    let at = path.iter().position(|p| *p == child).unwrap_or(0);
                    let mut ring: Vec<String> =
                        path[at ..].iter().map(|s| (*s).to_string()).collect();
                    ring.push(child.to_string());
                    return Some(ring);
                }
                if edges.contains_key(child) && !done.contains(child) {
                    path.push(child);
                    next.push(0);
                    on.insert(child);
                }
            } else {
                done.insert(top);
                on.remove(top);
                path.pop();
                next.pop();
            }
        }
    }
    None
}

/// The sentence for a branch another ticket holds already.
pub fn branch_taken(branch: &str, holder: &str) -> String {
    format!("`branch` names `{branch}`, which ticket `{holder}` holds already")
}

/// Whether two tickets are of one set: both hold the same non-empty `set`, the name a set of jobs
/// given to one party shares on its one branch.
pub fn same_set(a: &Ticket, b: &Ticket) -> bool {
    !a.one("set").is_empty() && a.one("set") == b.one("set")
}

/// The first ticket other than `except` that holds the branch `branch` and is not of the set `set`.
/// A branch names one job, or one set of jobs, so a second ticket linked to it outside the set would be
/// the same job twice.
pub fn branch_holder<'a>(
    store: &'a Store,
    branch: &'a str,
    except: &str,
    set: &str,
) -> Option<&'a Ticket> {
    store
        .with_branch(branch)
        .find(|t| t.id != except && (set.is_empty() || t.one("set") != set))
}

/// Whether the `branch` a ticket holds in `store` may stand: no other ticket outside its set holds it. A branch
/// names one job, so a second ticket linked to it would be the same job twice. The store is the one
/// with the edit already applied.
///
/// # Errors
///
/// A sentence naming the ticket that holds the branch.
pub fn check_branch(store: &Store, ticket: &str) -> Result<(), String> {
    let Some(t) = store.tickets.get(ticket) else {
        return Err(format!("`{ticket}` is no ticket"));
    };
    match branch_holder(store, t.one("branch"), ticket, t.one("set")) {
        Some(other) => Err(branch_taken(t.one("branch"), &other.id)),
        None => Ok(()),
    }
}

/// Every rule the committed rows break, in a stable order.
pub fn check_store(store: &Store) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut say = |row: String, message: String| {
        out.push(Finding {
            row,
            message,
            place: None,
        })
    };
    for t in store.tickets.values() {
        let row = format!("ticket::{}", t.id);
        // a branch two tickets hold is said once on each ticket after the first, naming the one before it
        if let Some(before) = store
            .with_branch(t.one("branch"))
            .take_while(|o| o.id != t.id)
            .filter(|o| !same_set(o, t))
            .last()
        {
            say(row.clone(), branch_taken(t.one("branch"), &before.id));
        }
        for field in ["needs", "part_of"] {
            if t.many(field).contains(&t.id) {
                say(row.clone(), format!("`{field}` names the ticket itself"));
            }
        }
        if let Err(bad) = crate::contracts::check_fields(&t.fields) {
            say(row.clone(), bad);
        }
        if let Err(bad) = crate::options::check(t.many(crate::options::FIELD)) {
            say(row.clone(), bad);
        }
        if let Err(bad) =
            crate::choice::check(t.many(crate::choice::FIELD), t.many(crate::options::FIELD))
        {
            say(row.clone(), bad);
        }
        match store.now_of(&t.id) {
            None => {
                say(
                    row.clone(),
                    "it has no move, so it has no state".to_string(),
                )
            },
            Some(m) => {
                let holder = m.holder.as_str();
                if let (Some(kind), Some(state)) =
                    (store.kinds.get(t.one("kind")), store.states.get(&m.to))
                {
                    if !kind.states.contains(&m.to) {
                        say(
                            row.clone(),
                            format!("it is in `{}`, which its kind does not list", m.to),
                        );
                    }
                    if state.needs_holder && holder.is_empty() {
                        say(
                            row.clone(),
                            format!("it is in `{}`, which needs a holder, and has none", m.to),
                        );
                    }
                    if state.needs_holder
                        && let Err(unfilled) = required(kind, &t.fields, &m.to)
                    {
                        say(row.clone(), unfilled);
                    }
                    if state.needs_met {
                        let open = unmet(store, &store.needs_of(&t.id));
                        if !open.is_empty() {
                            say(
                                row.clone(),
                                format!(
                                    "it is in `{}` while it waits on {}",
                                    m.to,
                                    open.join(", ")
                                ),
                            );
                        }
                    }
                    if state.closed && !state.satisfies {
                        for d in open_dependents(store, &t.id) {
                            say(
                                row.clone(),
                                format!("it is in `{}` while `{}` still needs it", m.to, d.id),
                            );
                        }
                    }
                }
            },
        }
    }
    for m in &store.moves {
        let row = format!("ticket_move::{}", m.id);
        // a move naming no ticket or no state is the registry's finding, below
        let judged = store.states.get(&m.to).and_then(|state| {
            store.tickets.get(&m.ticket).and_then(|t| {
                store
                    .kinds
                    .get(t.one("kind"))
                    .map(|k| gives(t, k, state.satisfies, m))
            })
        });
        if let Some(Err(e)) = judged {
            say(row, e);
        }
    }
    for field in ["needs", "part_of"] {
        if let Some(ring) = cycle(store, field) {
            say(
                format!("ticket::{}", ring[0]),
                format!("`{field}` goes round: {}", ring.join(" -> ")),
            );
        }
    }
    // what the registry refused of the rows and every reference that points nowhere or at a withheld
    // row, a kind, a need, a parent, a held kind, a move's ticket or state, in the registry's words
    out.extend(store.refused.iter().cloned());
    out
}

/// Whether the links a ticket holds in `store` may stand: every reference the registry checks names a
/// row, `needs` and `part_of` do not name the ticket itself, and no cycle runs among those of one
/// field, the gates read as needs. The store is the one with the edit already applied.
///
/// # Errors
///
/// A sentence naming the field and the rule that refuses it.
pub fn check_links(store: &Store, ticket: &str) -> Result<(), String> {
    refused_on(store, ticket)?;
    let Some(t) = store.tickets.get(ticket) else {
        return Err(format!("`{ticket}` was let through with no ticket row"));
    };
    for field in ["needs", "part_of"] {
        if t.many(field).iter().any(|to| to == ticket) {
            return Err(format!("`{field}` names the ticket itself"));
        }
        if let Some(ring) = cycle(store, field) {
            return Err(format!("`{field}` would go round: {}", ring.join(" -> ")));
        }
    }
    crate::choice::check(t.many(crate::choice::FIELD), t.many(crate::options::FIELD))?;
    Ok(())
}

/// The file a move of `m`'s ticket is written to and its text with the move after it: the text the
/// registry checks and the text a maker writes. A move of a ticket the store does not hold goes to a
/// file of its own, so the registry says its ticket is no row.
pub fn moved_text(store: &Store, m: &Move) -> (String, String) {
    let row = crate::render::moved(m);
    let Some(t) = store.tickets.get(&m.ticket) else {
        return (format!("the move `{}`", m.id), row);
    };
    let mut text = store.text_of(&t.file).unwrap_or_default().to_string();
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(&format!("\n{row}"));
    (t.file.clone(), text)
}

/// Whether the registry withholds the ticket `id` or refuses a reference of it, as `store` holds it.
///
/// # Errors
///
/// The registry's sentence: why the ticket is withheld, or the first finding about its row.
pub fn refused_on(store: &Store, id: &str) -> Result<(), String> {
    let row = format!("ticket::{id}");
    if let Some(said) = withheld(store, id) {
        return Err(said);
    }
    match store.refused.iter().find(|f| f.row == row) {
        Some(f) => Err(f.message.clone()),
        None => Ok(()),
    }
}

/// The line saying the ticket `id` is withheld by the registry and why, where it is.
pub fn withheld(store: &Store, id: &str) -> Option<String> {
    let row = format!("ticket::{id}");
    store
        .withheld
        .get(&row)
        .map(|why| crate::model::withheld_line(&row, why))
}
