//! How a call ended and what the driver tracks on the way: the data and the small pure facts
//! the audit and the breaker are built from.

use crate::call::{CallEvent, CallState};
use crate::prepared::Prepared;
use action_core::{
    CallEnd, CallRefusal, ConfirmId, DecidedBy, DecisionMark, DenialMark, DeniedBy, Outcome,
    Preview,
};
use action_vocab::UndoId;
use permission_core::{AskReason, PolicyId, Ruling};

/// How a call ended, with what the audit and the caller need of it.
#[derive(Debug, Clone)]
pub struct Driven {
    pub end: CallEnd,
    pub outcome: Option<Outcome>,
    pub decided: DecidedBy,
    pub denied_by: Option<DeniedBy>,
    pub undo: Option<UndoId>,
}

/// What the driver has learned about the call so far.
#[derive(Debug)]
pub struct Run {
    pub state: CallState,
    pub preview: Option<Preview>,
    pub receipt: Option<provenance::ConfirmReceipt>,
    pub outcome: Option<Outcome>,
    pub denied_by: Option<DeniedBy>,
    pub undo: Option<UndoId>,
    pub confirm: Option<ConfirmId>,
}

impl Default for Run {
    fn default() -> Self {
        Self::new()
    }
}

impl Run {
    /// A call that has just arrived.
    #[must_use]
    pub fn new() -> Self {
        Self {
            state: CallState::Received,
            preview: None,
            receipt: None,
            outcome: None,
            denied_by: None,
            undo: None,
            confirm: None,
        }
    }

    /// Who decided the call: the person if they answered, else policy alone.
    #[must_use]
    pub fn decided_by(&self, p: &Prepared) -> DecidedBy {
        match &self.receipt {
            Some(receipt) => DecidedBy::User(receipt.clone()),
            None => DecidedBy::Policy(ruling_ids(&p.ruling)),
        }
    }
}

/// What the driver does after carrying out an effect.
#[derive(Debug)]
pub enum Next {
    /// The call goes on with this event.
    Event(CallEvent),
    /// The call is over.
    Stop,
}

fn ruling_ids(ruling: &Ruling) -> Vec<PolicyId> {
    match ruling {
        Ruling::Deny(ids) | Ruling::Allow(ids) => ids.clone(),
        Ruling::Ask(reasons) => reasons
            .iter()
            .filter_map(|r| match r {
                AskReason::Rule(id) | AskReason::Said { rule: id, .. } => Some(id.clone()),
                _ => None,
            })
            .collect(),
    }
}

/// The id of a sheet that was never issued.
///
/// # Panics
/// Never: `c-0` is a valid confirmation id.
#[must_use]
pub fn unissued() -> ConfirmId {
    ConfirmId::parse("c-0").expect("`c-0` is a valid confirmation id")
}

/// The breaker's mark for a call that ended: allowed if it ran, denied if policy or the person
/// said no, and nothing for a halt or an app that failed.
#[must_use]
pub fn decision_of(
    driven: &Driven,
    p: &Prepared,
    at: provenance::UnixSeconds,
) -> Option<DecisionMark> {
    match (&driven.end, driven.denied_by) {
        (CallEnd::Done, _) => Some(DecisionMark::Allowed),
        (CallEnd::Refused(CallRefusal::Denied(_) | CallRefusal::Unconfirmed(_)), Some(by)) => {
            Some(DecisionMark::Denied(DenialMark {
                at,
                goal: p.goal.clone(),
                args: p.digest,
                by,
            }))
        }
        (CallEnd::Refused(_), _) => None,
    }
}
