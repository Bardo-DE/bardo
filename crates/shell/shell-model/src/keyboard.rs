//! Which keyboard profile each app wants.
//!
//! The open `ProfileSource` trait, the sources bardo-shell ships, the pure choice over them, and
//! the table of every app's choice that goes to the compositor. The compositor maps the person's
//! keys by profile and knows no apps; this is the whole desktop side of that contract
//! (`bardo_shell_v1.key_profiles_end`), and the compositor looks up the window that has the
//! keyboard.

mod choose;
mod model;
mod source;
mod table;
#[cfg(test)]
mod tests;

pub use choose::choose;
pub use model::{CategoryTable, DeclaredProfile, FocusedWindow, OwnProfiles, UserOverrides};
pub use source::{ProfileSource, keymap_aware_profile};
pub use table::KeyProfileTable;
