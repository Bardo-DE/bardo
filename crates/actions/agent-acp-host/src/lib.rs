//! The ACP client host: an external coding agent (Claude Code, Gemini CLI, any ACP agent) driven
//! as a session, with every call it makes of us ruled by the router. This is the SDK's client
//! role plus the IO under it: files, the working directory, the agent's tool socket, the
//! sandboxed terminals. Our own ACP rules are `agent-acp-core`; the process that starts agents
//! is `agent-launch`.
//!
//! Using it, in order:
//! 1. Build [`Parts`] (the program, a session name, a [`Spawn`] such as `agent-launch`'s, a
//!    [`Performer`] over [`OsFiles`] and the sandbox, a [`Court`](agent_acp_core::court::Court)
//!    such as [`IntentsCourt`], and the tool edge's [`ToolsOffer`]) and make an
//!    [`AcpSession`] of them.
//! 2. [`AcpSession::start`] opens the agent in a folder; [`AcpSession::prompt`] begins a turn.
//! 3. [`AcpSession::next_event`] is pulled until it yields `Event::TurnEnded`. It yields the
//!    agent's `session/update`s as the SDK's `SessionUpdate`, and its permission requests as the
//!    SDK's `RequestPermissionRequest`, which [`AcpSession::answer_permission`] answers with one
//!    of the options the request offered. `next_event` is cancel-safe, so a server can race it
//!    against its commands ([`AcpSession::cancel`], [`AcpSession::close`]).
//!
//! What it does for the agent:
//! - `AcpSession` speaks ACP as the client, on the SDK's client role (`link`: the SDK frames
//!   the JSON-RPC and routes each typed request, the session holds the state), and offers the
//!   agent file and terminal methods.
//! - `Court` (in `agent-acp-core`): the router as the agent's host calls it. `AgentCall` is what
//!   the agent asked, formed and confined; `Ruled` is how the router ruled. `IntentsCourt` is
//!   the real one, over `action-client`. The host decides nothing: not whether to ask the person,
//!   not whether a standing grant stands in, not whether the breaker is tripped.
//! - `Performer`: what happens after the router said yes (read the file, write it, start the
//!   command in the sandbox). Nothing in it runs unless the gate allowed the call; each call
//!   carries the handle (`StageId`) of the request the host formed for it.
//! - `confine` (in `agent-acp-core`): file calls reach the session's working directory only,
//!   links and secrets included, before any call exists. `files`: the file system seam
//!   (`OsFiles`).
//! - What the agent says it did on its own is a display record, trusted for nothing, except that
//!   what it brought in taints the session (`taint`); its thoughts are never read as
//!   instructions.
//! - `edge`: the per-session tool socket through which the agent reaches the desktop's actions.
//! - `Terminals`: the `terminal/*` client methods over the sandboxed shell tool (`sandbox-core`),
//!   ruled by the `Execute` rules. They run in our sandbox, never in an editor's terminal.

mod auth;
pub mod bulk;
mod edge;
mod event;
mod files;
mod handlers;
mod handshake;
mod intents_court;
mod link;
mod models;
mod own_edge;
mod perform;
mod performer;
mod serve;
mod session;
mod spawn;
mod state;
mod terminals;
mod workdir;

pub use auth::{SignInHow, SignInWay, TerminalLogin};
pub use edge::{EdgeBind, EdgeError, SERVER_NAME, ToolsEdge, ToolsOffer};
pub use event::{Event, TurnEnd};
pub use files::{FileError, Files, MAX_READ, MAX_WRITE, OsFiles};
pub use intents_court::IntentsCourt;
pub use models::{ModelId, ModelIdError, Models};
pub use performer::{Performer, UndoNote};
pub use spawn::{
    AgentChild, FaultSource, LaunchPlan, SandboxStepError, SessionMeta, SignIn, SignInError, Spawn,
    SpawnError, Spawned,
};
pub use state::{AcpSession, Parts, Seams};
pub use terminals::Terminals;
pub use workdir::{Workdir, WorkdirError};
