//! Our own rules for the Agent Client Protocol, and nothing else.
//! Pure: no connection, no tokio, no file system, no clock, no wording. The wire types are the
//! official `agent-client-protocol` SDK's (`schema` only); the connection is agent-acp-host's.
//!
//! - `confine`: file calls reach the session's working directory only, links and secrets
//!   included, before any call exists.
//! - `tool_req`, `names`, `call`: an agent's request is checked and becomes a formed
//!   `AgentCall`, named as an action of the `org.bardo.AcpAgent` pseudo-app.
//! - `court`: the seam through which the router rules on the agent's calls.
//! - `taint`: what the agent says it did is trusted for nothing, except that what it brought in
//!   taints the session.
//! - `strikes`: how many refusals end an agent's turn.
//! - `cause`: why an agent could not be started or used, and the step that failed.
//! - `command_deadline`: how long a terminal command may run.
//! - `fault`: the protocol errors the host answers the agent with.

pub mod call;
pub mod cause;
pub mod command_deadline;
pub mod confine;
pub mod court;
pub mod fault;
pub mod names;
pub mod strikes;
pub mod taint;
pub mod tool_req;
