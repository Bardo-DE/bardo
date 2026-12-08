//! `org.bardo.Agent1` and `org.bardo.AgentSession1` as proxies for callers.

use zbus::zvariant::OwnedObjectPath;

/// The caller's side of `org.bardo.Agent1`.
#[zbus::proxy(
    interface = "org.bardo.Agent1",
    default_service = "org.bardo.Agent",
    default_path = "/org/bardo/Agent"
)]
pub trait Agent {
    /// The installed agents, as `(agent id, display name)`.
    fn agents(&self) -> zbus::Result<Vec<(String, String)>>;
    /// Starts or reuses the agent `agent` and opens a session in the working directory `cwd`;
    /// answers the session object's path.
    fn open(&self, agent: &str, cwd: &str) -> zbus::Result<OwnedObjectPath>;
}

/// The caller's side of one session object (`/org/bardo/Agent/session/<n>`).
#[zbus::proxy(
    interface = "org.bardo.AgentSession1",
    default_service = "org.bardo.Agent"
)]
pub trait AgentSession {
    /// Sends one prompt with a single text block. The call returns when the agent's turn ends
    /// (the answer to the prompt request); updates and permission requests arrive as signals
    /// meanwhile. Give this call no short timeout.
    fn prompt(&self, text: &str) -> zbus::Result<()>;
    /// Cancels the running prompt.
    fn cancel(&self) -> zbus::Result<()>;
    /// Replies to a permission request: `request` is the id from `ask`, `option` one of the
    /// request's option ids.
    fn answer(&self, request: &str, option: &str) -> zbus::Result<()>;
    /// Closes the session.
    fn close(&self) -> zbus::Result<()>;
    /// One session update as JSON: agent messages, thoughts, tool calls, tool call updates, plan.
    #[zbus(signal)]
    fn update(&self, update: &str) -> zbus::Result<()>;
    /// One permission request as JSON, with the id to answer it by.
    #[zbus(signal)]
    fn ask(&self, request: &str, json: &str) -> zbus::Result<()>;
    /// The session ended; `reason` says why in a few words.
    #[zbus(signal)]
    fn ended(&self, reason: &str) -> zbus::Result<()>;
}
