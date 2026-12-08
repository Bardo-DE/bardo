//! The capability vocabulary (design/31 §2): a closed set, versioned as a whole, what an
//! account offers ([`Offer`], [`Claim`], with their [`Provenance`]) and the effective set once the
//! person's switches are applied ([`effective`]). Pure values; no I/O.

mod agent;
mod agent_login;
mod ai;
mod effective;
#[cfg(test)]
mod fixtures;
mod kinds;
mod mail;
mod offer;
mod photos;
mod pim;
mod storage;
mod sync_kinds;
mod terms;
mod vocab;

pub use agent::{AgentCap, AgentProgram, EnvName};
pub use agent_login::{LoginFault, LoginOutcome, LoginRequestId};
pub use ai::{LlmCap, LlmFeature, LlmWire};
pub use effective::{KindToggle, effective};
pub use kinds::{Capability, CapabilityKind, Service, service};
pub use mail::{IdentityCap, LabelModel, MailCap, MailTransport};
pub use offer::{AbsentReason, Claim, Offer, Provenance, Subject, offers};
pub use photos::{Albums, LibraryRead, PhotosCap};
pub use pim::{NotesCap, NotesTransport, PimCap, PimTransport};
pub use storage::{HashKind, StorageCap, StorageScope};
pub use sync_kinds::{KeyValueCap, PushCap, PushChannel};
pub use terms::{Access, Ask, Delta, present, reported};
pub use vocab::VocabVersion;
