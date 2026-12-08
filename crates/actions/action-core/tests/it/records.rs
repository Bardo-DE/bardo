//! Calls, confirmations and audit records survive JSON.

use crate::support::*;
use action_core::*;
use action_vocab::{ActionRef, Args, CallId, CallRequest, Origin, Seconds, TargetValue, Value};
use base_ids::Count;
use permission_core::{AlwaysOffer, AskReason, BreakerTrip, GrantCaller, PolicyId, Withheld};
use provenance::Effect;
use serde::{Serialize, de::DeserializeOwned};
use std::collections::BTreeSet;

fn round<T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug>(value: &T) -> String {
    let json = serde_json::to_string(value).expect("json");
    let back: T = serde_json::from_str(&json).unwrap_or_else(|e| panic!("{json}: {e}"));
    assert_eq!(&back, value, "{json}");
    json
}

#[test]
fn calls_confirmations_and_audit_round_trip() {
    let mut args = Args::new();
    args.insert(
        param("to"),
        lab(Value::Entity(entity("mail.contact", "c")), trusted()),
    );
    args.insert(
        param("body"),
        lab(Value::Text("see attached".into()), untrusted_mail("work")),
    );
    let call = CallRequest {
        action: ActionRef {
            app: app("org.bardo.Mail"),
            name: action("mail.message.send"),
        },
        target: TargetValue::Entities(vec![entity("mail.thread", "t")]),
        args,
        origin: Origin::Cli,
    };
    round(&call);
    let confirm = ConfirmRequest::new(ConfirmParts {
        id: ConfirmId::parse("c-1").expect("id"),
        space: space("work"),
        actor: provenance::Actor::Cli,
        app: app("org.bardo.Mail"),
        action: words("Send 1 message"),
        effect: Effect::Outbound,
        count: Count(1),
        detail: ConfirmDetail::Recipients(vec![Shown::Quoted {
            text: "x@evil.test".into(),
            from: provenance::Source::Mail,
        }]),
        lines: vec![ArgLine {
            label: words("To"),
            value: Shown::Plain("Accounting".into()),
        }],
        why: vec![AskReason::Tainted, AskReason::RuleOfTwo],
        taint: TaintNote::ReadUntrusted(BTreeSet::from([provenance::Source::Mail])),
        offer: ConfirmOffer::OnceOnly,
        gesture: Gesture::Press,
        anchor: Anchor::Launcher,
        expires: Seconds(120),
    });
    assert_eq!(
        confirm.always,
        AlwaysOffer::default(),
        "a request built from its parts offers no standing grant"
    );
    let withheld = AlwaysOffer::Withheld(Withheld::BreakerTripped);
    assert_eq!(confirm.clone().offering(withheld.clone()).always, withheld);
    round(&confirm);
    for record in [
        AuditRecord::Breaker {
            at: at(5),
            session: provenance::SessionId::parse("s-1").expect("s"),
            trip: BreakerTrip::Consecutive,
        },
        AuditRecord::Halt {
            at: at(6),
            scope: provenance::SpaceScope::Any,
            cause: HaltCause::KillChord,
        },
        AuditRecord::Call {
            at: at(7),
            call: CallId(3),
            actor: provenance::Actor::Cli,
            action: ActionRef {
                app: app("org.bardo.Mail"),
                name: action("mail.thread.archive"),
            },
            targets: vec![entity("mail.thread", "t")],
            effect: Effect::UndoableWrite,
            space: space("work"),
            decided: DecidedBy::Policy(vec![PolicyId("grid".into())]),
            end: CallEnd::Done,
        },
    ] {
        round(&record);
    }
}

#[test]
fn the_terminal_words_are_pinned() {
    assert_eq!(round(&Origin::Cli), r#""cli""#);
    assert_eq!(round(&GrantCaller::Cli), r#"{"kind":"cli"}"#);
    assert_eq!(GrantCaller::Cli.kind(), provenance::ActorKind::Cli);
    assert_eq!(
        round(&AskReason::FromTerminal),
        r#"{"kind":"from_terminal"}"#
    );
    assert_eq!(
        round(&ConfirmOffer::OnceOrFromTerminal),
        r#""once_or_from_terminal""#
    );
    assert_eq!(
        round(&ConfirmAnswerKind::AllowedFromTerminal),
        r#"{"kind":"allowed_from_terminal"}"#
    );
    let receipt = provenance::ConfirmReceipt {
        id: ConfirmId::parse("c-1").expect("id"),
        input: provenance::InputProof::HardwareSeat,
        at: at(1),
        covers: provenance::Confidentiality::Secret,
    };
    let answer = ConfirmAnswer::AllowedFromTerminal {
        receipt: receipt.clone(),
    };
    assert!(round(&answer).starts_with(r#"{"kind":"allowed_from_terminal""#));
    // A sheet that never offered the grant cannot be answered with it: it reads as the router
    // withdrawing the sheet.
    assert_eq!(
        answer.without_terminal_grant(),
        ConfirmAnswer::Ended(ConfirmEnd::Cancelled)
    );
    let plain = ConfirmAnswer::Allowed {
        scope: GrantScope::Once,
        receipt,
    };
    assert_eq!(plain.clone().without_terminal_grant(), plain);
}
