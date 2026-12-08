//! Standing consent for actions: which app, data class and Space a caller may use at all. A
//! grant is set by the person and stays until they take it back.

use account_core::consent::{Grant, Usage};
use account_core::{AppName, DataClass};
use provenance::{ActionName, ActorKind, SpaceScope};
use serde::{Deserialize, Serialize};

/// What a grant binds to. The caller is derived from the connection, never sent.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ActionGrantKey {
    /// Who may act.
    pub caller: GrantCaller,
    /// The app that owns the action.
    pub owner: AppName,
    /// The whole app or one action.
    pub target: GrantTarget,
    /// The data class.
    pub class: DataClass,
    /// Interactive or background.
    pub usage: Usage,
    /// Which Spaces.
    pub space: SpaceScope,
}

/// The caller kinds a grant names. `Mcp` and `App` grants are per party, so the key carries
/// who; the others are one party each.
///
/// This is the key a grant is stored under, not the caller of a request ([`action_vocab::Caller`]
/// and its role are that): it names a client or a program that the role does not, and it is
/// filled from the connection in one place, the router's `Who::grant_caller`. Its stored form is
/// the grant files'.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "v", rename_all = "snake_case")]
pub enum GrantCaller {
    /// This external MCP client.
    Mcp(provenance::ClientName),
    /// A process running `bardo-do`.
    Cli,
    /// This app on its own.
    App(AppName),
    /// An outside coding agent program (`claude-code`) that the host runs over ACP.
    AcpAgent(ProgramName),
}

impl GrantCaller {
    /// The actor kind this caller acts as.
    #[must_use]
    pub fn kind(&self) -> ActorKind {
        match self {
            GrantCaller::Cli => ActorKind::Cli,
            GrantCaller::App(_) => ActorKind::App,
            GrantCaller::Mcp(_) => ActorKind::Mcp,
            // An agent we run is prov's `Acp`.
            GrantCaller::AcpAgent(_) => ActorKind::Acp,
        }
    }
}

/// The name of an external agent program (`claude-code`): 1 to 64 characters, no control
/// characters. It names a program; it grants nothing.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ProgramName(String);

/// Why text is not a program name.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("a program name is 1 to 64 characters with no control characters")]
pub struct ProgramNameError;

impl ProgramName {
    /// `text` as a program name.
    ///
    /// # Errors
    ///
    /// Returns `ProgramNameError` when `text` is not a program name.
    pub fn parse(text: &str) -> Result<Self, ProgramNameError> {
        if text.is_empty() || text.len() > 64 || text.chars().any(char::is_control) {
            Err(ProgramNameError)
        } else {
            Ok(Self(text.to_owned()))
        }
    }

    /// The name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&provenance::AgentProgram> for ProgramName {
    /// The accounts service's program grammar (lowercase ASCII, digits and `-`, at most 48 bytes) is a subset
    /// of this one, so every accounts program is a program name here.
    fn from(program: &provenance::AgentProgram) -> Self {
        Self(program.as_str().to_owned())
    }
}

impl TryFrom<String> for ProgramName {
    type Error = ProgramNameError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::parse(&text)
    }
}

impl From<ProgramName> for String {
    fn from(name: ProgramName) -> String {
        name.0
    }
}

/// What a grant covers of an app.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "v", rename_all = "snake_case")]
pub enum GrantTarget {
    /// "The agent may use Mail".
    App,
    /// One verb.
    Action(ActionName),
}

/// An action grant: the accounts service's grant over the actions service's key.
pub type ActionGrant = Grant<ActionGrantKey>;
