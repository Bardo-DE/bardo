//! The key table: every `agent.*` key of design/22 section 3.27, its rule and where its value
//! goes. One row per schema row (`dist/settings/actions.settings.toml`); the tests hold the two
//! tables to each other, so a row without a reader or a reader without a row fails.

use crate::AgentSettings;
use settings_store::rules::{RuleKey, toggle, word};

/// The start mode and the six rows of the two modes.
fn mode_keys() -> Vec<RuleKey<AgentSettings>> {
    let inside: &[&str] = &["runs", "asks"];
    let ask_or_runs: &[&str] = &["asks", "runs"];
    vec![
        word("agent.start_mode", &["auto", "manual"], |s, w| {
            s.agent.set_word("agent.start_mode", w)
        }),
        word("agent.auto.inside", inside, |s, w| {
            s.agent.set_word("agent.auto.inside", w)
        }),
        word("agent.auto.send", ask_or_runs, |s, w| {
            s.agent.set_word("agent.auto.send", w)
        }),
        word("agent.auto.delete", ask_or_runs, |s, w| {
            s.agent.set_word("agent.auto.delete", w)
        }),
        word("agent.manual.inside", inside, |s, w| {
            s.agent.set_word("agent.manual.inside", w)
        }),
        word("agent.manual.send", ask_or_runs, |s, w| {
            s.agent.set_word("agent.manual.send", w)
        }),
        word("agent.manual.delete", ask_or_runs, |s, w| {
            s.agent.set_word("agent.manual.delete", w)
        }),
    ]
}

/// Every key, in the order the schema lists them.
pub(crate) fn table() -> Vec<RuleKey<AgentSettings>> {
    let mut keys = mode_keys();
    keys.extend(rest());
    keys
}

fn rest() -> Vec<RuleKey<AgentSettings>> {
    vec![
        toggle("agent.mcp.expose", |s, on| s.expose = on),
        toggle("agent.acp.agents", |s, on| s.agents = on),
    ]
}
