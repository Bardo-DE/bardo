//! The terminal's standing grants. A terminal cannot tell the person from an agent typing in
//! it, so every act that is not a read asks; the one way to skip the ask is the person's own
//! answer on the sheet, "Allow from the terminal: this action, until logout". The grants live in
//! [`TerminalGrants`] and end with the terminal's sessions (`end_terminal_sessions`). There is no
//! flag, option or environment variable that grants one.

use crate::router::Router;
use crate::seams::Seams;
use action_context::session::{SessionEvent, session_step};
use action_context::who::Who;
use action_core::Breaker;
use action_gate::prepared::Prepared;
use action_vocab::{ActionRef, CallerRole};
use permission_policy::TerminalGrant;
use provenance::{Actor, SpaceScope};
use std::collections::BTreeSet;
use std::sync::{Mutex, MutexGuard};

/// The actions the person let the terminal run without asking, until logout.
#[derive(Debug, Default)]
pub(crate) struct TerminalGrants {
    granted: Mutex<BTreeSet<ActionRef>>,
}

impl TerminalGrants {
    fn locked(&self) -> MutexGuard<'_, BTreeSet<ActionRef>> {
        self.granted
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Whether the terminal holds a grant for `action`; only a call made from the terminal can.
    pub(crate) fn held(&self, who: &Who, action: &ActionRef) -> TerminalGrant {
        if who.actor == Actor::Cli {
            action_gate::terminal::held(&self.locked(), action)
        } else {
            TerminalGrant::NotGranted
        }
    }

    fn give(&self, action: ActionRef) {
        self.locked().insert(action);
    }

    fn revoke(&self, action: &ActionRef) -> bool {
        self.locked().remove(action)
    }

    fn all(&self) -> Vec<ActionRef> {
        self.locked().iter().cloned().collect()
    }

    fn clear(&self) {
        self.locked().clear();
    }
}

impl<S: Seams> Router<S> {
    /// The person answered "allow from the terminal": the terminal now holds the grant. Ignored
    /// for any call that did not come from the terminal.
    pub(crate) fn record_terminal_grant(&self, p: &Prepared) {
        if p.who.actor != Actor::Cli {
            return;
        }
        self.terminal.give(p.request.action.clone());
        tracing::info!(
            app = %p.request.action.app,
            action = %p.request.action.name,
            "the terminal may run this action until logout"
        );
    }

    /// The actions the terminal may run without asking, until logout: what the control centre
    /// shows.
    pub fn terminal_grants(&self) -> Vec<ActionRef> {
        self.terminal.all()
    }

    /// Withdraws the standing grant for `action`: the next call from the terminal asks again.
    pub fn revoke_terminal_grant(&self, action: &ActionRef) -> bool {
        let revoked = self.terminal.revoke(action);
        if revoked {
            tracing::info!(
                app = %action.app,
                action = %action.name,
                "the terminal's grant was withdrawn"
            );
        }
        revoked
    }

    /// The person resumed (`Control.Resume`, the control centre's alone): every terminal session
    /// the breaker paused in `scope` takes calls again with a fresh breaker. A terminal has no
    /// turn to record, so without this a session the breaker paused would refuse every `bardo-do`
    /// call until logout. Nothing a terminal can send reaches it: the member is the control
    /// role's, and the answer to a sheet cannot do it because a paused session shows none.
    pub(crate) fn resume_terminals(&self, scope: &SpaceScope) {
        let mut st = self.locked();
        for id in st.terminal_sessions() {
            let Some(record) = st.sessions.get_mut(&id) else {
                continue;
            };
            let covered = match scope {
                SpaceScope::Any => true,
                SpaceScope::Only(space) => *space == record.space,
            };
            if !covered {
                continue;
            }
            let (state, _) = session_step(record.state, SessionEvent::UserTurn);
            record.state = state;
            record.breaker = Breaker::new();
        }
    }

    /// Logout: every terminal session ends and takes its standing grants with it. The daemon
    /// calls this when the person's session ends.
    pub fn end_terminal_sessions(&self) {
        let mut st = self.locked();
        for id in st.terminal_sessions() {
            st.sessions.remove(&id);
            self.taint.forget(&id);
        }
        st.implicit.retain(|(role, _), _| *role != CallerRole::Cli);
        self.terminal.clear();
    }
}
