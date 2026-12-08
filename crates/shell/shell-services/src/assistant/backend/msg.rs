//! What the assistant service's tasks tell its loop.

use agent_acp_dbus::AgentSessionProxy;
use shell_model::assistant::AssistantEvent;

/// What the loop's tasks tell it.
pub(super) enum Msg {
    /// Something happened: step it.
    Event(AssistantEvent),
    /// The conversation's session is open: this is where prompts go.
    Session(AgentSessionProxy<'static>),
}
