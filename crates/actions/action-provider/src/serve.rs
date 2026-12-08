//! Serving an app's provider on its own bus name.

use crate::bus::{serve_on, until_closed};
use crate::error::ServeError;
use crate::provider::{ContextSource, IntentProvider};

/// Serves `org.bardo.IntentProvider1` for `provider` on the app's activatable bus name (the
/// manifest's app) on the session bus, until the connection closes.
///
/// The router calls it only after checking that the name's owner derives to the same `AppId`; every
/// member refuses any caller that is not actiond.
///
/// # Errors
///
/// Returns `ServeError::Bus` when the session bus cannot be reached or refuses the export, and
/// `ServeError::Taken` when another process already owns the app's bus name.
pub async fn serve<P, C>(provider: P, context: C) -> Result<(), ServeError>
where
    P: IntentProvider + 'static,
    C: ContextSource + 'static,
{
    let connection = action_dbus::BusConnection::session().await?;
    serve_on(&connection, provider, context).await?;
    until_closed(&connection).await;
    Ok(())
}
