//! What the router knows about standing grants for one call, and how a held grant or an
//! approved permission request lifts an ask. The pure part of `standing`: facts in, decision out.

use crate::gate::Pending;
use crate::standing_facts::{exec_of, facts_of};
use action_manifest::{ActionDecl, ArgSink};
use action_vocab::CallRequest;
use permission_core::{
    AlwaysOffer, AskFacts, AskReason, CallFacts, ExecFacts, GrantCaller, Limited, StandingGrant,
    StandingGrantId, Withheld, blocker, covers_approval, find_standing_for, holds_standing,
    may_offer,
};
use provenance::Integrity;

/// What the router knows about standing grants for one call.
#[derive(Debug, Clone)]
pub struct StandingCtx {
    /// Who is calling.
    pub caller: GrantCaller,
    /// What the call is, for matching.
    pub facts: CallFacts,
    /// The sinks fed by untrusted arguments.
    pub untrusted: Vec<ArgSink>,
    /// What the host said of a terminal command; none for any other call.
    pub exec: Option<ExecFacts>,
    /// Whether the breaker was tripped as the call arrived.
    pub breaker_tripped: bool,
    /// The grant that stood in for the ask, if one did.
    pub applied: Option<StandingGrantId>,
    /// The permission request the person said yes to that stood in for the ask, if one did.
    pub approved: Option<CallFacts>,
    /// The limit that covers the call, if one does: the reason it asks, or the reason it was
    /// refused. No grant or approval stands in for the question while one does.
    pub limited: Limited,
}

impl StandingCtx {
    /// The context for `request` made by `caller`.
    #[must_use]
    pub fn new(
        caller: GrantCaller,
        decl: &ActionDecl,
        request: &CallRequest,
        breaker_tripped: bool,
    ) -> Self {
        let untrusted = decl
            .params
            .iter()
            .filter(|d| d.sink != ArgSink::Inert)
            .filter(|d| {
                request
                    .args
                    .get(&d.name)
                    .is_some_and(|a| a.label.integrity == Integrity::Untrusted)
            })
            .map(|d| d.sink)
            .collect();
        Self {
            caller,
            facts: facts_of(decl, request),
            exec: exec_of(request),
            untrusted,
            breaker_tripped,
            applied: None,
            approved: None,
            limited: Limited::Free,
        }
    }

    /// The same context under `limited`.
    #[must_use]
    pub fn limited(self, limited: Limited) -> Self {
        Self { limited, ..self }
    }

    fn ask_facts<'a>(&'a self, decl: &ActionDecl, why: &'a [AskReason]) -> AskFacts<'a> {
        AskFacts {
            effect: decl.effect,
            undo: decl.undo,
            reach: decl.reach,
            why,
            untrusted: &self.untrusted,
            breaker_tripped: self.breaker_tripped,
            exec: self.exec,
        }
    }

    /// Whether a permission request the person said yes to covers this call.
    #[must_use]
    pub fn covers(&self, approval: &CallFacts) -> bool {
        covers_approval(approval, &self.facts)
    }

    /// The pending step after standing grants: an ask that a held grant may replace runs;
    /// everything else is untouched.
    #[must_use]
    pub fn lifted(
        mut self,
        grants: &[StandingGrant],
        approved: Option<CallFacts>,
        decl: &ActionDecl,
        pending: Pending,
    ) -> (Pending, Self) {
        let Pending::Confirm(why) = &pending else {
            return (pending, self);
        };
        let held = find_standing_for(grants, &self.caller, &self.facts, decl.effect);
        if let Some(grant) = held
            && blocker(&self.ask_facts(decl, why)).is_none()
        {
            self.applied = Some(grant.id.clone());
            return (Pending::Run, self);
        }
        // A permission request the person already said yes to covers the very thing it named,
        // once, unless the breaker says no (a yes is not a way round either). It is the person's
        // own answer to this call, so the call runs as it would on the sheet's yes.
        let open = !self.breaker_tripped;
        match approved {
            Some(approval) if open => {
                self.approved = Some(approval);
                (Pending::Run, self)
            }
            _ => (pending, self),
        }
    }

    /// Whether the sheet for `why` offers "allow always", and for what.
    #[must_use]
    pub fn offer(&self, decl: &ActionDecl, why: &[AskReason]) -> AlwaysOffer {
        match &self.applied {
            Some(_) => AlwaysOffer::Withheld(Withheld::AlreadyHeld),
            None => may_offer(&self.caller, &self.facts, &self.ask_facts(decl, why)),
        }
    }

    /// Whether this caller's "always" is a standing grant rather than the broad class grant.
    #[must_use]
    pub fn holds(&self) -> bool {
        holds_standing(&self.caller)
    }
}
