//! What the assistant service publishes: whether it reaches actiond, the machines that decide
//! where a summon goes, the agents that can be talked to, the conversation, and the answer to
//! the launcher's lookup of things the apps index.

use std::collections::BTreeSet;

use action_core::Hit;
use provenance::{AppName, EntityKind};
use shell_launcher::Generation;

use super::conversation::Conversation;
use super::summon::Summon;
use super::tap::Tap;

/// An agent that can be talked to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agent {
    /// The id the agent host knows it by.
    pub id: String,
    /// The name the person sees.
    pub name: String,
}

/// A kind of thing an app opens in its own window when a search row of it is picked: the app
/// declares the kind's `<kind>.open` action.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Opener {
    /// The app.
    pub app: AppName,
    /// The kind of thing.
    pub kind: EntityKind,
}

/// How far a lookup has got.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LookupPhase {
    /// Nothing asked.
    #[default]
    Idle,
    /// Asked; the answer has not come.
    Asked,
    /// Answered.
    Answered,
    /// The peer could not answer.
    Failed,
}

/// The answer to the newest lookup of one kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lookup<T> {
    /// Which ask this answers: a newer ask replaces it.
    pub generation: Generation,
    /// How far it has got.
    pub phase: LookupPhase,
    /// What was found, in the peer's order.
    pub found: Vec<T>,
}

impl<T> Default for Lookup<T> {
    fn default() -> Lookup<T> {
        Lookup {
            generation: Generation::default(),
            phase: LookupPhase::Idle,
            found: Vec::new(),
        }
    }
}

/// Everything the assistant service publishes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Assistant {
    /// True once the service is connected as the shell; false while it is not on the bus yet (the
    /// shell's seat at actiond has not claimed its names).
    pub reached: bool,
    /// The double tap.
    pub tap: Tap,
    /// Where a summon is.
    pub summon: Summon,
    /// The kinds of thing the installed apps open in their own windows.
    pub openers: BTreeSet<Opener>,
    /// What the things provider asked for.
    pub things: Lookup<Hit>,
    /// The agents installed, as the agent host lists them; empty until it has been asked.
    pub agents: Vec<Agent>,
    /// The conversation.
    pub conversation: Conversation,
}
