//! Carrying a call out: its class grant, its undo entry and the dispatch to the app.

use crate::router::Router;
use crate::seams::{AppFault, AppLink, GrantStore, Seams};
use account_core::GrantId;
use action_core::{CallEnd, CallRefusal, Outcome};
use action_gate::call::{CallEvent, CallState};
use action_gate::driven::{Next, Run};
use action_gate::prepared::{Prepared, grants_for};
use action_vocab::UndoId;
use base_time::Clock as _;

impl<S: Seams> Router<S> {
    /// The broad "always" of the other callers: one grant per data class, for the app in this
    /// Space.
    pub(crate) fn record_class_grant(&self, p: &Prepared) {
        let now = self.seams.clock().now();
        let id = {
            let n = self.locked().mint();
            GrantId::parse(&format!("g-{n}")).ok()
        };
        if let Some(id) = id {
            for grant in grants_for(p, &id, now, &p.who.grant_caller()) {
                self.seams.grants().record(grant);
            }
        }
    }

    pub(crate) fn journal_undo(
        &self,
        p: &Prepared,
        outcome: &Outcome,
        token: &action_vocab::UndoToken,
    ) -> UndoId {
        let now = self.seams.clock().now();
        let said = outcome.said.clone().unwrap_or_else(|| p.decl.label.clone());
        self.locked().journal.record(
            now,
            p.who.actor.clone(),
            p.request.action.clone(),
            said,
            token.clone(),
            p.who.session.clone(),
        )
    }

    pub(crate) async fn dispatch(&self, p: &Prepared, run: &mut Run) -> Next {
        let answered = run.receipt.is_some();
        if self.standing_use(p, answered).is_err() {
            run.state = CallState::Done(CallEnd::Refused(CallRefusal::Denied(
                permission_core::DenyCode::NeedsUser,
            )));
            return Next::Stop;
        }
        let answer = self
            .seams
            .link()
            .perform_classified(
                &p.request.action.app,
                Self::invocation(p),
                p.activation.clone(),
                p.classified.as_ref().map(|c| c.sent.clone()),
                p.decl.latency,
            )
            .await
            .and_then(|outcome| self.related_outcome(p, outcome).map_err(AppFault::Refused));
        run.outcome = answer.as_ref().ok().cloned();
        match answer {
            Err(AppFault::TimedOut) => Next::Event(CallEvent::AppTimedOut),
            Err(AppFault::Unavailable) => {
                Next::Event(CallEvent::AppUnavailable(p.request.action.app.clone()))
            }
            Ok(outcome) => Next::Event(CallEvent::AppAnswered(Box::new(Ok(outcome)))),
            Err(AppFault::Refused(why)) => Next::Event(CallEvent::AppAnswered(Box::new(Err(why)))),
        }
    }
}
