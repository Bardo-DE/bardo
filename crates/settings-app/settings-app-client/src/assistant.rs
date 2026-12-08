//! The Assistant page's list of the assistants installed, read once when the page is shown.

use crate::live::Live;
use crate::pane::pane;
use settings_app_link::assistant::AssistantLink;
use settings_app_model::AgentsState;
use std::sync::Arc;

/// The assistants' handle: cheap to clone, one live value behind it.
#[derive(Debug, Clone)]
pub struct Assistant {
    link: Arc<dyn AssistantLink>,
    live: Live<AgentsState>,
}

pane!(Assistant, AgentsState, follow);

impl Assistant {
    pub(crate) fn over(link: Arc<dyn AssistantLink>) -> Assistant {
        Assistant {
            link,
            live: Live::default(),
        }
    }

    /// Reads the list once, when the pane appears.
    async fn follow(&self) {
        let found = match self.link.agents().await {
            Ok(agents) => AgentsState::Ready(agents),
            Err(absence) => AgentsState::Unavailable(absence),
        };
        self.live.update(|_| found);
    }
}
