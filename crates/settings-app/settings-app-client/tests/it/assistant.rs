//! The Assistant page's list: read once from the host, or why it could not be.

use crate::support::builder;
use settings_app_client::Pane;
use settings_app_model::{Absence, AgentChoice, AgentsState};
use settings_app_system::assistant::FakeAssistant;
use std::sync::Arc;

#[tokio::test]
async fn the_installed_assistants_are_listed_in_the_hosts_order() {
    let link = FakeAssistant::listing(&[("claude", "Claude Code"), ("codex", "Codex")]);
    let client = builder().with_assistant(Arc::new(link)).build();
    let assistant = client.assistant();

    assistant.watch().await;

    let AgentsState::Ready(agents) = assistant.live().state() else {
        panic!("the list is there");
    };
    let ids: Vec<&str> = agents.iter().map(|agent| agent.id.as_str()).collect();
    assert_eq!(ids, ["claude", "codex"]);
    assert_eq!(
        agents[0],
        AgentChoice {
            id: "claude".to_owned(),
            name: "Claude Code".to_owned()
        }
    );
}

#[tokio::test]
async fn a_host_that_is_not_there_is_said_so() {
    let link = FakeAssistant::missing(Absence::NotRunning);
    let client = builder().with_assistant(Arc::new(link)).build();
    let assistant = client.assistant();

    assistant.watch().await;

    assert_eq!(
        assistant.live().state(),
        AgentsState::Unavailable(Absence::NotRunning)
    );
}
