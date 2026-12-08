//! How an agent's changes are handled: its mode, and the three rows that say what each
//! mode does without asking. The words are the settings words (`agent.auto.inside`, ...), so the
//! wire, the settings file and the policy files read the same ones.

use crate::review::Strictness;
use serde::{Deserialize, Serialize};

/// How an agent's changes are handled.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// It does what you allowed and asks before sending or deleting.
    #[default]
    Auto,
    /// It asks before every change, for when you are watching.
    Manual,
}

impl From<Strictness> for Mode {
    fn from(strictness: Strictness) -> Self {
        match strictness {
            Strictness::AskMore => Mode::Manual,
            Strictness::Default | Strictness::TrustMore => Mode::Auto,
        }
    }
}

impl Mode {
    /// How strict the mode is: Manual asks the most, Auto the usual.
    #[must_use]
    pub fn strictness(self) -> Strictness {
        match self {
            Mode::Auto => Strictness::Default,
            Mode::Manual => Strictness::AskMore,
        }
    }

    /// The word the wire, the settings and the policy files use.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Mode::Auto => "auto",
            Mode::Manual => "manual",
        }
    }
}

/// What a row of a mode does: it goes ahead (`Runs`) or it asks (`Asks`).
///
/// Used for changes it can undo, for mail and messages that leave this
/// computer, and for things that cannot be brought back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AskOrRun {
    /// It goes ahead.
    Runs,
    /// It asks.
    Asks,
}

impl AskOrRun {
    /// The word the settings and the policy files use.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            AskOrRun::Runs => "runs",
            AskOrRun::Asks => "asks",
        }
    }
}

/// What one mode does without asking: the three rows of its section in Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ModeRows {
    /// Changes it can undo.
    pub inside: AskOrRun,
    /// Sending.
    pub send: AskOrRun,
    /// Deleting.
    pub delete: AskOrRun,
}

impl ModeRows {
    /// The rows Auto starts with.
    pub const AUTO: ModeRows = ModeRows {
        inside: AskOrRun::Runs,
        send: AskOrRun::Asks,
        delete: AskOrRun::Asks,
    };

    /// The rows Manual starts with.
    pub const MANUAL: ModeRows = ModeRows {
        inside: AskOrRun::Asks,
        send: AskOrRun::Asks,
        delete: AskOrRun::Asks,
    };
}

/// The rows of both modes, as the configuration holds them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RowSets {
    /// Auto's.
    pub auto: ModeRows,
    /// Manual's.
    pub manual: ModeRows,
}

impl Default for RowSets {
    fn default() -> Self {
        Self {
            auto: ModeRows::AUTO,
            manual: ModeRows::MANUAL,
        }
    }
}

impl RowSets {
    /// The rows of `mode`.
    #[must_use]
    pub fn of(&self, mode: Mode) -> ModeRows {
        match mode {
            Mode::Auto => self.auto,
            Mode::Manual => self.manual,
        }
    }
}
