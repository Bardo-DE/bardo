//! What tells the assistant service things, and what happens in it.

use std::collections::BTreeSet;

use action_core::Hit;
use action_vocab::CallRequest;
use shell_launcher::Generation;

use super::conversation::{Change, Permission};
use super::model::{Agent, Opener};
use super::summon::FocusFacts;
use super::tap::TapParams;

/// What the settings say: the double tap's window and which agent to talk to.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AssistantParams {
    /// The double tap.
    pub tap: TapParams,
    /// The id of the agent the person chose; empty when they have not, which is the first the
    /// agent host lists.
    pub agent: String,
}

/// What the daemon and the surfaces tell the service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssistantCommand {
    /// The settings changed.
    Params(AssistantParams),
    /// The double-tap key was tapped.
    Tap(FocusFacts),
    /// The assistant was summoned.
    Summon(FocusFacts),
    /// Put the assistant away.
    Dismiss,
    /// The panel closed.
    LauncherClosed,
    /// The panel shows the assistant: open the conversation if none is.
    Open,
    /// Send a prompt.
    Prompt(String),
    /// Stop what the agent is doing.
    Stop,
    /// Answer the agent's question with one of its options.
    Answer {
        /// The question.
        request: String,
        /// The option.
        option: String,
    },
    /// End the conversation and start a new one at the next prompt.
    Forget,
    /// Search the apps' indexes for `text`; the answer lands in `things` under `generation`.
    Things {
        /// What to find.
        text: String,
        /// Which keystroke asked.
        generation: Generation,
    },
    /// Perform an action of an app as the person asked for it (a thing's primary action).
    Perform(Box<CallRequest>),
}

/// What happens in the service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssistantEvent {
    /// The service's place on the bus changed.
    Reached(bool),
    /// The double-tap key was tapped, with what was focused.
    Tapped(FocusFacts),
    /// A summon arrived, with what was focused.
    Summoned(FocusFacts),
    /// A wait the tap machine asked for has passed.
    Elapsed,
    /// The panel closed.
    LauncherClosed,
    /// The assistant was put away.
    Dismissed,
    /// The installed manifests changed: these kinds of thing open in their apps.
    Openers(BTreeSet<Opener>),
    /// A search of the apps' indexes was sent.
    ThingsAsked(Generation),
    /// The indexed hits of a search.
    ThingsFound(Generation, Vec<Hit>),
    /// Hits an app answered late.
    ThingsLate(Generation, Vec<Hit>),
    /// A search could not be answered.
    ThingsFailed(Generation),
    /// The agents installed.
    Agents(Vec<Agent>),
    /// Something happened in the conversation.
    Conversation(ConversationEvent),
}

/// What happens in the conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversationEvent {
    /// A session with this agent is being opened.
    Opening(String),
    /// The session is open.
    Opened,
    /// The person sent this prompt.
    Prompted(String),
    /// The agent's update.
    Update(Change),
    /// The agent asks whether it may go ahead.
    Asked(Permission),
    /// The question was answered.
    Answered,
    /// The turn is over; the sentence says why when it failed.
    TurnEnded(Option<String>),
    /// The session is gone or could not be opened; the sentence says why when it is not the
    /// person's doing.
    Closed(Option<String>),
}
