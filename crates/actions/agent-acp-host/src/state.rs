//! What an `AcpSession` is: the seams it is built from, the connection to the agent, the request
//! that waits for its turn, and the accessors that read them. The behaviour is in `handshake`
//! (opening), `serve` (the loop) and `handlers` (what a staged request does); `session` is the
//! door the host uses.

use super::auth::SignInWay;
use super::edge::{EdgeError, ToolsEdge, ToolsOffer};
use super::event::Event;
use super::files::Files;
use super::link::{Link, Reply, Work};
use super::models::{ModelId, Models};
use super::performer::Performer;
use super::spawn::{SessionMeta, SignIn, Spawn};
use action_store::Waits;
use agent_acp_core::call::StageId;
use agent_acp_core::cause::Choices;
use agent_acp_core::court::Court;
use agent_acp_core::strikes::Strikes;
use agent_acp_core::taint::TaintSource;
use agent_client_protocol::schema::v1::{
    RequestPermissionRequest, SessionId, WaitForTerminalExitRequest,
};
use base_path::AbsPath;
use permission_core::PermissionKind;
use permission_core::ProgramName;
use sandbox_core::Sandbox;
use std::collections::{BTreeMap, VecDeque};

/// The closed set of seams one agent connection is built from.
pub trait Seams {
    /// Starts the agent process.
    type Spawn: Spawn;
    /// The file system `fs/*` reaches.
    type Files: Files + 'static;
    /// The router, as the agent's host calls it.
    type Court: Court;
    /// Confines the commands the agent runs through `terminal/*`.
    type Sandbox: Sandbox + 'static;
}

/// What an `AcpSession` is built from.
#[expect(
    missing_debug_implementations,
    reason = "holds the seams' process handles and sandbox, which have no `Debug`"
)]
pub struct Parts<X: Seams> {
    /// The configured program.
    pub program: ProgramName,
    /// A name for this session that no other of this process has (the launcher maps it to its
    /// own session grammar, and the file scopes are kept under it).
    pub session: provenance::SessionId,
    /// Starts the process.
    pub spawn: X::Spawn,
    /// What performs a call the router allowed: files and the terminal sandbox. The router's
    /// `Perform` for the pseudo-app must reach this very performer.
    pub performer: Performer<X::Files, X::Sandbox>,
    /// The router.
    pub court: X::Court,
    /// The tool edge to offer the agent, when the host has one to give.
    pub tools: Option<ToolsOffer>,
}

/// The connection to one running agent.
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent capability flags the agent advertised, each read on its own"
)]
pub(super) struct Live<X: Seams> {
    pub link: Link,
    pub child: <X::Spawn as Spawn>::Child,
    pub agent: Option<SessionId>,
    /// The launcher's `_meta` for `session/new`, kept for the handshake.
    pub meta: Option<SessionMeta>,
    /// The way to sign in before `session/new`, kept for the handshake.
    pub sign_in: Option<SignIn>,
    /// The model to switch to after `session/new`, kept for the handshake.
    pub model: Option<ModelId>,
    /// The models the agent offered for this session.
    pub models: Option<Models>,
    /// The ways of signing in the agent listed at `initialize`.
    pub ways: Choices,
    /// Every way it listed, the ones that need a terminal too, with what each needs.
    pub auth_ways: Vec<SignInWay>,
    /// Whether it advertised `logout`.
    pub can_log_out: bool,
    pub cwd: AbsPath,
    pub real_cwd: AbsPath,
    pub session: provenance::SessionId,
    pub tainted_by: Option<TaintSource>,
    /// The session's tool edge, alive as long as the connection is.
    pub edge: Option<ToolsEdge>,
}

/// A request waiting for its turn to run.
pub(super) struct Staged {
    pub work: Work,
    /// How to answer it.
    pub reply: Reply,
    /// The host's hold on the request, made the first time it runs and kept so that a run the
    /// router's wait cut short does not stage a second copy.
    pub stage: Option<StageId>,
    pub n: u64,
}

/// A permission request the person has not answered.
pub(super) struct Asking {
    pub reply: Reply,
    pub ask: RequestPermissionRequest,
}

/// Where the connection stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Phase {
    Stopped,
    Idle,
    Answering,
}

