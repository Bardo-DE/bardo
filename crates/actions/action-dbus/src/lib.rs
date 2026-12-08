//! The actions service's D-Bus API: `org.bardo.Intents1` (the router, split into interfaces), the per-app
//! `org.bardo.IntentProvider1` and the shell's `org.bardo.Confirm1`. Each interface is declared
//! twice from one table: a proxy trait for callers and a skeleton for the daemons, whose
//! introspection is the checked-in `dbus/*.xml` (see `tests/it/introspection.rs`). Bodies are the
//! JSON of the named `action-core` type in an `s` argument; the caller's identity is derived from
//! the connection and never sent. Signatures only: every skeleton method answers `NotSupported`.
//!
//! `org.bardo.IntentReach1` (`reach`) rides on a provider's `IntentProvider1` object: which of its
//! actions are on now.

pub mod callers;
mod confirm;
mod context;
mod control;
mod error;
mod index;
mod introspect;
mod names;
mod provider;
mod reach;
mod registry;
mod request;
pub mod roles;
mod run;
mod search;

/// The vardict type of an `options` argument: the accounts service's, shared on every call that
/// starts work.
pub use account_dbus::Details;
pub use confirm::{ConfirmProxy, ConfirmSkeleton};
pub use context::{ContextProxy, ContextSkeleton};
pub use control::{ControlProxy, ControlSkeleton};
pub use error::IntentsError;
pub use index::{IndexProxy, IndexSkeleton};
pub use introspect::{Bus, introspection};
pub use names::{
    CONFIRM_BUS, CONFIRM_PATH, INTENTS_BUS, INTENTS_PATH, OPTION_ACTIVATION, OPTION_WATCH,
    PROVIDER_PATH, request_path,
};
pub use provider::{IntentProviderProxy, IntentProviderSkeleton};
pub use reach::{IntentReachProxy, ReachNow, ReachServer};
pub use registry::{RegistryProxy, RegistrySkeleton};
pub use request::{RequestProxy, RequestSkeleton};
pub use run::{RunProxy, RunSkeleton};
pub use search::{SearchProxy, SearchSkeleton};
/// The session-bus connection transports and daemons hold.
pub use zbus::Connection as BusConnection;
