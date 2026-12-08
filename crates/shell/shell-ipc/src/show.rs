//! The words of the panels a client opens and closes: how a panel changes, the launcher's seeded
//! open and close, the assistant's summon.
//!
//! Each panel opens on the output the daemon picks (the output under the pointer is not known to
//! the daemon), which is the first with that surface.

use base_words::Word;
use serde::{Deserialize, Serialize};

/// How a panel changes: the shortcut that flips it, or the two that set it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Word)]
#[serde(rename_all = "snake_case")]
pub enum Reveal {
    /// Open when closed, close when open.
    Toggle,
    /// Open, or stay open.
    Open,
    /// Close if open; nothing otherwise.
    Close,
}

/// The launcher's two verbs that are not an action (`bardo-shell launcher {open [--query],close}`;
/// `toggle` is the `launcher` action).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "v", rename_all = "snake_case")]
pub enum LauncherRequest {
    /// Open with `query` already typed; an empty query opens a fresh launcher.
    Open { query: String },
    /// Close if open; nothing otherwise.
    Close,
}

/// The assistant's three verbs (`bardo-shell assistant {tap,summon,dismiss}`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Word)]
#[serde(rename_all = "snake_case")]
pub enum AssistantRequest {
    /// The double-tap fired as a single tap of the key (the keyboard remapper's route B): the
    /// daemon's `Tap` machine decides whether this one is the second.
    Tap,
    /// A double-tap already detected (route A, or the compositor later).
    Summon,
    /// Put the assistant away: close the launcher it opened.
    Dismiss,
}
