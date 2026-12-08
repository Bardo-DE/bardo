//! The actions service's settings (design/22 section 3.27): the `agent.*` keys the Settings app writes to
//! `$XDG_CONFIG_HOME/actions/settings.toml`, the schema it draws them from, and the lenient reader
//! the daemons share. A bad value falls back per key and is reported; the file is never fatal.
//! Everything here is a pure function of text (and of what a caller says about the records beside
//! the agents); `action-settings-fs` finds and reads and writes the files, and the live watch is
//! the daemon's (actiond).

mod agents;
mod keys;
mod read;
#[cfg(test)]
mod tests;

use action_core::AgentConfig;

pub use agents::{
    AddError, AgentChoice, AgentRecords, AgentRow, Agents, Availability, ChoiceError, Found, KNOWN,
    KnownAgent, ModelState, NewAgent, Offers, Pick, REFRESH_PROGRAM, RefreshRequest, SignInState,
    Source, dirs_of, edit_agent_add, edit_agent_choice, edit_agent_remove, find_known, read_agents,
    unlisted,
};
pub use read::read;

/// The schema the actions service ships for its settings (design/22 section 9.2).
pub const SCHEMA: &str = include_str!("../../dist/settings/actions.settings.toml");

/// The file the settings live in, under the configuration directory.
pub const SETTINGS_FILE: &str = "actions/settings.toml";

/// Every value of the file, typed: what the router reads, and whether the MCP edge is on and
/// outside coding agents may run.
///
/// The file stores the two switches as TOML `true` / `false`. Both are off by default: an edge
/// that was never switched on serves nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AgentSettings {
    /// The proposed values, with the person's choices in them.
    pub agent: AgentConfig,
    /// `agent.mcp.expose`: whether external MCP clients may use the registry's offered actions.
    pub expose: bool,
    /// `agent.acp.agents`: whether the actions service may run outside coding agents.
    pub agents: bool,
}

impl AgentSettings {
    /// The settings of a machine with no file: `agent`'s values, the edge off.
    #[must_use]
    pub fn over(agent: AgentConfig) -> Self {
        Self {
            agent,
            expose: false,
            agents: false,
        }
    }
}

impl Default for AgentSettings {
    fn default() -> Self {
        Self::over(AgentConfig::default())
    }
}
