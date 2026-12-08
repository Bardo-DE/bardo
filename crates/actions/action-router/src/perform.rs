//! Driving one call through its lifecycle: the pure step decides, this carries out what it
//! asks (the app's dry run, the sheet, the app itself) and keeps the audit.

use crate::perform_sheet::asked_why;
use crate::router::Router;
use crate::seams::Seams;
use crate::watch::Watch;
use action_context::who::Who;
use action_core::{
    ActivationToken, AuditRecord, CallEnd, CallRefusal, ConfirmAnswerKind, Confirmer, DeniedBy,
    EventSink, Follow, Outcome, Undoable, halted,
};
use action_gate::call::{CallEffect, CallEvent, CallState, call_step};
use action_gate::confirm::offers_grant;
use action_gate::driven::{Driven, Next, Run, unissued};
use action_gate::gate::Pending;
use action_gate::prepared::Prepared;
use action_vocab::{CallRequest, WindowKey};
use base_time::Clock as _;
use permission_core::AlwaysOffer;
use provenance::SpaceScope;
use tracing::Instrument;

/// How many follow-up calls an app may chain after one call: a longer chain is cut off.
const MAX_FOLLOWS: u8 = 4;

impl<S: Seams> Router<S> {
    /// One call, from arguments to answer.
    pub(crate) async fn perform_chain(
        &self,
        who: Who,
        request: CallRequest,
        window: Option<WindowKey>,
        activation: Option<ActivationToken>,
        watch: &Watch,
    ) -> Result<Outcome, CallRefusal> {
        let mut outcome = self
            .perform_once(&who, request, window.clone(), activation, watch)
            .await?;
        let mut followed = 0u8;
        while let Follow::Next(next) = outcome.follow.clone() {
            followed = followed.saturating_add(1);
            if followed > MAX_FOLLOWS {
                outcome.follow = Follow::Nothing;
                break;
            }
            if let Ok(done) = self
                .perform_once(&who, next, window.clone(), None, watch)
                .await
            {
                outcome = done;
            } else {
                outcome.follow = Follow::Nothing;
                break;
            }
        }
        Ok(outcome)
    }

    async fn perform_once(
        &self,
        who: &Who,
        request: CallRequest,
        window: Option<WindowKey>,
        activation: Option<ActivationToken>,
        watch: &Watch,
    ) -> Result<Outcome, CallRefusal> {
        match self.prepare_classified(who, request, window.clone()).await {
            Err(early) => Err(self.finish_early(*early)),
            Ok(prepared) => {
                let prepared = Prepared {
                    activation,
                    ..prepared
                };
                let driven = self
                    .drive(&prepared, watch)
                    .instrument(action_gate::spans::execute_tool(&prepared))
                    .await;
                self.note_delegation(&prepared, &driven);
                let changed = Self::changed_since_classified(&prepared, &driven);
                let first = self.finish(&prepared, driven);
                if !changed {
                    return first;
                }
                // The app's state moved between `Classify` and `Perform`: ask again at the
                // declared ceiling, without classifying afresh.
                match self.prepare_at_ceiling(&prepared, window) {
                    Err(early) => Err(self.finish_early(*early)),
                    Ok(again) => {
                        let again = Prepared {
                            activation: prepared.activation.clone(),
                            ..again
                        };
                        let driven = self
                            .drive(&again, watch)
                            .instrument(action_gate::spans::execute_tool(&again))
                            .await;
                        self.finish(&again, driven)
                    }
                }
            }
        }
    }

    pub(crate) fn halt_scope(&self, space: &provenance::SpaceId) -> Option<SpaceScope> {
        let st = self.locked();
        halted(&st.kill, space)?;
        Some(match st.kill.all {
            action_core::Halt::Halted { .. } => SpaceScope::Any,
            action_core::Halt::Running => SpaceScope::Only(space.clone()),
        })
    }

