//! The one protocol (design/31 §4.3): the requests an app makes of accountd and the replies, which
//! travel as D-Bus arguments (account-dbus). Pure values; no I/O.

mod ask_kind;
mod launcher_fault;
pub mod names;
mod reply;
mod request;
pub mod roles;

pub use ask_kind::AskKind;
pub use launcher_fault::LauncherWireError;
pub use reply::{AccountsReply, Refusal};
pub use request::{AccountsRequest, ParentWindow};
