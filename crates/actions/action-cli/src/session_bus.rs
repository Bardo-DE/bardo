//! The desktop's bus: actiond, on the session bus.

use action_client::{DbusTransport, Intents, TransportError};

/// The session bus.
#[derive(Debug, Clone, Copy)]
pub struct SessionBus;

impl SessionBus {
    /// Connects to actiond. A connection is made only when a command needs it.
    ///
    /// # Errors
    ///
    /// Returns [`TransportError`] when the request got no reply.
    pub async fn intents(&self) -> Result<Intents<DbusTransport>, TransportError> {
        DbusTransport::connect().await.map(Intents::over)
    }
}
