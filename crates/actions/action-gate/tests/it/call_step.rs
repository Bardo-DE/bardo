//! The call lifecycle as a table: one row per transition.

use action_core::*;
use action_gate::call::{ArgsRefused, CallEffect, CallEvent, CallState, call_step};
use action_gate::gate::Pending;
use action_vocab::{LabelText, ParamName, Seconds, UndoToken};
use permission_core::{AskReason, DenyCode};
use provenance::{ConfirmReceipt, InputProof, SpaceScope, UnixSeconds};

fn app() -> account_core::AppName {
    account_core::AppName::parse("org.bardo.Mail").expect("app")
}

fn confirm_id() -> ConfirmId {
    ConfirmId::parse("c-1").expect("id")
}

fn sheet(id: &str) -> ConfirmRequest {
    ConfirmRequest {
        id: ConfirmId::parse(id).expect("id"),
        space: provenance::SpaceId::parse("work").expect("space"),
        actor: provenance::Actor::Unknown,
        app: account_core::AppName::parse("org.bardo.Mail").expect("app"),
        action: LabelText::parse("Send 1 message").expect("words"),
        effect: provenance::Effect::Outbound,
        count: base_ids::Count(1),
        detail: ConfirmDetail::Plain,
        lines: vec![],
        why: vec![AskReason::FirstUse],
        taint: TaintNote::Clean,
        offer: ConfirmOffer::OnceOnly,
        always: permission_core::AlwaysOffer::default(),
        limits: SheetLimits::default(),
        gesture: Gesture::Press,
        anchor: Anchor::Launcher,
        expires: Seconds(120),
        editor: None,
    }
}

fn receipt() -> ConfirmReceipt {
    ConfirmReceipt {
        id: confirm_id(),
        input: InputProof::HardwareSeat,
        at: UnixSeconds(1),
        covers: provenance::Confidentiality::Secret,
    }
}

fn outcome(undo: Undoable) -> Outcome {
    Outcome {
        value: None,
        said: None,
        show: Preview::None,
        undo,
        follow: Follow::Nothing,
    }
}

fn refused(why: CallRefusal) -> CallState {
    CallState::Done(CallEnd::Refused(why))
}

fn answered(scope: GrantScope) -> CallEvent {
    CallEvent::Answered(ConfirmAnswer::Allowed {
        written: None,
        scope,
        receipt: receipt(),
    })
}

type Row = (
    &'static str,
    CallState,
    CallEvent,
    CallState,
    Vec<CallEffect>,
);

