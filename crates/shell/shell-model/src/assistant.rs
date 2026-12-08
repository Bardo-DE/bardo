//! The assistant: where a summon goes, the conversation with the agent the person chose, and
//! the things the apps index.
//!
//! The pure half of the assistant service. [`Tap`] and [`Summon`] are timed [`Machine`]s on the
//! UI kit's clock (the service owns and steps them); [`Conversation`] is what the panel draws of
//! the talk with the agent; [`step`] keeps the published [`Assistant`]. `shell-services` does the
//! bus.
//!
//! [`Machine`]: base_machine::machine::Machine

mod command;
mod conversation;
mod model;
mod openers;
mod step;
mod summon;
mod tap;

pub use command::{AssistantCommand, AssistantEvent, AssistantParams, ConversationEvent};
pub use conversation::{
    Change, Conversation, Entry, Permission, PermissionOption, Phase, PlanItem, PlanStatus,
    ToolCall, ToolStatus,
};
pub use model::{Agent, Assistant, Lookup, LookupPhase, Opener};
pub use openers::openers_of;
pub use step::{step, wake};
pub use summon::{FocusFacts, LauncherOrigin, Summon, SummonIn, SummonOut};
pub use tap::{Tap, TapIn, TapOut, TapParams};

/// The assistant as a service.
#[derive(Debug)]
pub enum AssistantService {}

impl crate::service::Service for AssistantService {
    const NAME: &'static str = "assistant";
    type State = Assistant;
    type Command = AssistantCommand;
}
