//! The kill switch: whether everything an agent may do is stopped, for every Space or one.

use permission_core::BreakerTrip;
use provenance::{SpaceId, UnixSeconds};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Why everything stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "v", rename_all = "snake_case")]
pub enum HaltCause {
    /// The hardware kill chord.
    KillChord,
    /// The control centre.
    ControlCentre,
    /// The stop key.
    StopKey,
    /// The breaker tripped.
    Breaker(BreakerTrip),
}

/// Whether a scope is running.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "v", rename_all = "snake_case")]
pub enum Halt {
    /// Running.
    Running,
    /// Stopped since then, for this cause.
    Halted {
        /// When.
        since: UnixSeconds,
        /// Why.
        by: HaltCause,
    },
}

/// The global halt and the per-Space halts. A global halt overrides every Space.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KillSwitch {
    /// Every Space.
    pub all: Halt,
    /// One Space at a time.
    pub spaces: BTreeMap<SpaceId, Halt>,
}

/// The cause the Space is halted for, if it is: the global halt first.
#[must_use]
pub fn halted(switch: &KillSwitch, space: &SpaceId) -> Option<HaltCause> {
    let cause = |h: &Halt| match h {
        Halt::Running => None,
        Halt::Halted { by, .. } => Some(*by),
    };
    cause(&switch.all).or_else(|| switch.spaces.get(space).and_then(cause))
}
