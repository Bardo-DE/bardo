//! What an agent session yields while a turn runs: the agent's own `session/update`s as the SDK
//! types them, the permission requests it puts to the person, and the end of the turn.

use agent_client_protocol::schema::v1::{RequestPermissionRequest, SessionUpdate};
use permission_core::BreakerTrip;

/// One thing that happened in the turn in progress; the last is always `TurnEnded`.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// What the agent reports: its words, thoughts, plan and tool calls. A display record,
    /// trusted for nothing.
    Update(Box<SessionUpdate>),
    /// The agent asks the person whether a tool of its own may run. The person's answer goes
    /// back with `AcpSession::answer_permission`, naming `request`.
    Permission {
        /// The number to answer with.
        request: u64,
        /// The request as the agent sent it; its options are the agent's own words.
        ask: Box<RequestPermissionRequest>,
    },
    /// The turn is over.
    TurnEnded(TurnEnd),
}

/// How a turn ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnEnd {
    /// The answer is complete.
    Done,
    /// It could not be completed.
    Failed,
    /// The agent declined.
    Refused,
    /// The person cancelled it.
    Cancelled,
    /// The router's breaker tripped: the turn stopped and waits for the person.
    Paused(BreakerTrip),
}
