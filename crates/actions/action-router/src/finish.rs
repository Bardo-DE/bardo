//! What a call leaves behind when it ends: the one audit record, the breaker's tally, what the
//! session has now read, and the outcome as its caller may read it.

use crate::router::Router;
use crate::seams::Seams;
use action_context::labels::absorb;
use action_context::session::{SessionEffect, SessionEvent};
use action_core::{
    AuditRecord, CallEnd, CallRefusal, DecidedBy, EventSink, Outcome, Undoable, note,
};
use action_gate::driven::{Driven, decision_of};
use action_gate::prepared::{Early, Prepared};
use base_time::Clock as _;
use permission_core::approves;

impl<S: Seams> Router<S> {
    /// Ends a call that went through the gate: audit it, tally it, remember what it read.
    pub(crate) fn finish(&self, p: &Prepared, driven: Driven) -> Result<Outcome, CallRefusal> {
        let at = self.seams.clock().now();
        self.seams.sink().append(AuditRecord::Call {
            at,
            call: p.id,
            actor: p.who.actor.clone(),
            action: p.request.action.clone(),
            targets: p.targets.clone(),
            effect: p.decl.effect,
            space: p.space.clone(),
            decided: driven.decided.clone(),
            end: driven.end.clone(),
        });
        let mark = decision_of(&driven, p, at);
        if let Some(session) = &p.who.session {
            let breaker = self.agent_config().breaker;
            let tripped = {
                let mut st = self.locked();
                st.sessions.get_mut(session).and_then(|record| {
                    let mut tripped = None;
                    if let Some(mark) = mark {
                        let (next, trip) =
                            note(std::mem::take(&mut record.breaker), mark, &breaker);
                        record.breaker = next;
                        if let Some(trip) = trip {
                            let effects = record.apply(SessionEvent::BreakerTrip(trip));
                            tripped = effects.into_iter().find_map(|e| match e {
                                SessionEffect::EmitBreakerTripped(t) => Some(t),
                                _ => None,
                            });
                        }
                    }
                    if let Some(value) = driven.outcome.as_ref().and_then(|o| o.value.as_ref()) {
                        absorb(record, &value.label);
                        self.taint.absorb(session, &value.label);
                    }
                    // A permission request that went through is the person's yes to the thing it
                    // names, good once for the matching call (`permission_core::approves`).
                    if matches!(driven.end, CallEnd::Done)
                        && let Some(held) = p.standing.as_ref().and_then(|s| approves(&s.facts))
                    {
                        record.approvals.push(held);
                    }
                    tripped
                })
            };
            if let Some(trip) = tripped {
                self.seams.sink().append(AuditRecord::Breaker {
                    at,
                    session: session.clone(),
                    trip,
                });
            }
        }
        match driven.end {
            CallEnd::Done => driven
                .outcome
                .map(|mut outcome| {
                    // The app's token stays the journal's: the caller is given the row.
                    if let Some(row) = driven.undo {
                        outcome.undo = Undoable::Journaled(row);
                    }
                    outcome
                })
                .ok_or(CallRefusal::Timeout),
            CallEnd::Refused(why) => Err(why),
        }
    }

    /// Ends a call that never reached the gate.
    pub(crate) fn finish_early(&self, early: Early) -> CallRefusal {
        self.seams.sink().append(AuditRecord::Call {
            at: self.seams.clock().now(),
            call: early.id,
            actor: early.who.actor.clone(),
            action: early.action,
            targets: vec![],
            effect: early.effect,
            space: early.space,
            decided: DecidedBy::Policy(vec![]),
            end: CallEnd::Refused(early.refusal.clone()),
        });
        early.refusal
    }
}
