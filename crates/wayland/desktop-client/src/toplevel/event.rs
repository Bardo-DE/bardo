//! What the toplevel protocols report.

use super::flags::ToplevelFlags;
use crate::keys::ToplevelKey;
use crate::names::{OutputName, ToplevelIdentifier};

/// One property of a toplevel changing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToplevelChange {
    /// The stable identifier (`ext_foreign_toplevel_handle_v1.identifier`).
    Identifier(ToplevelIdentifier),
    /// The title.
    Title(String),
    /// The app id.
    AppId(String),
    /// Now on this output.
    OutputEntered(OutputName),
    /// No longer on this output.
    OutputLeft(OutputName),
    /// The whole state set.
    Flags(ToplevelFlags),
    /// The parent, or none.
    Parent(Option<ToplevelKey>),
}

/// A toplevel event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToplevelEvent {
    /// A handle appeared.
    Opened(ToplevelKey),
    /// A property changed; takes effect for readers at the next `Done`.
    Changed {
        /// The toplevel.
        key: ToplevelKey,
        /// What changed.
        change: ToplevelChange,
    },
    /// The compositor finished a batch of changes (`done`).
    Done(ToplevelKey),
    /// The toplevel is gone (`closed`).
    Closed(ToplevelKey),
}