/// One session on an external agent.
#[expect(
    missing_debug_implementations,
    reason = "holds the seams' process handles and sandbox, which have no `Debug`"
)]
pub struct AcpSession<X: Seams> {
    pub(super) program: ProgramName,
    pub(super) spawn: X::Spawn,
    pub(super) performer: Performer<X::Files, X::Sandbox>,
    pub(super) court: X::Court,
    pub(super) tools: Option<ToolsOffer>,
    pub(super) live: Option<Live<X>>,
    pub(super) session: provenance::SessionId,
    pub(super) phase: Phase,
    pub(super) ready: VecDeque<Event>,
    pub(super) staged: Option<Staged>,
    /// Permission requests put to the person, by their number.
    pub(super) asking: BTreeMap<u64, Asking>,
    /// `terminal/wait_for_exit` requests whose command is still running.
    pub(super) waiters: Vec<(Reply, WaitForTerminalExitRequest)>,
    pub(super) cancelling: bool,
    pub(super) pausing: Option<permission_core::BreakerTrip>,
    pub(super) dead: bool,
    /// Why the tool edge could not be made at the last start, when it was offered and failed.
    pub(super) edge_fault: Option<EdgeError>,
    /// The number of the last request or call; the router's calls and the permission requests
    /// are numbered from it.
    pub(super) next_ask: u64,
    /// Tool calls the agent reported that bring content in, to be told to the router.
    pub(super) owed: VecDeque<(u64, PermissionKind)>,
    /// Refusals that never reached the router.
    pub(super) strikes: Strikes,
    /// How long the agent may take for each kind of wait.
    pub(super) waits: Waits,
    /// A way of signing in the person chose for this start, over the one `agents.toml` names.
    pub(super) sign_in_choice: Option<SignIn>,
}

impl<X: Seams> AcpSession<X> {
    /// A session for the program in `parts`, not yet started.
    pub fn new(parts: Parts<X>) -> Self {
        Self {
            program: parts.program,
            spawn: parts.spawn,
            performer: parts.performer,
            court: parts.court,
            tools: parts.tools,
            live: None,
            session: parts.session,
            phase: Phase::Stopped,
            ready: VecDeque::new(),
            staged: None,
            asking: BTreeMap::new(),
            waiters: Vec::new(),
            cancelling: false,
            pausing: None,
            dead: false,
            edge_fault: None,
            next_ask: 0,
            owed: VecDeque::new(),
            strikes: Strikes::default(),
            waits: Waits::default(),
            sign_in_choice: None,
        }
    }

    /// The same session, signing in with `way` before it opens its session: the person chose it
    /// from the ways the agent listed. Only a way the agent runs itself; one that needs a
    /// terminal is never passed to `authenticate`.
    #[must_use]
    pub fn with_sign_in(self, way: SignIn) -> Self {
        Self {
            sign_in_choice: Some(way),
            ..self
        }
    }

    /// The same session, waiting on its agent as `waits` says.
    #[must_use]
    pub fn with_waits(self, waits: Waits) -> Self {
        Self { waits, ..self }
    }

    /// Whether the session is tainted: it served the agent a file or heard its own tools bring
    /// content in. The router holds the taint that rules; this says which thing caused it.
    pub fn tainted(&self) -> bool {
        self.tainted_by().is_some()
    }

    /// The first thing that tainted the session, if anything did.
    pub fn tainted_by(&self) -> Option<&TaintSource> {
        self.live.as_ref().and_then(|l| l.tainted_by.as_ref())
    }

    /// Why the agent runs without the desktop's tools, when the host offered them and the edge
    /// could not be made: the person should be told, not left to wonder.
    pub fn edge_fault(&self) -> Option<EdgeError> {
        self.edge_fault
    }

    /// Whether a turn is in progress: `next_event` has something to wait for until it yields
    /// `Event::TurnEnded`.
    pub fn in_turn(&self) -> bool {
        self.phase == Phase::Answering || !self.ready.is_empty()
    }

    /// Every way of signing in the agent listed when it started, the ones that need a terminal
    /// too, by the agent's own names. Empty before it has answered `initialize`.
    pub fn auth_ways(&self) -> &[SignInWay] {
        match self.live.as_ref() {
            Some(live) => live.auth_ways.as_slice(),
            None => &[],
        }
    }

    /// Whether the agent advertised `logout`.
    pub fn can_log_out(&self) -> bool {
        self.live.as_ref().is_some_and(|l| l.can_log_out)
    }

    /// The models the agent offered for the session, once it is open and when it offers a choice.
    pub fn models(&self) -> Option<&Models> {
        self.live.as_ref().and_then(|l| l.models.as_ref())
    }

    /// The ways of signing in the agent listed when it started, once it has answered `initialize`.
    pub fn sign_in_ways(&self) -> Option<&Choices> {
        self.live.as_ref().map(|l| &l.ways)
    }
}
