//! Provenance (the shared who and what of the action router): the ids its crates name, the
//! effects, the [`Actor`] behind a call, the labels (integrity, confidentiality, source) that
//! follow data, and the receipt of a person's confirmation.
//!
//! It lives in the accounts service because the action router and the apps that offer actions
//! both need these types and neither may depend on the other. Pure and portable: serde only.
//!
//! The rule for how the `desktop` scope joins a Space's labels is [`Confidentiality::join`].

mod actor;
mod consent;
mod effect;
mod ids;
mod label;
mod scope;
mod slug;

/// Re-exported so `prov` is the one import for identity vocabulary.
pub use account_capability::AgentProgram;
pub use account_core::{AppName, DataClass, SpaceId, SpaceScope};
pub use actor::{Actor, ActorKind, Channel, SystemPart};
pub use base_time::UnixSeconds;
pub use consent::{ConfirmId, ConfirmReceipt, InputProof};
pub use effect::Effect;
pub use ids::{ActionName, ClientName, EntityId, EntityKey, EntityKind, SessionId};
pub use label::{Confidentiality, Integrity, Label, Labelled, Source};
