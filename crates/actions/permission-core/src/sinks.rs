//! The integrity of the places an argument goes to, and what a caller has seen.

use provenance::Integrity;
use serde::{Deserialize, Serialize};

/// The integrity of each sink an argument feeds: what the untrusted-sink rule reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SinkIntegrity {
    /// The recipient.
    pub recipient: Integrity,
    /// The destination.
    pub destination: Integrity,
    /// The body.
    pub body: Integrity,
    /// The path.
    pub path: Integrity,
}

/// What a caller has seen: computed by the router, never reported by an agent.
///
/// It only grows. *Private* means the router delivered a value with `Private` or `Secret`
/// confidentiality. *Untrusted* means a value with `Untrusted` integrity reached the agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SessionSaw {
    /// Private or secret data.
    pub private: bool,
    /// Untrusted content.
    pub untrusted: bool,
}
