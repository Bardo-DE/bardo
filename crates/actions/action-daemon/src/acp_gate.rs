//! Whether the well-known name `org.bardo.AcpAgent`, the host of an outside coding agent, is
//! anybody. `dist/actiond.toml` lists it with the `acp_agent` role, but the process that owns it
//! exists only while `agent.acp.agents` is `on`. While the setting is off the name is usually
//! unowned, so any process of the person could take it and play that role. The gate closes that:
//! [`Peers`](crate::Peers) drops the name from a connection's facts unless the setting is on, read
//! at each call, so a flip of the setting changes the next call and nothing is cached.
//!
//! This only narrows the exposure while the feature is off. Identity stays advisory for processes
//! of the same user (see `peer.rs`): with the setting on, any of them can still own the name.

use account_core::AppName;
use std::sync::Arc;
use tokio::sync::watch;

/// The settings as last read, shared by the settings watch (which sets them) and the peers (which
/// read them).
#[derive(Debug, Clone)]
pub struct AcpGate {
    agents: Arc<watch::Sender<bool>>,
}

impl AcpGate {
    /// A gate that is shut: the name is nobody. What a daemon that never read the setting uses.
    #[must_use]
    pub fn shut() -> Self {
        Self {
            agents: Arc::new(watch::channel(false).0),
        }
    }

    /// Puts a newly read `agent.acp.agents` in force for the next call.
    pub fn set_agents(&self, agents: bool) {
        self.agents.send_replace(agents);
    }

    /// `agent.acp.agents` now.
    #[must_use]
    pub fn agents(&self) -> bool {
        *self.agents.borrow()
    }

    /// Whether a connection owning `name` keeps it: every name but the agent host's always; the
    /// agent host's only while `agent.acp.agents` is on.
    pub(crate) fn keeps(&self, name: &AppName) -> bool {
        match name.as_str() {
            permission_core::ACP_AGENT_APP => self.agents(),
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(text: &str) -> AppName {
        AppName::parse(text).expect("name")
    }

    #[test]
    fn only_the_agent_host_waits_on_its_setting() {
        let gate = AcpGate::shut();
        let host = name(permission_core::ACP_AGENT_APP);
        assert!(!gate.keeps(&host));
        assert!(gate.keeps(&name("org.bardo.Shell")));
        gate.set_agents(true);
        assert!(gate.keeps(&host));
        gate.set_agents(false);
        assert!(!gate.keeps(&host));
    }
}
