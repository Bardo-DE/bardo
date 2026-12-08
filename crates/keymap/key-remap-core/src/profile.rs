//! What a chord becomes: triggers, strokes, actions and the profiles that hold them.

mod action;
mod chord;
mod model;
mod name;
mod profiles;
#[cfg(test)]
mod tests;
mod unknown;

pub use action::{Hold, RuleAction};
pub use chord::{ChordError, Stroke, Trigger};
pub use model::{ModMap, Profile};
pub use name::{NameError, ProfileName};
pub use profiles::Profiles;
pub use unknown::{UnknownNotice, Unknowns};
