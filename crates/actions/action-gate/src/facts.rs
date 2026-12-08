//! The facts the router gathers for Cedar before it asks: the kill switch, the limits and the
//! taint.
//!
//! Each is computed here from the router's state and reaches the policy only as a context value;
//! the refusal they bring about is Cedar's ruling.

use action_core::{KillSwitch, halted};
use permission_core::Limited;
use permission_policy::{HaltFact, LimitFact};
use provenance::{Effect, SpaceId, SpaceScope};

/// What the stateful parts of the router say about one call, before Cedar rules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunFacts {
    /// Whether the call's Space is halted.
    pub halt: HaltFact,
    /// The scope a refusal for the halt names.
    pub scope: SpaceScope,
    /// The strongest limit that covers it.
    pub limit: LimitFact,
}

fn scope_of(space: &SpaceId, switch: &KillSwitch) -> SpaceScope {
    match switch.all {
        action_core::Halt::Halted { .. } => SpaceScope::Any,
        action_core::Halt::Running => SpaceScope::Only(space.clone()),
    }
}

fn limit_fact(limited: &Limited) -> LimitFact {
    match limited {
        Limited::Free => LimitFact::Free,
        Limited::Ask(_) => LimitFact::Ask,
        Limited::Never(_) => LimitFact::Never,
    }
}

/// The kill switch and the limits for a call in `space`.
#[must_use]
pub fn run_facts(kill: &KillSwitch, space: &SpaceId, limited: &Limited) -> RunFacts {
    RunFacts {
        halt: halted(kill, space).map_or(HaltFact::Running, |_| HaltFact::Halted),
        scope: scope_of(space, kill),
        limit: limit_fact(limited),
    }
}

/// A session that read untrusted content is tainted for any call that changes something.
#[must_use]
pub fn taint_fact(untrusted: bool, effect: Effect) -> bool {
    untrusted && effect > Effect::Read
}
