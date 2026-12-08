//! Toplevels: identity from `ext-foreign-toplevel-list-v1`; state, place and Space from the
//! Bardo window objects ([`crate::bardo`]).

mod event;
mod flags;
mod model;
mod reduce;
mod set;

pub use event::{ToplevelChange, ToplevelEvent};
pub use flags::{ToplevelFlag, ToplevelFlags};
pub use model::{Announcement, Toplevel};
pub(crate) use reduce::reduce_toplevels;
pub use set::Toplevels;
