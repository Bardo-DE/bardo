//! How a dataset settles a conflict (design/31 §6.2). Mail, calendars and contacts are not here:
//! they sync by their protocols.

use serde::{Deserialize, Serialize};

/// How a dataset settles a conflict.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictRule {
    /// None can happen: the same hash is the same thing.
    Impossible,
    /// Both are kept: "name (conflict from <device>)".
    KeepBoth,
    /// The conflict object is shown in the owning app.
    ShowInApp,
}
