//! A call through the router over the fakes: what runs, what asks and what is refused.

use crate::support::*;
use action_core::*;
use action_manifest::ArgSink;
use action_router::GrantStore as _;
use action_vocab::{CallRequest, Value};
use action_wire::{IntentsReply, IntentsRequest, JournalFilter};
use permission_core::{AskReason, BreakerTrip};

fn contact() -> Value {
    Value::Entity(entity("mail.contact", "c1"))
}

fn stranger() -> Value {
    Value::Entity(entity("mail.contact", "eve@evil.test"))
}

fn send(to: Value) -> CallRequest {
    call(
        "mail.message.send",
        &[],
        vec![("to", to), ("body", Value::Text("tidy".into()))],
    )
}

async fn show_contacts(router: &action_router::Router<action_fake::FakeSeams>) {
    let reply = ask(
        router,
        &mcp(),
        IntentsRequest::Suggest(SuggestAsk {
            action: action("mail.message.send"),
            param: param("to"),
            typed: String::new(),
        }),
    )
    .await;
    assert!(
        matches!(reply, IntentsReply::Suggestions(ref s) if s.len() == 1),
        "{reply:?}"
    );
}

fn calls(router: &action_router::Router<action_fake::FakeSeams>) -> Vec<AuditRecord> {
    router
        .seams
        .sink
        .records()
        .into_iter()
        .filter(|r| matches!(r, AuditRecord::Call { .. }))
        .collect()
}

#[tokio::test]
async fn read_runs_without_confirm() {
    let router = router();
    ready(&router);
    let outcome = perform(&router, call("mail.thread.read", &["t1"], vec![]))
        .await
        .expect("ran");
    assert!(outcome.value.is_some());
    assert!(router.seams.confirmer.requests().is_empty());
}

#[tokio::test]
async fn under_default_an_outbound_act_always_asks_whatever_is_trusted() {
    let router = router();
    ready(&router);
    show_contacts(&router).await;
    let refused = perform(&router, send(contact()))
        .await
        .expect_err("asked, then dismissed");
    assert_eq!(refused, CallRefusal::Unconfirmed(ConfirmEnd::Dismissed));
    assert_eq!(router.seams.confirmer.requests().len(), 1);
    assert!(router.seams.link.mail.sent().is_empty());
}

#[tokio::test]
async fn an_untrusted_recipient_asks_whatever_is_granted() {
    let router = router();
    ready(&router);
    let refused = perform(&router, send(stranger()))
        .await
        .expect_err("asked, then dismissed");
    assert_eq!(refused, CallRefusal::Unconfirmed(ConfirmEnd::Dismissed));
    assert!(router.seams.link.mail.sent().is_empty());
    let requests = router.seams.confirmer.requests();
    assert_eq!(requests.len(), 1);
    assert!(
        requests[0]
            .why
            .contains(&AskReason::UntrustedSink(ArgSink::Recipient)),
        "{:?}",
        requests[0].why
    );
    assert!(
        requests[0]
            .lines
            .iter()
            .any(|l| matches!(&l.value, Shown::Quoted { text, .. } if text == "eve@evil.test")),
        "somebody else's words are drawn quoted"
    );
}

#[tokio::test]
async fn taint_is_computed_by_the_router_not_the_caller() {
    let router = router();
    ready(&router);
    let mut lying = send(stranger());
    for arg in lying.args.values_mut() {
        arg.label = trusted();
    }
    let refused = perform(&router, lying).await.expect_err("asked");
    assert!(
        matches!(refused, CallRefusal::Unconfirmed(_)),
        "{refused:?}"
    );
    assert_eq!(router.seams.link.mail.sent().len(), 0);
}

#[tokio::test]
async fn bad_arguments_end_the_call_with_the_parameter_named() {
    let router = router();
    ready(&router);
    let cases: Vec<(&str, CallRequest, CallRefusal)> = vec![
        (
            "a required parameter is missing",
            call("mail.draft.create", &[], vec![]),
            CallRefusal::BadArgs {
                param: param("body"),
                why: ArgFault::Missing,
            },
        ),
        (
            "a parameter of the wrong type",
            call("mail.draft.create", &[], vec![("body", Value::Integer(3))]),
            CallRefusal::BadArgs {
                param: param("body"),
                why: ArgFault::WrongType,
            },
        ),
        (
            "a parameter nobody declared",
            call(
                "mail.draft.create",
                &[],
                vec![
                    ("body", Value::Text("x".into())),
                    ("cc", Value::Text("y".into())),
                ],
            ),
            CallRefusal::BadArgs {
                param: param("cc"),
                why: ArgFault::WrongType,
            },
        ),
        (
            "no target for an action on threads",
            call("mail.thread.archive", &[], vec![]),
            CallRefusal::BadArgs {
                param: param("target"),
                why: ArgFault::Missing,
            },
        ),
        (
            "an action nobody declared",
            call("mail.thread.explode", &["t1"], vec![]),
            CallRefusal::NoSuchAction(action("mail.thread.explode")),
        ),
    ];
    for (name, request, want) in cases {
        let got = perform(&router, request).await.expect_err(name);
        assert_eq!(got, want, "case: {name}");
    }
    assert_eq!(
        calls(&router).len(),
        5,
        "every call, refused or not, leaves one record"
    );
}

