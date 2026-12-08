//! What the router asks the policy point: a principal, an operation, the action, and the
//! context that Cedar's rules read. Every context field has a slug form in the schema.

use account_core::consent::Usage;
use account_core::{AppName, DataClass, Isolation};
use action_vocab::Origin;
use base_ids::Count;
use permission_core::{SessionSaw, SinkIntegrity};
use provenance::{ActionName, ActorKind, Confidentiality, Effect, Integrity, SpaceId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Who asks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrincipalFacts {
    /// The kind of actor.
    pub kind: ActorKind,
    /// The app the caller is, when it is one.
    pub caller: AppName,
    /// How far the name can be trusted.
    pub isolation: Isolation,
}

/// What is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    /// Perform an action.
    Perform,
    /// Search.
    Search,
    /// Preview.
    Preview,
    /// Suggest parameter options.
    Suggest,
    /// Read context.
    ReadContext,
    /// Undo.
    Undo,
    /// Push to the index.
    IndexPush,
}

/// What the action is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionFacts {
    /// The app that declares it.
    pub app: AppName,
    /// Its name.
    pub action: ActionName,
    /// Its effect.
    pub effect: Effect,
    /// The data classes it touches.
    pub classes: BTreeSet<DataClass>,
    /// Whether an agent may see it.
    pub reach: action_manifest::AgentReach,
}

/// Where the target is relative to the caller's Space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpaceRelation {
    /// The same Space.
    Same,
    /// Another one.
    Other,
    /// Not bound to any.
    Unbound,
}

/// What standing consent says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrantState {
    /// An `Always` grant covers it.
    Always,
    /// Ask once.
    Once,
    /// No grant yet.
    None,
    /// Denied.
    Denied,
}

/// Whether the person gave a standing grant for this action from the terminal ("allow from the
/// terminal: this action, until logout").
///
/// The router reads it from the terminal's grants; only a `bardo-do` call has one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TerminalGrant {
    /// The person gave one.
    Granted,
    /// They did not (and every call that is not from the terminal).
    NotGranted,
}

/// Whether the kill switch has stopped the call's Space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HaltFact {
    /// Running.
    #[serde(rename = "none")]
    Running,
    /// The Space, or everything, is halted.
    Halted,
}

/// The strongest limit that covers the call: the person's or the administrator's
/// floor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LimitFact {
    /// None covers it.
    #[serde(rename = "none")]
    Free,
    /// It always asks.
    Ask,
    /// It is refused without asking.
    Never,
}

/// Everything about the call that Cedar's rules read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyContext {
    /// The Space the call runs in.
    pub space: SpaceId,
    /// Where the target is.
    pub target_space: SpaceRelation,
    /// The integrity of the arguments.
    pub args: Integrity,
    /// How confidential what the call carries is.
    pub confidentiality: Confidentiality,
    /// Interactive or background.
    pub usage: Usage,
    /// Where the call came from.
    pub origin: Origin,
    /// How many things it touches.
    pub count: Count,
    /// More than this many asks (`agent.mass_at`, proposed 20).
    pub mass_at: Count,
    /// What standing consent says.
    pub grant: GrantState,
    /// Whether the terminal holds a standing grant for this action.
    pub terminal: TerminalGrant,
    /// What the caller has seen, computed by the router.
    pub saw: SessionSaw,
    /// The integrity of each sink.
    pub sinks: SinkIntegrity,
    /// Whether the call's Space is halted.
    pub halt: HaltFact,
    /// Whether the exact call was denied before, with the same arguments.
    pub repeat: bool,
    /// What the limits say.
    pub limit: LimitFact,
    /// Whether the caller is tainted for this call: it read untrusted content and the call
    /// changes something. Reading stays clean, or one mail read would put a question on every
    /// read after.
    pub taint: bool,
    /// The mode the call is ruled under.
    pub mode: permission_core::Mode,
    /// What that mode does without asking, from the settings and the administrator's floor.
    pub rows: permission_core::ModeRows,
}

/// One question for the policy point.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyRequest {
    /// Who asks.
    pub principal: PrincipalFacts,
    /// What is asked.
    pub op: Op,
    /// The action.
    pub resource: ActionFacts,
    /// What the rules read.
    pub context: PolicyContext,
}

impl PolicyContext {
    /// Whether the caller has seen both private data and untrusted input: two legs of the Rule
    /// of Two.
    #[must_use]
    pub fn two_legs(&self) -> bool {
        self.saw.private && self.saw.untrusted
    }
}
