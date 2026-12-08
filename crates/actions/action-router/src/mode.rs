//! The mode of a session: Auto or Manual. A session starts in the person's start mode (a
//! setting) and the mode is read afresh each time a call is prepared, so a change of the setting
//! or of the administrator's floor takes effect from the next step.

use crate::router::Router;
use crate::seams::Seams;
use action_context::state::RouterState;
use permission_core::{Mode, ModeRows};
use provenance::SessionId;

impl<S: Seams> Router<S> {
    /// The mode a new session starts in: the person's setting, held at Manual by a floor
    /// that asks for more asking.
    pub(crate) fn start_mode(&self) -> Mode {
        self.floor.clamp_mode(self.agent_config().start_mode)
    }

    /// The mode a call of `session` is ruled under, and what that mode does without asking: the
    /// person's rows for the mode, with the rows the administrator's floor locks set to "asks".
    /// A call of no session, or of one the router does not hold, is ruled as a new session would
    /// be.
    pub(crate) fn mode_in_force(
        &self,
        st: &RouterState,
        session: Option<&SessionId>,
    ) -> (Mode, ModeRows) {
        let mode = self.floor.clamp_mode(
            session
                .and_then(|id| st.mode_of(id))
                .unwrap_or_else(|| self.agent_config().starts_in()),
        );
        let rows = self.floor.clamp_rows(self.agent_config().rows_of(mode));
        (mode, rows)
    }
}