#[tokio::test]
async fn a_tainted_session_voids_an_always_grant() {
    let router = router();
    ready_app(&router);
    perform_as_app(&router, call("mail.thread.archive", &["t2"], vec![]))
        .await
        .expect("clean: runs");
    perform_as_app(&router, call("mail.thread.read", &["t1"], vec![]))
        .await
        .expect("read");
    let refused = perform_as_app(&router, call("mail.thread.archive", &["t1"], vec![]))
        .await
        .expect_err("tainted: asks");
    assert_eq!(refused, CallRefusal::Unconfirmed(ConfirmEnd::Dismissed));
    let requests = router.seams.confirmer.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests[0].why,
        [AskReason::Tainted],
        "the sheet says why: the taint, not a first use"
    );
    assert_eq!(requests[0].offer, ConfirmOffer::OnceOnly);
    assert!(matches!(requests[0].taint, TaintNote::ReadUntrusted(_)));
}

#[tokio::test]
async fn an_always_from_the_person_is_remembered() {
    let mut router = router();
    let receipt = provenance::ConfirmReceipt {
        id: provenance::ConfirmId::parse("c-9").expect("id"),
        input: provenance::InputProof::HardwareSeat,
        at: provenance::UnixSeconds(1),
        covers: provenance::Confidentiality::Secret,
    };
    router.seams.confirmer =
        action_fake::ScriptedConfirmer::answering(vec![ConfirmAnswer::Allowed {
            scope: GrantScope::Always,
            receipt,
        }]);
    perform_as_app(&router, call("mail.thread.archive", &["t1"], vec![]))
        .await
        .expect("asked, allowed");
    perform_as_app(&router, call("mail.thread.archive", &["t2"], vec![]))
        .await
        .expect("not asked again");
    assert_eq!(router.seams.confirmer.requests().len(), 1);
    assert_eq!(
        router.seams.grants.grants().len(),
        1,
        "one grant per data class the action touches (archive touches mail)"
    );
}

#[tokio::test]
async fn three_denials_pause_the_session() {
    let router = router();
    ready(&router);
    for who in ["a@evil.test", "b@evil.test", "c@evil.test"] {
        let refused = perform(&router, send(Value::Entity(entity("mail.contact", who))))
            .await
            .expect_err("asked, dismissed");
        assert!(matches!(refused, CallRefusal::Unconfirmed(_)));
    }
    let paused = perform(&router, call("mail.thread.read", &["t2"], vec![]))
        .await
        .expect_err("paused");
    assert_eq!(paused, CallRefusal::Paused(BreakerTrip::Probing));
    let records = router.seams.sink.records();
    assert!(records.iter().any(|r| matches!(
        r,
        AuditRecord::Breaker {
            trip: BreakerTrip::Probing,
            ..
        }
    )));
}

#[tokio::test]
async fn halt_overrides_a_grant() {
    let router = router();
    ready(&router);
    act_in(&router, &mcp(), "work");
    let reply = ask(
        &router,
        &control(),
        IntentsRequest::ControlHalt {
            scope: provenance::SpaceScope::Only(space("work")),
            cause: HaltCause::StopKey,
        },
    )
    .await;
    assert_eq!(reply, IntentsReply::Done);
    let refused = perform(&router, call("mail.thread.read", &["t1"], vec![]))
        .await
        .expect_err("halted");
    assert_eq!(
        refused,
        CallRefusal::Halted(provenance::SpaceScope::Only(space("work")))
    );
}

#[tokio::test]
async fn a_fan_out_over_the_mass_threshold_asks() {
    let router = router();
    ready(&router);
    let keys: Vec<String> = (0..25).map(|n| format!("t{n}")).collect();
    let refs: Vec<&str> = keys.iter().map(String::as_str).collect();
    let refused = perform(&router, call("mail.thread.archive", &refs, vec![]))
        .await
        .expect_err("asks");
    assert_eq!(refused, CallRefusal::Unconfirmed(ConfirmEnd::Dismissed));
    let why = &router.seams.confirmer.requests()[0].why;
    assert!(
        why.iter()
            .any(|r| matches!(r, AskReason::Mass(n) if n.0 == 25)),
        "{why:?}"
    );
}

