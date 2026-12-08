//! Who acted. Set by the transport or the daemon, never self-asserted in a request body.

use crate::ids::ClientName;
use crate::slug::slug_enum;
use account_capability::AgentProgram;
use account_core::AppName;
use serde::{Deserialize, Serialize};

/// The party that did something: one type for the undo journal, the eventlog and the audit.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", content = "v", rename_all = "snake_case")]
pub enum Actor {
    /// The person, through this app (`org.bardo.Shell` for the launcher).
    User {
        /// The app or shell they acted in.
        via: AppName,
    },
    /// An external MCP client.
    Mcp {
        /// How it named itself.
        client: ClientName,
    },
    /// An external coding agent that talks ACP (Claude Code, Codex), named by its program. It
    /// was audited as `Mcp { client: "acp:<program>" }` before this variant; those records still
    /// read as `Mcp`.
    Acp {
        /// The agent's program, in account-core's grammar (`claude-code`).
        program: AgentProgram,
        /// The name the person gave it in agents.toml (`label = "Claude Code"`), passed on by the
        /// host. Never the agent's own handshake title: an agent could call itself "System".
        /// Absent in records written before the field, and left out of the JSON when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
    },
    /// A process running `bardo-do`: a terminal cannot tell the person from an agent typing in it.
    Cli,
    /// An app acting on its own (sync, rules).
    App {
        /// The app.
        app: AppName,
    },
    /// A non-bardo app, observed with consent.
    ThirdParty {
        /// The app.
        app: AppName,
        /// How the observation reached us.
        channel: Channel,
    },
    /// A part of the system itself.
    System {
        /// Which part.
        part: SystemPart,
    },
    /// A change nobody explained (a file that changed behind our back).
    Unknown,
}

/// How a third-party app's activity was observed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    /// The accessibility bus.
    Atspi,
    /// The app's own D-Bus interface.
    Dbus,
    /// A desktop portal.
    Portal,
    /// MPRIS.
    Mpris,
    /// A watched file.
    FileWatch,
}

/// A part of the system that acts by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemPart {
    /// The action router.
    Router,
    /// A file watcher.
    Watcher,
}

slug_enum! {
    /// An actor without its details: what policy tables and filters key on.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
    pub enum ActorKind {
        /// [`Actor::User`].
        User = "user",
        /// [`Actor::Mcp`].
        Mcp = "mcp",
        /// [`Actor::Acp`].
        Acp = "acp",
        /// [`Actor::Cli`].
        Cli = "cli",
        /// [`Actor::App`].
        App = "app",
        /// [`Actor::ThirdParty`].
        ThirdParty = "third_party",
        /// [`Actor::System`].
        System = "system",
        /// [`Actor::Unknown`].
        Unknown = "unknown",
    }
}

impl Actor {
    /// The kind of this actor.
    #[must_use]
    pub fn kind(&self) -> ActorKind {
        match self {
            Actor::User { .. } => ActorKind::User,
            Actor::Mcp { .. } => ActorKind::Mcp,
            Actor::Acp { .. } => ActorKind::Acp,
            Actor::Cli => ActorKind::Cli,
            Actor::App { .. } => ActorKind::App,
            Actor::ThirdParty { .. } => ActorKind::ThirdParty,
            Actor::System { .. } => ActorKind::System,
            Actor::Unknown => ActorKind::Unknown,
        }
    }
}
