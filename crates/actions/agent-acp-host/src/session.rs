//! `AcpSession`: one session on an external coding agent (Claude Code through its ACP adapter,
//! Gemini CLI, any ACP agent). We are the ACP client, on the SDK's client role (`link`); the agent
//! is a process behind the `Spawn` seam. What the agent reports (`session/update`) and what it
//! asks the person (`session/request_permission`) come out of [`AcpSession::next_event`] as the
//! SDK's own types. Everything else it asks of us (`fs/*`, `terminal/*`) is a call the router
//! rules (`court`), never decided here and never by the agent's own options; the file and the
//! command are performed only after the router allowed the call (`performer`).
//!
//! Using it: [`AcpSession::start`] opens the agent in a folder, [`AcpSession::prompt`] begins a
//! turn, [`AcpSession::next_event`] is pulled until it yields `Event::TurnEnded`, and
//! [`AcpSession::answer_permission`], [`AcpSession::cancel`] and [`AcpSession::close`] may be
//! called between pulls.
//!
//! The rules the session keeps:
//! - `next_event` is cancel-safe, so a server may race it against its own commands. Everything it
//!   holds between awaits is in a field: events heard but not handed on are `ready`, messages the
//!   SDK has taken but we have not are in the link's queue, a request that is waiting for its
//!   turn is `staged`. A dropped pull loses nothing and repeats nothing; a reply is sent whole,
//!   in one step.
//! - A cancel answers the agent "cancelled" for whatever it was waiting on, and the call that was
//!   staged never runs.
//!
//! Every await on the agent has a deadline (`Waits`, with defaults): its handshake, and the silence
//! between its messages (not while a permission request waits for the person). One that runs out
//! marks the agent dead, so the turn fails and `close` kills the process. A write the agent never
//! reads ends the connection at the line sink's span (`capped_lines`).

use super::event::Event;
use super::handlers::ok;
use super::link::LinkGoneError;
use super::spawn::AgentChild;
use super::state::{AcpSession, Phase, Seams};
use agent_acp_core::cause::{AgentError, Step};
use agent_client_protocol::schema::v1::{
    ContentBlock, PermissionOptionId, PromptRequest, RequestPermissionOutcome,
    RequestPermissionResponse, SelectedPermissionOutcome,
};
use base_path::AbsPath;

impl<X: Seams> AcpSession<X> {
    /// Opens the agent in `cwd`: starts its process, shakes hands, signs in as configured and
    /// opens its session. On failure the process may be running: call [`AcpSession::close`].
    ///
    /// # Errors
    /// Returns an [`AgentError`]: [`AgentError::Busy`] when a session is already open here, a
    /// sign-in or model fault the person can act on, or [`AgentError::Unavailable`] (the cause is
    /// in the log, with the step that failed).
    pub async fn start(&mut self, cwd: AbsPath) -> Result<(), AgentError> {
        if self.live.is_some() {
            return Err(AgentError::Busy);
        }
        self.open(cwd).await
    }

    /// Begins a turn with the person's `text`; its events follow from [`AcpSession::next_event`].
    ///
    /// # Errors
    /// Returns [`AgentError::NotRunning`] before `start` or after `close`,
    /// [`AgentError::Busy`] while a turn is still being answered, and
    /// [`AgentError::Unavailable`] when the agent is gone.
    pub fn prompt(&mut self, text: String) -> Result<(), AgentError> {
        match self.phase {
            Phase::Stopped => return Err(AgentError::NotRunning),
            Phase::Answering => return Err(AgentError::Busy),
            Phase::Idle if self.dead => return Err(AgentError::Unavailable),
            Phase::Idle => {}
        }
        let live = self.live.as_ref().ok_or(AgentError::NotRunning)?;
        let agent = live.agent.clone().ok_or(AgentError::NotRunning)?;
        self.strikes.new_turn();
        let words = vec![ContentBlock::from(text)];
        if live.link.prompt(PromptRequest::new(agent, words)).is_err() {
            self.dead = true;
            return Err(Step::Write.unavailable(&LinkGoneError));
        }
        self.phase = Phase::Answering;
        Ok(())
    }

    /// The next event of the turn in progress; `None` when there is no turn. Cancel-safe.
    pub async fn next_event(&mut self) -> Option<Event> {
        self.pull().await
    }

    /// Puts the person's answer to the permission request `request` (the number its
    /// `Event::Permission` carried): the option they chose, which must be one the request
    /// offered.
    ///
    /// # Errors
    /// Returns [`AgentError::NoSuchRequest`] when no request by that number is waiting, and
    /// [`AgentError::OptionNotOffered`] when the request did not offer `option` (the request
    /// goes on waiting).
    pub fn answer_permission(
        &mut self,
        request: u64,
        option: &PermissionOptionId,
    ) -> Result<(), AgentError> {
        let asking = self.asking.get(&request).ok_or(AgentError::NoSuchRequest)?;
        if !asking.ask.options.iter().any(|o| &o.option_id == option) {
            return Err(AgentError::OptionNotOffered);
        }
        let Some(asking) = self.asking.remove(&request) else {
            return Err(AgentError::NoSuchRequest);
        };
        let chosen =
            RequestPermissionOutcome::Selected(SelectedPermissionOutcome::new(option.clone()));
        let answer = ok(&RequestPermissionResponse::new(chosen));
        self.reply(asking.reply, answer);
        Ok(())
    }

    /// Asks the agent to stop the turn in progress; the turn ends with `TurnEnded` when it
    /// answers. Nothing when no turn is running.
    pub fn cancel(&mut self) {
        self.stop_turn();
    }

    /// Ends the session: the tool edge goes first, then the process, and everything it was lent
    /// is given back.
    pub async fn close(&mut self) {
        self.phase = Phase::Stopped;
        self.ready.clear();
        self.staged = None;
        self.asking.clear();
        self.waiters.clear();
        if let Some(mut live) = self.live.take() {
            self.performer.close_scope(&live.session);
            // The edge goes first: a call after this finds no socket, then the process goes, and
            // the connection with `live`.
            drop(live.edge.take());
            live.child.kill();
            live.child.close().await;
        }
    }
}
