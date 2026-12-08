//! The ways of signing in an agent lists when it starts.

use std::collections::BTreeMap;

/// What the agent asks to be run for a way of signing in that needs a terminal.
///
/// Arguments are appended to its usual command, and variables set over its usual ones. Both
/// are the agent's own words, passed on as given.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TerminalLogin {
    /// Arguments to append to the agent's command.
    pub args: Vec<String>,
    /// Variables to set over the agent's own.
    pub env: BTreeMap<String, String>,
}

/// How a way of signing in is carried out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignInHow {
    /// The agent signs itself in when it is asked to.
    Agent,
    /// The person signs in in a terminal window that runs the agent.
    Terminal(TerminalLogin),
}

/// One way of signing in, as the agent lists it: its id, and the name it gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignInWay {
    /// The id the agent knows it by.
    pub id: String,
    /// Its name, in the agent's own words ("Sign in with Claude account").
    pub name: String,
    /// How it is carried out.
    pub how: SignInHow,
}
