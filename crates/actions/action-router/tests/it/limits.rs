//! "Always ask" and "never": a limit outranks every allowance the person gave, a "never" answer
//! refuses and is kept, and the administrator's floor binds where the person's files say
//! otherwise.

use crate::support::*;
use action_core::*;
use action_fake::ScriptedConfirmer;
use action_router::GrantStore;
use action_vocab::CallRequest;
use action_wire::{IntentsReply, IntentsRequest};
use permission_core::{
    AlwaysOffer, AskReason, DenyCode, Floor, FloorEntry, FloorFile, Limit, LimitCaller, LimitKey,
    LimitLevel, LimitMaker, LimitScope, rule_ids,
};
use provenance::{Effect, SpaceScope};

fn archive() -> CallRequest {
    call("mail.thread.archive", &["t1"], vec![])
}

fn on_mail(level: LimitLevel, by: LimitMaker) -> Limit {
    Limit::new(
        LimitKey {
            caller: LimitCaller::AnyAgent,
            scope: LimitScope::App(mail_app()),
            space: SpaceScope::Any,
            from: Effect::Read,
            level,
        },
        by,
        provenance::UnixSeconds(1),
    )
}

#[tokio::test]
async fn always_ask_beats_the_persons_always_allow_and_says_why() {
    let router = router();
    ready_app(&router);
    perform_as_app(&router, archive())
        .await
        .expect("allowed outright");
    assert!(router.seams.confirmer.requests().is_empty());
    let ask = on_mail(LimitLevel::AlwaysAsk, LimitMaker::Person);
    router.seams.grants.add_limit(ask.clone());
    perform_as_app(&router, archive())
        .await
        .expect_err("asks, then dismissed");
    let shown = router.seams.confirmer.requests();
    assert_eq!(shown.len(), 1);
    assert!(shown[0].why.contains(&AskReason::AskAlways));
    assert_eq!(shown[0].limits.held, Some(ask.note()));
    assert_eq!(shown[0].limits.never, NeverOffer::Offered);
    assert_eq!(shown[0].offer, ConfirmOffer::OnceOnly);
    assert!(matches!(shown[0].always, AlwaysOffer::Withheld(_)));
    // Undo is the one revoke path. Another thread, since the same call a third time is the
    // repeat guard's.
    assert!(router.revoke_standing(&ask.id));
    perform_as_app(&router, call("mail.thread.archive", &["t2"], vec![]))
        .await
        .expect("allowed again");
}

#[tokio::test]
async fn a_never_answer_refuses_and_is_kept() {
    let mut router = router();
    ready(&router);
    router
        .seams
        .grants
        .add_limit(on_mail(LimitLevel::AlwaysAsk, LimitMaker::Person));
    router.seams.confirmer =
        ScriptedConfirmer::answering(vec![ConfirmAnswer::Never { receipt: receipt() }]);
    let refused = perform(&router, archive()).await.expect_err("never");
    assert_eq!(refused, CallRefusal::Unconfirmed(ConfirmEnd::Refused));
    // The person's "never" is a rule in the person's file.
    let written = router.seams.grants.rule_texts();
    assert_eq!(rule_ids(&written.never).len(), 1, "{}", written.never);
    assert!(router.seams.sink.records().iter().any(|r| matches!(
        r,
        AuditRecord::Confirm {
            answer: ConfirmAnswerKind::Never,
            input: Some(_),
            ..
        }
    )));
    // Next time, for any thing it acts on, it is refused without asking, and says so.
    router.seams.confirmer.clear();
    let other = call("mail.thread.archive", &["t2"], vec![]);
    let again = perform(&router, other).await.expect_err("refused");
    assert_eq!(again, CallRefusal::Denied(DenyCode::Never));
    assert!(router.seams.confirmer.requests().is_empty());
}

#[tokio::test]
async fn a_locked_floor_entry_beats_the_persons_always_allow() {
    let mut router = router();
    ready(&router);
    router.floor = Floor::from_file(FloorFile {
        strictness: None,
        locked: vec![FloorEntry {
            level: LimitLevel::Never,
            app: Some(mail_app()),
            action: Some(action("mail.thread.archive").name),
            from: Effect::Read,
        }],
        rows: Vec::new(),
    })
    .expect("floor");
    let refused = perform(&router, archive()).await.expect_err("locked");
    assert_eq!(refused, CallRefusal::Denied(DenyCode::Never));
    // The person cannot remove what the floor holds.
    let locked = router.floor.locked()[0].id.clone();
    assert!(!router.revoke_standing(&locked));
    // The person's own launcher acts never meet it.
    let launched = ask(
        &router,
        &launcher(),
        IntentsRequest::Perform {
            activation: None,
            call: archive(),
            parent_window: None,
        },
    )
    .await;
    match launched {
        IntentsReply::Performed(result) => assert!(
            !matches!(*result, Err(CallRefusal::Denied(DenyCode::Never))),
            "the floor is for agents"
        ),
        other => panic!("perform: {other:?}"),
    }
}
