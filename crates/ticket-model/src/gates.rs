//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A gate's hold read as edges: every ticket an open gate holds back needs that gate, wherever a
//! `needs` edge is read. The edge is derived from the gate's `holds_back` each time it is asked and
//! written on no ticket, so the hold is stated once, on the gate.

use std::collections::BTreeSet;

use crate::model::{Store, Ticket};

impl Store {
    /// The open gates that hold back a ticket `id` of the kind `kind`, in id order.
    ///
    /// A gate is an open ticket other than `id` whose `holds_back` names `kind`. It holds back what has
    /// not started: a ticket in a state that needs its needs met or closes it is spared. It never holds
    /// back what it needs, directly or through a need of a need, since that is the work that closes it.
    /// `kind` is given apart from the id so that a ticket not yet added is asked the same as one that is.
    pub fn gates_for<'a>(&'a self, id: &str, kind: &str) -> Vec<&'a str> {
        self.tickets
            .values()
            .filter(|g| self.holds(g, id, kind))
            .map(|g| g.id.as_str())
            .collect()
    }

    /// Whether `gate` holds back the ticket `id` of the kind `kind`: the one statement of a hold, which
    /// `gates_for` and `dependents` both ask.
    pub(crate) fn holds(&self, gate: &Ticket, id: &str, kind: &str) -> bool {
        gate.id != id
            && gate.many("holds_back").iter().any(|k| k == kind)
            && !self.state_of(&gate.id).is_some_and(|st| st.closed)
            && !self.started(id)
            && !self.written_needs_reach(&gate.id, id)
    }

    /// Whether the ticket `id` stands in a state that needs its needs met or closes it: work begun or
    /// ended, which a gate no longer holds back. A ticket not yet added has begun nothing.
    fn started(&self, id: &str) -> bool {
        self.state_of(id)
            .is_some_and(|st| st.closed || st.needs_met)
    }

    /// The open gates holding the ticket `id` back.
    pub fn gates_of(&self, id: &str) -> Vec<&str> {
        match self.tickets.get(id) {
            Some(t) => self.gates_for(id, t.one("kind")),
            None => Vec::new(),
        }
    }

    /// What the ticket `id` needs: the tickets its `needs` names, then the open gates holding it back,
    /// each once.
    pub fn needs_of(&self, id: &str) -> Vec<String> {
        let mut out: Vec<String> = self
            .tickets
            .get(id)
            .map(|t| t.many("needs").to_vec())
            .unwrap_or_default();
        for g in self.gates_of(id) {
            if !out.iter().any(|n| n == g) {
                out.push(g.to_string());
            }
        }
        out
    }

    /// Whether the `needs` written from `from`, followed through each need's own, reach `to`. Only the
    /// written edges, since the derived ones are what this decides.
    fn written_needs_reach(&self, from: &str, to: &str) -> bool {
        let mut seen = BTreeSet::new();
        let mut todo = vec![from];
        while let Some(at) = todo.pop() {
            let Some(t) = self.tickets.get(at) else { continue };
            for n in t.many("needs") {
                if n == to {
                    return true;
                }
                if seen.insert(n.as_str()) {
                    todo.push(n);
                }
            }
        }
        false
    }
}
