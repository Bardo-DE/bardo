//! The router, pure over its seams. It owns the rules that make an outside agent safe to run:
//! who may call what (`auth`), the order in which a call is refused or let through (the pure
//! steps of `action-gate`, driven by `perform`, `prepare` and `finish`) and the order of every
//! request through the seams the daemon passes in. What it remembers and shows (the sessions, the
//! undo journal, the registry) is `action-context`. `Router` ties them to the seams (`seams`).
//!
//! No clock, bus, file or runtime is reached here; the daemon (`actiond`) passes them in.
//!
//! A router over the neutral fake apps, asked what is installed (any caller may ask):
//!
//! ```
//! # #[tokio::main(flavor = "current_thread")]
//! # async fn main() -> Result<(), Box<dyn std::error::Error>> {
//! use action_core::AgentConfig;
//! use action_vocab::CallerRole;
//! use action_wire::{CallerId, IntentsReply, IntentsRequest};
//! use action_fake::fake_router;
//! use account_core::{AppId, AppName, Isolation};
//! use std::collections::BTreeSet;
//!
//! let router = fake_router(AgentConfig::default())?;
//! let caller = CallerId {
//!     app: AppId {
//!         name: AppName::parse("org.bardo.Shell")?,
//!         isolation: Isolation::Unsandboxed,
//!     },
//!     roles: BTreeSet::from([CallerRole::Launcher]),
//! };
//! let reply = router.handle(&caller, IntentsRequest::Manifests).await;
//! assert!(matches!(reply, IntentsReply::Manifests(ref all) if !all.is_empty()));
//! # Ok(()) }
//! ```

mod assess;
mod auth;
mod control;
mod dryrun;
mod finish;
mod limits;
mod mode;
mod perform;
mod perform_call;
mod perform_sheet;
mod prepare;
mod related;
mod router;
mod seams;
mod search;
mod standing;
mod taint;
mod terminal;
mod watch;

pub use auth::{acting_role, permits};
pub use router::Router;
pub use seams::{AppFault, AppLink, GrantStore, Seams};
pub use watch::{Queue, Watch};