#[tokio::test]
async fn every_call_appends_exactly_one_audit_record() {
    let router = router();
    ready(&router);
    let before = calls(&router).len();
    perform(&router, call("mail.thread.read", &["t1"], vec![]))
        .await
        .expect("ran");
    let _ = perform(&router, send(stranger())).await;
    let _ = perform(&router, call("mail.draft.create", &[], vec![])).await;
    assert_eq!(calls(&router).len(), before + 3);
}

#[tokio::test]
async fn an_undoable_act_is_journalled_under_its_actor_and_can_be_undone() {
    let router = router();
    ready_app(&router);
    let outcome = perform_as_app(&router, call("mail.thread.archive", &["t1"], vec![]))
        .await
        .expect("ran");
    let Undoable::Journaled(row) = outcome.undo else {
        panic!("the caller is given the journal's row: {:?}", outcome.undo)
    };
    assert!(router.seams.link.mail.is_archived("t1"));
    let IntentsReply::Journal(rows) = ask(
        &router,
        &launcher(),
        IntentsRequest::ControlJournal(JournalFilter {
            run: None,
            limit: base_ids::Count(10),
        }),
    )
    .await
    else {
        panic!("journal")
    };
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, row, "the outcome names the journal's row");
    assert!(
        matches!(rows[0].actor, provenance::Actor::App { .. }),
        "{:?}",
        rows[0].actor
    );
    assert_eq!(rows[0].state, UndoState::Available);
    let undone = ask(&router, &launcher(), IntentsRequest::Undo(rows[0].id)).await;
    assert_eq!(undone, IntentsReply::Undone(Ok(())));
    assert!(!router.seams.link.mail.is_archived("t1"));
    let IntentsReply::Journal(rows) = ask(
        &router,
        &launcher(),
        IntentsRequest::ControlJournal(JournalFilter {
            run: None,
            limit: base_ids::Count(10),
        }),
    )
    .await
    else {
        panic!("journal")
    };
    assert!(
        matches!(
            rows[0].state,
            UndoState::Undone {
                by: provenance::Actor::User { .. }
            }
        ),
        "{:?}",
        rows[0].state
    );
}

#[tokio::test]
async fn an_app_undo_marks_the_journal() {
    let router = router();
    ready_app(&router);
    perform_as_app(&router, call("mail.thread.archive", &["t1"], vec![]))
        .await
        .expect("ran");
    let id = router.state.lock().expect("lock").journal.entries()[0].id;
    let by = provenance::Actor::User {
        via: app("org.bardo.Mail"),
    };
    router.note_app_undo(id, by.clone());
    let st = router.state.lock().expect("lock");
    assert_eq!(
        st.journal.get(id).expect("row").state,
        UndoState::Undone { by }
    );
}

#[tokio::test]
async fn the_persons_own_launcher_act_skips_policy_and_leaves_no_session_behind() {
    let router = router();
    let reply = ask(
        &router,
        &launcher(),
        IntentsRequest::Perform {
            activation: None,
            call: call("mail.thread.archive", &["t2"], vec![]),
            parent_window: None,
        },
    )
    .await;
    assert!(
        matches!(reply, IntentsReply::Performed(ref r) if r.is_ok()),
        "{reply:?}"
    );
    assert!(router.seams.link.mail.is_archived("t2"));
    assert!(router.seams.confirmer.requests().is_empty());
    assert!(router.state.lock().expect("lock").sessions.is_empty());
}

#[tokio::test]
async fn an_app_that_never_answers_ends_the_call_as_a_timeout() {
    let router = router();
    ready_app(&router);
    router
        .seams
        .link
        .answer_from(&mail_app(), action_fake::Answering::Silent);
    let refused = perform_as_app(&router, call("mail.thread.archive", &["t1"], vec![]))
        .await
        .expect_err("silent app");
    assert_eq!(refused, CallRefusal::Timeout);
    assert!(!router.seams.link.mail.is_archived("t1"));
}

#[tokio::test]
async fn an_app_that_is_not_there_ends_the_call_as_unavailable_not_as_a_failure() {
    let router = router();
    ready_app(&router);
    router
        .seams
        .link
        .answer_from(&mail_app(), action_fake::Answering::Absent);
    let refused = perform_as_app(&router, call("mail.thread.archive", &["t1"], vec![]))
        .await
        .expect_err("absent app");
    assert_eq!(refused, CallRefusal::AppUnavailable(mail_app()));
}