    async fn drive(&self, p: &Prepared, watch: &Watch) -> Driven {
        let mut run = Run::new();
        run.state = call_step(run.state.clone(), CallEvent::ArgsChecked(Ok(()))).0;
        if matches!(p.pending, Pending::Refuse(_)) {
            run.denied_by = Some(DeniedBy::Policy);
        }
        let mut event = CallEvent::Gated(p.pending.clone());
        loop {
            let (state, effects) = call_step(run.state.clone(), event);
            run.state = state;
            for effect in &effects {
                self.carry_out(p, &mut run, effect);
                if let CallEffect::Progress(progress) = effect {
                    watch.tell(progress.clone()).await;
                }
            }
            if matches!(run.state, CallState::Done(_)) {
                break;
            }
            event = match self.next_event(p, &mut run, &effects).await {
                Next::Event(e) => e,
                Next::Stop => break,
            };
        }
        let decided = run.decided_by(p);
        let end = match run.state {
            CallState::Done(CallEnd::Refused(CallRefusal::Halted(SpaceScope::Any))) => {
                CallEnd::Refused(CallRefusal::Halted(
                    self.halt_scope(&p.space).unwrap_or(SpaceScope::Any),
                ))
            }
            CallState::Done(end) => end,
            _ => CallEnd::Refused(CallRefusal::Timeout),
        };
        Driven {
            end,
            outcome: run.outcome,
            decided,
            denied_by: run.denied_by,
            undo: run.undo,
        }
    }

    /// The effects that need no await: the consent store, the breaker's tally, the journal.
    fn carry_out(&self, p: &Prepared, run: &mut Run, effect: &CallEffect) {
        match effect {
            CallEffect::RecordGrant => match &p.standing {
                // An editor's or agent's "always" is the scoped grant the sheet offered, or
                // nothing: never the broad class grant.
                Some(s) if s.holds() => {
                    if let AlwaysOffer::Offered(scope) = s.offer(&p.decl, &asked_why(p)) {
                        self.record_standing(s.caller.clone(), scope);
                    }
                }
                _ => self.record_class_grant(p),
            },
            CallEffect::RecordNever => {
                run.denied_by = Some(DeniedBy::User);
                self.record_never(p);
            }
            CallEffect::RecordTerminalGrant => {
                let why = match &p.pending {
                    Pending::Confirm(why) => why.as_slice(),
                    _ => &[],
                };
                // Only a sheet that offered it may grant it.
                if offers_grant(p, why) {
                    self.record_terminal_grant(p);
                }
            }
            CallEffect::NoteDenial => {
                run.denied_by.get_or_insert(DeniedBy::Policy);
            }
            CallEffect::Unconfirmed(end) => {
                run.denied_by = Some(DeniedBy::User);
                self.seams.sink().append(AuditRecord::Confirm {
                    at: self.seams.clock().now(),
                    id: run.confirm.clone().unwrap_or_else(unissued),
                    answer: ConfirmAnswerKind::Ended(*end),
                    input: None,
                });
            }
            CallEffect::Journal => {
                if let Some(outcome) = &run.outcome
                    && let Undoable::Yes(token) = &outcome.undo
                {
                    run.undo = Some(self.journal_undo(p, outcome, token));
                }
            }
            CallEffect::Audit(_)
            | CallEffect::Progress(_)
            | CallEffect::DryRun
            | CallEffect::Confirm(_)
            | CallEffect::CancelConfirm
            | CallEffect::Dispatch => {}
        }
    }

    async fn next_event(&self, p: &Prepared, run: &mut Run, effects: &[CallEffect]) -> Next {
        let dispatching = effects.contains(&CallEffect::Dispatch);
        if self.halt_scope(&p.space).is_some()
            && (dispatching || !matches!(run.state, CallState::Dispatched))
        {
            if dispatching {
                run.state = CallState::Done(CallEnd::Refused(CallRefusal::Halted(SpaceScope::Any)));
                return Next::Stop;
            }
            if let CallState::Confirming(id) = &run.state {
                self.seams.confirmer().cancel(id).await;
            }
            return Next::Event(CallEvent::Halted);
        }
        for effect in effects {
            match effect {
                CallEffect::DryRun => return self.dry_run(p, run).await,
                CallEffect::Confirm(request) => return self.confirm(p, run, request).await,
                CallEffect::Dispatch => return self.dispatch(p, run).await,
                _ => {}
            }
        }
        Next::Stop
    }
}
