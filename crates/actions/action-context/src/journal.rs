//! The router's undo journal: who did what, newest last, and what "undo all" would undo. The
//! app's own stack stays the truth for Cmd+Z; the journal follows it through `UndoChanged`.

use action_core::{UndoEntry, UndoScope, UndoState};
use action_vocab::{ActionRef, LabelText, Seconds, UndoId, UndoToken};
use provenance::{Actor, SessionId, UnixSeconds};

/// The journal.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UndoJournal {
    entries: Vec<UndoEntry>,
}

impl UndoJournal {
    /// An empty journal.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Records a change that can be undone, and returns its row.
    #[expect(
        clippy::too_many_arguments,
        reason = "a journal row is these fields, each given by the caller"
    )]
    pub fn record(
        &mut self,
        at: UnixSeconds,
        actor: Actor,
        action: ActionRef,
        said: LabelText,
        token: UndoToken,
        session: Option<SessionId>,
    ) -> UndoId {
        let id = UndoId(self.entries.last().map_or(1, |e| e.id.0 + 1));
        self.entries.push(UndoEntry {
            id,
            at,
            actor,
            action,
            said,
            token,
            session,
            state: UndoState::Available,
        });
        id
    }

    /// One row.
    #[must_use]
    pub fn get(&self, id: UndoId) -> Option<&UndoEntry> {
        self.entries.iter().find(|e| e.id == id)
    }

    /// Every row, oldest first.
    #[must_use]
    pub fn entries(&self) -> &[UndoEntry] {
        &self.entries
    }

    /// Sets a row's state (after an undo, or the app's `UndoChanged`). Returns whether the row
    /// exists.
    pub fn mark(&mut self, id: UndoId, state: UndoState) -> bool {
        self.entries
            .iter_mut()
            .find(|e| e.id == id)
            .map(|e| e.state = state)
            .is_some()
    }

    /// The rows an undo of `scope` would undo, newest first, only those still available.
    #[must_use]
    pub fn plan_undo(&self, scope: &UndoScope) -> Vec<UndoId> {
        let UndoScope::Entry(id) = scope;
        self.entries
            .iter()
            .rev()
            .filter(|e| e.state == UndoState::Available && e.id == *id)
            .map(|e| e.id)
            .collect()
    }

    /// Expires the available rows older than `keep` (`action_core::UNDO_KEEP`).
    pub fn expire(&mut self, now: UnixSeconds, keep: Seconds) {
        for e in self
            .entries
            .iter_mut()
            .filter(|e| e.state == UndoState::Available)
        {
            if now.0 - e.at.0 > i64::from(keep.0) {
                e.state = UndoState::Expired;
            }
        }
    }
}
