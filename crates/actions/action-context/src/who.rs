//! Who a request acts for. The connection says which role called; the router says which
//! session that role acts in, and how far to believe the labels it supplies.

use crate::labels::Voice;
use crate::state::{RouterState, SessionRecord};
use account_core::AppName;
use action_core::ExternalAgent;
use action_vocab::CallerRole;
use action_wire::{CallerId, WireRefusal};
use permission_core::{GrantCaller, ProgramName};
use provenance::{Actor, ClientName, SessionId};

/// The party behind a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Who {
    /// The connection.
    pub caller: CallerId,
    /// The role it acts in.
    pub role: CallerRole,
    /// The session it acts in; none for the person, whose own surfaces are not agents.
    pub session: Option<SessionId>,
    /// How calls and the journal name it.
    pub actor: Actor,
    /// How far its labels are believed.
    pub voice: Voice,
    /// The editor the person is speaking through, named by the app behind its connection (what
    /// the router saw, never a name the editor wrote about itself).
    pub editor: Option<ClientName>,
    /// The external agent the call is made for, when its host makes it: the program the host
    /// named when it opened the session, never a name the agent sent.
    pub agent: Option<AgentSeat>,
}

/// The external agent behind a host's call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentSeat {
    /// The configured program.
    pub program: ProgramName,
    /// The host that shows this session's sheets itself, when the session asked for that.
    pub host: Option<ClientName>,
}

/// How an external agent program is named as an actor: `acp:<program>`, cut to a client name's
/// length, so an audit line tells an agent from an MCP client of the same name.
pub(crate) fn acp_client(program: &ProgramName) -> Option<ClientName> {
    let mut text = format!("acp:{}", program.as_str());
    while text.len() > 64 {
        text.pop();
    }
    ClientName::parse(&text).ok()
}

/// Where a sheet for a call of `who` goes when the host that launched its agent shows sheets
/// itself.
#[must_use]
pub fn route_of(who: &Who) -> Option<action_core::EditorRoute> {
    let seat = who.agent.as_ref()?;
    Some(action_core::EditorRoute {
        client: seat.host.clone()?,
        session: who.session.clone()?,
    })
}

impl Who {
    /// The consent a grant for this party is keyed by.
    #[must_use]
    pub fn grant_caller(&self) -> GrantCaller {
        if let Some(seat) = &self.agent {
            return GrantCaller::AcpAgent(seat.program.clone());
        }
        if let Some(client) = &self.editor {
            return GrantCaller::Editor(client.clone());
        }
        match &self.actor {
            Actor::Mcp { client } => GrantCaller::Mcp(client.clone()),
            Actor::Acp { program, .. } => GrantCaller::AcpAgent(program.into()),
            Actor::Cli => GrantCaller::Cli,
            Actor::User { via: app } | Actor::App { app } | Actor::ThirdParty { app, .. } => {
                GrantCaller::App(app.clone())
            }
            _ => GrantCaller::Cli,
        }
    }
}

impl RouterState {
    /// Who a `role` calling as `caller` is.
    ///
    /// The person's surfaces act directly; MCP clients, the host of an outside agent, terminals and apps act in a session of
    /// their own, made when they first call.
    ///
    /// # Errors
    ///
    /// Returns a [`WireRefusal`] when the role may not act or its app is not a client name.
    pub fn who_for(
        &mut self,
        caller: &CallerId,
        role: CallerRole,
        start: permission_core::Mode,
    ) -> Result<Who, WireRefusal> {
        let app = caller.app.name.clone();
        let (actor, voice) = match role {
            CallerRole::Launcher | CallerRole::Field | CallerRole::Editor => {
                let actor = Actor::User { via: app };
                let editor = (role == CallerRole::Editor)
                    .then(|| ClientName::parse(caller.app.name.as_str()).ok())
                    .flatten();
                return Ok(Who {
                    caller: caller.clone(),
                    role,
                    session: None,
                    actor,
                    voice: Voice::Person,
                    editor,
                    agent: None,
                });
            }
            CallerRole::Mcp | CallerRole::AcpAgent => {
                let client = ClientName::parse(app.as_str()).map_err(|error| {
                    tracing::warn!(error = %error, "an MCP caller's app is not a client name");
                    WireRefusal::Malformed
                })?;
                (
                    Actor::Mcp {
                        client: client.clone(),
                    },
                    Voice::External(client),
                )
            }
            CallerRole::Cli => (Actor::Cli, Voice::Cli),
            CallerRole::App => (Actor::App { app: app.clone() }, Voice::App),
            CallerRole::Confirm | CallerRole::Compositor | CallerRole::Control => {
                return Err(WireRefusal::NotAllowed);
            }
        };
        let key = (role, app.clone());
        let session = if let Some(existing) = self
            .implicit
            .get(&key)
            .filter(|s| self.sessions.contains_key(*s))
        {
            existing.clone()
        } else {
            let n = self.mint();
            let session = SessionId::parse(&format!("s-{n}")).map_err(|error| {
                tracing::warn!(error = %error, "a minted session id is not a session id");
                WireRefusal::Malformed
            })?;
            let mut record = SessionRecord::new(actor.clone(), app, provenance::SpaceId::desktop());
            // A program that opened no session acts in one that starts in the start mode.
            record.mode = start;
            self.sessions.insert(session.clone(), record);
            self.implicit.insert(key, session.clone());
            session
        };
        Ok(Who {
            caller: caller.clone(),
            role,
            session: Some(session),
            actor,
            voice,
            editor: None,
            agent: None,
        })
    }
}

/// Who acts in a session opened by `opener`: the external agent when the host named one, else
/// the person through the opening app. How calls and the journal name it.
#[must_use]
pub fn actor_of(external: Option<&ExternalAgent>, opener: &AppName) -> Actor {
    if let Some(external) = external {
        // prov's own actor when the program fits the accounts service's grammar; the older `acp:<program>`
        // client name otherwise, so the audit still tells the agent apart.
        if let Ok(program) = provenance::AgentProgram::parse(external.program.as_str()) {
            return Actor::Acp {
                program,
                label: external.label.clone(),
            };
        }
        if let Some(client) = crate::who::acp_client(&external.program) {
            return Actor::Mcp { client };
        }
    }
    Actor::User {
        via: opener.clone(),
    }
}
