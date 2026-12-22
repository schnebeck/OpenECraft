//! Undo across sessions (roadmap 3.15, D-R4 in `docs/roadmap/decisions.md`,
//! `docs/architecture/operations.md#undo-across-sessions`): after a reopen or a takeover, the undo
//! stack of a client is rebuilt from its own steps in the history of the folder, and the writes
//! of every client from all of them, so that an undo over another client's later write is refused
//! as in the session ([`super::writes`]). [`Engine::resume`] reads the steps as [`Past`], which
//! `openecraft_core::store::journal_history::past` makes of the lines.

use std::collections::BTreeMap;

use super::txn::{ClientId, Txn};
use super::{cap, Engine};

/// Added to the number of another client of the history whose number is the session's own
/// client id, and to the session's own number for the lines of a session of it that runs now
/// (another window), so that they stay apart; the notice takes it off again.
pub const ELSEWHERE: u64 = 1 << 32;

/// Who made a step of an earlier session and when (UTC, as the journal writes it).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Who {
    pub author: String,
    pub time: String,
}

/// A step of an earlier session, in the order of the history.
#[derive(Clone, Debug, PartialEq)]
pub enum Past {
    /// A change of a client.
    Do(Txn, Who),
    /// An undo of a client that took back this many ops: one step, or steps joined into one
    /// (`History::join_last`), taken back together.
    Undo(ClientId, usize),
    /// A redo of a client that applied this many ops again.
    Redo(ClientId, usize, Who),
    /// A change no undo can cross (the project replaced, fields set whole, a sync): the steps
    /// before it stay done.
    Barrier,
}

impl Engine {
    /// Seeds the undo stack of `client` and the writes of all clients with the steps of earlier
    /// sessions, oldest first: a project just opened ([`Engine::replace`]), which holds them all.
    /// The steps undone are left out, the newest of `client` within the limit stay. The project
    /// is not changed; an undo of a step that no longer fits it is refused (`Stale`).
    pub fn resume(&mut self, client: ClientId, past: impl IntoIterator<Item = Past>) {
        let mut done: BTreeMap<ClientId, Vec<Txn>> = BTreeMap::new();
        let mut undone: BTreeMap<ClientId, Vec<Txn>> = BTreeMap::new();
        for step in past {
            match step {
                Past::Do(txn, who) => {
                    self.writers.record_by(&txn, Some(who));
                    undone.remove(&txn.client);
                    let stack = done.entry(txn.client).or_default();
                    stack.push(txn);
                    cap(stack, self.limit);
                }
                Past::Undo(by, ops) => {
                    let mut n = 0;
                    while n < ops.max(1) {
                        let Some(txn) = done.get_mut(&by).and_then(Vec::pop) else { break };
                        n += txn.ops.len();
                        self.writers.take_back(&txn);
                        undone.entry(by).or_default().push(txn);
                    }
                }
                Past::Redo(by, ops, who) => {
                    let mut n = 0;
                    while n < ops.max(1) {
                        let Some(txn) = undone.get_mut(&by).and_then(Vec::pop) else { break };
                        n += txn.ops.len();
                        self.writers.record_by(&txn, Some(who.clone()));
                        done.entry(by).or_default().push(txn);
                    }
                }
                Past::Barrier => {
                    done.clear();
                    undone.clear();
                    self.writers.clear(Some(client));
                }
            }
        }
        if let Some(stack) = done.remove(&client).filter(|s| !s.is_empty()) {
            self.undo.insert(client, stack);
        }
    }
}

#[cfg(test)]
mod tests;
