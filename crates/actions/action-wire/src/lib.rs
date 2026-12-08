//! The wire of the actions service's `org.bardo.Intents1` and the shapes that ride on it: every request and
//! reply, the bodies they carry, who is calling (`CallerId`, over the roles of `action-vocab`) and which member a
//! request is (`Member`). Nothing here sends or receives: a transport carries these values as JSON.
//!
//! Pure and portable: serde only. Sits above `action-core`, the vocabulary the bodies hold.

mod bodies;
mod caller;
mod member;
mod reply;
mod request;

pub use bodies::{Envelope, JournalFilter, UndoReport, WireRefusal};
pub use caller::{CallerId, is_terminal_scope};
pub use member::Member;
pub use reply::IntentsReply;
pub use request::IntentsRequest;
