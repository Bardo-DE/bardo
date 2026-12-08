//! What each session has read that was not the person's own, by where it came from. The session
//! record keeps only that it read something untrusted (`SessionSaw`); the sheet tells the person
//! what it was.

use action_core::TaintNote;
use provenance::{Integrity, Label, SessionId, Source};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, MutexGuard};

/// The untrusted sources each session has read.
#[derive(Debug, Default)]
pub(crate) struct Taint {
    read: Mutex<BTreeMap<SessionId, BTreeSet<Source>>>,
}

impl Taint {
    fn locked(&self) -> MutexGuard<'_, BTreeMap<SessionId, BTreeSet<Source>>> {
        self.read
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Takes `label` into what `session` has read: an untrusted one adds its sources.
    pub(crate) fn absorb(&self, session: &SessionId, label: &Label) {
        if label.integrity == Integrity::Untrusted {
            self.locked()
                .entry(session.clone())
                .or_default()
                .extend(label.sources.iter().cloned());
        }
    }

    /// What the sheet says `session` has read; clean for none, and for the person's own acts.
    pub(crate) fn note_of(&self, session: Option<&SessionId>) -> TaintNote {
        let sources = session
            .and_then(|s| self.locked().get(s).cloned())
            .unwrap_or_default();
        if sources.is_empty() {
            TaintNote::Clean
        } else {
            TaintNote::ReadUntrusted(sources)
        }
    }

    /// Forgets `session`, which has ended.
    pub(crate) fn forget(&self, session: &SessionId) {
        self.locked().remove(session);
    }
}
