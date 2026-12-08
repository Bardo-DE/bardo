//! The seams the router reaches the outside through, as traits and plain values only.
//! Implementations live elsewhere (the daemon, the fakes).

use crate::AuditRecord;

/// Why a call to an app got no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, thiserror::Error)]
pub enum LinkError {
    /// The app is not running and could not be started.
    #[error("unavailable")]
    Unavailable,
    /// It did not answer in time.
    #[error("timed out")]
    Timeout,
    /// It answered something that is not the protocol.
    #[error("malformed answer")]
    Malformed,
}

/// Where the router puts what it records: the journal, as the router sees it.
pub trait EventSink: Send + Sync {
    /// Appends one record: never content.
    fn append(&self, record: AuditRecord);
}
