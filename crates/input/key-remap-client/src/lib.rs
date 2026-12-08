//! A program's end of the key remap.
//!
//! - [`KeyRemapSource`]: this desktop's `keymap::KeymapSource`. It lays the chord keymap's conventions
//!   for our desktop, the desktop's own bindings ([`system_bindings`]) and the machine's and the
//!   person's keymap files over each other, and tells the program when either file changes.
//!
//! No keymap noun is defined here; every action, chord and keymap is the chord keymap's.
#![expect(
    missing_docs,
    reason = "lints baseline: this crate documents its public items when its domain is refactored (plan phases 3-7)"
)]

mod bounded;
mod fallback;
mod source;
mod system;
mod watch;

pub use source::{KeyRemapSource, Layer, Origin};
pub use system::system_bindings;
