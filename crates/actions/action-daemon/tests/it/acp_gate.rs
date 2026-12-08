//! The host of an outside coding agent (`org.bardo.AcpAgent`) holds its role only while
//! `agent.acp.agents` is on. The name is usually unowned (the feature is off by default), so
//! without the gate any process of the person could take it and play the host.

use crate::support::world::*;
use action_client::Transport;
use action_daemon::{AcpGate, ActiondConfig};
use action_vocab::CallerRole;
use action_wire::{IntentsReply, IntentsRequest, WireRefusal};
use permission_core::ACP_AGENT_APP;
use std::collections::BTreeMap;

fn host_config() -> ActiondConfig {
    ActiondConfig {
        roles: BTreeMap::from([(CallerRole::AcpAgent, vec![app(ACP_AGENT_APP)])]),
        ..ActiondConfig::empty()
    }
}

fn refused(reply: &IntentsReply) -> bool {
    *reply == IntentsReply::Refused(WireRefusal::NotAllowed)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_agent_host_name_plays_its_role_only_while_the_agents_setting_is_on() {
    let gate = AcpGate::shut();
    let world = World::serving_gated(
        mail_router(),
        host_config(),
        "test-runner.service",
        gate.clone(),
    )
    .await;
    let (host, _keep) = world.client(&[ACP_AGENT_APP]).await;
    let mut seen = Vec::new();
    for agents in [false, true, false] {
        gate.set_agents(agents);
        let reply = host.call(IntentsRequest::Manifests).await.expect("a reply");
        seen.push(refused(&reply));
    }
    assert_eq!(
        seen,
        [true, false, true],
        "the next call follows the setting"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn other_names_do_not_wait_on_the_setting() {
    let world = World::serving_gated(
        mail_router(),
        ActiondConfig::shipped().expect("shipped"),
        "test-runner.service",
        AcpGate::shut(),
    )
    .await;
    let (shell, _keep) = world.client(&["org.bardo.Shell"]).await;
    let reply = shell
        .call(IntentsRequest::Manifests)
        .await
        .expect("a reply");
    assert!(!refused(&reply));
}
