//! The vocabulary of gating that the wire, the audit and every crate above share: the rulings
//! of policy, the reasons to ask, the strictness the person sets and why a call is refused. The
//! logic that produces them lives in `permission-policy`; the words live here because the
//! refusals and audit records of this crate name them.

use base_ids::Count;
use provenance::Effect;
use serde::{Deserialize, Serialize};

use action_manifest::ArgSink;

/// How much asking the person wants. The router's own asking is the preset's ([`crate::Mode`]);
/// this is what the eval cases and the floor file call it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Strictness {
    /// Ask more.
    AskMore,
    /// The settled default.
    Default,
    /// Ask less inside what the person allowed.
    TrustMore,
}

/// The id of one Cedar policy (`@id("rule-of-two")`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PolicyId(pub String);

/// Why the router asks the person.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "v", rename_all = "snake_case")]
pub enum AskReason {
    /// The effect class itself (outbound, destructive).
    Effect(Effect),
    /// The agent read untrusted content.
    Tainted,
    /// The target is in another Space.
    CrossSpace,
    /// More things than the mass threshold.
    Mass(Count),
    /// First use of this app, class and Space.
    FirstUse,
    /// The call came from the terminal (`bardo-do`): a terminal cannot tell the person from an
    /// agent typing in it, so the person is asked unless they gave a standing grant.
    FromTerminal,
    /// The action asks every time.
    AskAlways,
    /// Private data, untrusted input and an outbound channel in one session.
    RuleOfTwo,
    /// An untrusted value feeds this sink.
    UntrustedSink(ArgSink),
    /// A named Cedar rule with no sentence of its own.
    Rule(PolicyId),
    /// A named Cedar rule that says why, in its own plain sentence (its `@why`).
    Said {
        /// The rule's id.
        rule: PolicyId,
        /// The sentence the sheet shows.
        why: String,
    },
    /// The policy point could not evaluate the call, so it asks rather than guess (the cause is
    /// in the log).
    EvaluationFailed,
}

/// What policy rules: three outcomes, from two Cedar queries (`perform`, `perform_unasked`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "v", rename_all = "snake_case")]
pub enum Ruling {
    /// `perform` is not permitted: refuse. An empty list means no policy permitted it.
    Deny(Vec<PolicyId>),
    /// `perform_unasked` is not permitted: ask the person.
    Ask(Vec<AskReason>),
    /// Both are permitted.
    Allow(Vec<PolicyId>),
}

/// The coarse reason a caller is told (no policy ids: no oracle).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DenyCode {
    /// Not something an agent may do.
    NotAllowed,
    /// Needs the person.
    NeedsUser,
    /// The same call was already refused.
    Repeated,
    /// The person said never to this (or the administrator did); it is refused without asking.
    Never,
}

/// Why the breaker tripped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BreakerTrip {
    /// Three denials in a row (`agent.breaker.consecutive`).
    Consecutive,
    /// Ten of the last fifty (`agent.breaker.recent`).
    Recent,
    /// The same goal with different arguments, three times.
    Probing,
}
