//! The pure mapping from what policy ruled to what the router does next (call lifecycle §4.1).
//!
//! Cedar decides everything: the halt, an exact repeat, a limit and a recorded
//! denial reach it as facts (`facts.rs`) and come back as a ruling. This file only words a
//! refusal and picks the next step; it never overrides a ruling.

use crate::facts::RunFacts;
use action_core::CallRefusal;
use permission_core::{AskReason, DenyCode, PolicyId, Ruling, StandingGrantId};

/// The core rules whose Deny the router words by their facts. Their ids are `policy/core.cedar`'s.
const HALTED: &str = "halted";
const REPEATED: &str = "repeated";
const LIMIT_NEVER: &str = "limit-never";

/// What the router does next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pending {
    /// Dispatch it.
    Run,
    /// Ask the person, for these reasons (after the app previews the change).
    Confirm(Vec<AskReason>),
    /// Refuse it.
    Refuse(CallRefusal),
}

/// Everything the mapping reads.
#[derive(Debug, Clone, Copy)]
pub struct GateInputs<'a> {
    /// What policy ruled.
    pub ruling: &'a Ruling,
    /// The facts a refusal is worded from (the halt's scope).
    pub facts: &'a RunFacts,
}

fn named(ids: &[PolicyId], rule: &str) -> bool {
    ids.iter().any(|id| id.0 == rule)
}

/// Whether `id` is a "never" that said so: the core rule, or a rule written for a limit (named by
/// the limit's id, which a standing grant's id shares the form of).
fn says_never(id: &PolicyId) -> bool {
    id.0 == LIMIT_NEVER || StandingGrantId::parse(&id.0).is_ok()
}

/// The refusal for the rules that denied: a halt first, then a repeat, and any other rule as "not
/// allowed"; a limit's "never" only when nothing else denied.
fn refusal(ids: &[PolicyId], facts: &RunFacts) -> CallRefusal {
    let other = ids.iter().any(|id| !says_never(id));
    if named(ids, HALTED) {
        CallRefusal::Halted(facts.scope.clone())
    } else if named(ids, REPEATED) {
        CallRefusal::Denied(DenyCode::Repeated)
    } else if !other && ids.iter().any(says_never) {
        CallRefusal::Denied(DenyCode::Never)
    } else {
        CallRefusal::Denied(DenyCode::NotAllowed)
    }
}

/// `Deny` refuses; `Ask` confirms; `Allow` runs.
#[must_use]
pub fn gate(i: &GateInputs<'_>) -> Pending {
    match i.ruling {
        Ruling::Deny(ids) => Pending::Refuse(refusal(ids, i.facts)),
        Ruling::Ask(why) => Pending::Confirm(why.clone()),
        Ruling::Allow(_) => Pending::Run,
    }
}