#[expect(
    clippy::too_many_lines,
    reason = "the lifecycle table: one short row per transition"
)]
fn rows() -> Vec<Row> {
    use CallEffect as E;
    use CallEvent as V;
    use CallState as S;
    let token = UndoToken::parse("tok-1").expect("token");
    let dispatch = || vec![E::Progress(CallProgress::Dispatched), E::Dispatch];
    let preview = || vec![E::Progress(CallProgress::Previewing), E::DryRun];
    vec![
        (
            "bad arguments end the call",
            S::Received,
            V::ArgsChecked(Err(ArgsRefused {
                param: ParamName::parse("to").expect("param"),
                why: ArgFault::Missing,
            })),
            refused(CallRefusal::BadArgs {
                param: ParamName::parse("to").expect("param"),
                why: ArgFault::Missing,
            }),
            vec![],
        ),
        (
            "good arguments go to the gate",
            S::Received,
            V::ArgsChecked(Ok(())),
            S::Gating,
            vec![],
        ),
        (
            "a halt before the gate",
            S::Received,
            V::Halted,
            refused(CallRefusal::Halted(SpaceScope::Any)),
            vec![],
        ),
        (
            "allow dispatches",
            S::Gating,
            V::Gated(Pending::Run),
            S::Dispatched,
            dispatch(),
        ),
        (
            "ask previews first",
            S::Gating,
            V::Gated(Pending::Confirm(vec![AskReason::Tainted])),
            S::Previewing,
            preview(),
        ),
        (
            "a refusal by policy counts against the breaker",
            S::Gating,
            V::Gated(Pending::Refuse(CallRefusal::Denied(DenyCode::NotAllowed))),
            refused(CallRefusal::Denied(DenyCode::NotAllowed)),
            vec![E::NoteDenial],
        ),
        (
            "a halt at the gate",
            S::Gating,
            V::Halted,
            refused(CallRefusal::Halted(SpaceScope::Any)),
            vec![],
        ),
        (
            "a built sheet goes to the person, under the id the router minted",
            S::Previewing,
            V::Previewed(Box::new(sheet("c-7"))),
            S::Confirming(ConfirmId::parse("c-7").expect("id")),
            vec![
                E::Progress(CallProgress::Confirming(
                    ConfirmId::parse("c-7").expect("id"),
                )),
                E::Confirm(Box::new(sheet("c-7"))),
            ],
        ),
        (
            "a halt while previewing",
            S::Previewing,
            V::Halted,
            refused(CallRefusal::Halted(SpaceScope::Any)),
            vec![],
        ),
        (
            "a yes once dispatches",
            S::Confirming(confirm_id()),
            answered(GrantScope::Once),
            S::Dispatched,
            dispatch(),
        ),
        (
            "an always is remembered, then dispatches",
            S::Confirming(confirm_id()),
            answered(GrantScope::Always),
            S::Dispatched,
            [vec![E::RecordGrant], dispatch()].concat(),
        ),
        (
            "an allow from the terminal is remembered for the terminal, then dispatches",
            S::Confirming(confirm_id()),
            V::Answered(ConfirmAnswer::AllowedFromTerminal { receipt: receipt() }),
            S::Dispatched,
            [vec![E::RecordTerminalGrant], dispatch()].concat(),
        ),
        (
            "a no ends the call and counts",
            S::Confirming(confirm_id()),
            V::Answered(ConfirmAnswer::Ended(ConfirmEnd::Refused)),
            refused(CallRefusal::Unconfirmed(ConfirmEnd::Refused)),
            vec![E::NoteDenial, E::Unconfirmed(ConfirmEnd::Refused)],
        ),
        (
            "a halt withdraws the sheet",
            S::Confirming(confirm_id()),
            V::Halted,
            refused(CallRefusal::Halted(SpaceScope::Any)),
            vec![E::CancelConfirm],
        ),
        (
            "an undoable outcome is journalled",
            S::Dispatched,
            V::AppAnswered(Box::new(Ok(outcome(Undoable::Yes(token))))),
            S::Done(CallEnd::Done),
            vec![E::Journal],
        ),
        (
            "an outcome with no undo is not",
            S::Dispatched,
            V::AppAnswered(Box::new(Ok(outcome(Undoable::No)))),
            S::Done(CallEnd::Done),
            vec![],
        ),
        (
            "the app refuses",
            S::Dispatched,
            V::AppAnswered(Box::new(Err(AppRefusal::Busy))),
            refused(CallRefusal::App(AppRefusal::Busy)),
            vec![],
        ),
        (
            "the app is silent",
            S::Dispatched,
            V::AppTimedOut,
            refused(CallRefusal::Timeout),
            vec![],
        ),
        (
            "the app is not there",
            S::Dispatched,
            V::AppUnavailable(app()),
            refused(CallRefusal::AppUnavailable(app())),
            vec![],
        ),
        (
            "a halt does not recall a call in flight",
            S::Dispatched,
            V::Halted,
            S::Dispatched,
            vec![],
        ),
        (
            "an ended call takes no more events",
            S::Done(CallEnd::Done),
            V::Halted,
            S::Done(CallEnd::Done),
            vec![],
        ),
        (
            "an event that does not apply changes nothing",
            S::Gating,
            V::AppTimedOut,
            S::Gating,
            vec![],
        ),
    ]
}

#[test]
fn call_step_table() {
    for (name, state, event, want_state, want_effects) in rows() {
        let (got_state, got_effects) = call_step(state, event);
        assert_eq!(got_state, want_state, "case: {name}");
        assert_eq!(got_effects, want_effects, "case: {name}");
    }
}

#[test]
fn a_halt_cancels_the_sheet() {
    let (state, effects) = call_step(CallState::Confirming(confirm_id()), CallEvent::Halted);
    assert_eq!(state, refused(CallRefusal::Halted(SpaceScope::Any)));
    assert_eq!(effects, vec![CallEffect::CancelConfirm]);
}
