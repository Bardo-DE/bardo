//! What our desktop does with the chord keymap's standard actions.
//!
//! The chord keymap (`keymap`) is portable: it knows no desktop. This crate holds the one table
//! that says which of its standard actions the desktop handles itself and who carries each out,
//! so Settings and the compositor read the same facts without either linking the other or the
//! key remapper.

mod handled;

pub use handled::{Handler, handled_actions, handler};
