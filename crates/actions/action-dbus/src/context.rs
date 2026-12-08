//! `org.bardo.Intents1.Context`: what the person is looking at.

use zbus::fdo;

/// The caller's side.
#[zbus::proxy(
    interface = "org.bardo.Intents1.Context",
    default_service = "org.bardo.Intents1",
    default_path = "/org/bardo/Intents1"
)]
pub trait Context {
    /// The context in the window of `app` (an app name): `Result<ContextSnapshot, CallRefusal>` JSON.
    fn current(&self, app: &str) -> zbus::Result<String>;
}

/// The daemon's side.
#[derive(Debug, Default)]
pub struct ContextSkeleton;

#[zbus::interface(name = "org.bardo.Intents1.Context")]
impl ContextSkeleton {
    #[expect(
        clippy::unused_self,
        reason = "a zbus interface method takes `&self` whether or not it reads it"
    )]
    fn current(&self, app: String) -> fdo::Result<String> {
        let _ = (app,);
        Err(crate::introspect::frozen())
    }
}
