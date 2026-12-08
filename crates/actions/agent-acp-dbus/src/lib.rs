//! The caller's side of `org.bardo.Agent1`: proxies and the bus name. The assistant panel in the
//! shell links this crate to talk to the agent host program (`bardo-agent`) over the session bus,
//! without the agent protocol or the process runner. Updates and permission requests travel as
//! JSON strings in the agent client protocol's own serialization; the caller decodes them with
//! the protocol's schema types.

mod proxy;

pub use proxy::{AgentProxy, AgentSessionProxy};

/// The bus name the agent host owns.
pub const AGENT_NAME: &str = "org.bardo.Agent";
/// The root object.
pub const AGENT_PATH: &str = "/org/bardo/Agent";
