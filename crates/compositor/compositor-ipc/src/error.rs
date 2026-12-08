//! Why an IPC request failed.

/// Why an IPC request failed.
#[derive(Debug, thiserror::Error)]
pub enum IpcError {
    /// A line of the inject or wait grammar did not parse.
    #[error("bad line: {0}")]
    BadLine(String),
    /// The bus refused.
    #[error("bus: {0}")]
    Bus(String),
    /// A `Connect` call named a role that is not `shell` or `portal`.
    #[error("not a connection role: {0:?}")]
    BadRole(String),
}
