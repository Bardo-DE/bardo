//! The assistant host behind the Assistant page's list of the assistants installed.

use settings_app_model::{Absence, AgentChoice, Work};
use std::fmt::Debug;

/// What the Assistant page asks of the assistant host.
pub trait AssistantLink: Debug + Send + Sync {
    /// The assistants installed, in the host's order. A host nobody owns yet is asked to start.
    fn agents(&self) -> Work<'_, Result<Vec<AgentChoice>, Absence>>;
}
