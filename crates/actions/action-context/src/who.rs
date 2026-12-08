//! Who a request acts for. The connection says which role called; the router says which
//! session that role acts in, and how far to believe the labels it supplies.

use crate::labels::Voice;
use crate::state::{RouterState, SessionRecord};
use action_vocab::CallerRole;
use action_wire::{CallerId, WireRefusal};
use permission_core::GrantCaller;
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
}

impl Who {
    /// The consent a grant for this party is keyed by.
    #[must_use]
    pub fn grant_caller(&self) -> GrantCaller {
        match &self.actor {
            Actor::Mcp { client } => GrantCaller::Mcp(client.clone()),
            Actor::Acp { program, .. } => GrantCaller::AcpAgent(program.into()),
            Actor::User { via: app } | Actor::App { app } | Actor::ThirdParty { app, .. } => {
                GrantCaller::App(app.clone())
            }
            Actor::Cli | Actor::Companion { .. } | Actor::System { .. } | Actor::Unknown => {
                GrantCaller::Cli
            }
        }
    }
}

impl RouterState {
    /// Who a `role` calling as `caller` is.
    ///
    /// The person's surfaces act directly; MCP clients, terminals and apps act in a session of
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
            CallerRole::Launcher | CallerRole::Field => {
                let actor = Actor::User { via: app };
                return Ok(Who {
                    caller: caller.clone(),
                    role,
                    session: None,
                    actor,
                    voice: Voice::Person,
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
            // A program that opened no session acts in one that starts in the start mode.
            let record = SessionRecord::new(actor.clone(), app, provenance::SpaceId::desktop())
                .starting_in(start);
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
        })
    }
}
