//! The assistant host from memory: the assistants it lists.

use crate::fake_kit::Kit;
use settings_app_link::assistant::AssistantLink;
use settings_app_model::{Absence, AgentChoice, Work};
use std::sync::Arc;

/// A host that answers from what it was given.
#[derive(Debug, Clone)]
pub struct FakeAssistant(Arc<Kit<Vec<AgentChoice>, ()>>);

impl FakeAssistant {
    /// A host with these assistants installed, as `(id, name)`.
    #[must_use]
    pub fn listing(agents: &[(&str, &str)]) -> FakeAssistant {
        let agents = agents
            .iter()
            .map(|(id, name)| AgentChoice {
                id: (*id).to_owned(),
                name: (*name).to_owned(),
            })
            .collect();
        FakeAssistant(Kit::new(Ok(agents)))
    }

    /// No host, for this reason.
    #[must_use]
    pub fn missing(why: Absence) -> FakeAssistant {
        FakeAssistant(Kit::new(Err(why)))
    }
}

impl AssistantLink for FakeAssistant {
    fn agents(&self) -> Work<'_, Result<Vec<AgentChoice>, Absence>> {
        Box::pin(std::future::ready(self.0.standing()))
    }
}
