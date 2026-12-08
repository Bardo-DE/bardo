//! The halt, and callers that are not the person's own surfaces.

use crate::support::*;
use action_core::*;
use action_vocab::CallerRole;
use action_wire::{CallerId, IntentsReply, IntentsRequest, WireRefusal};
use provenance::SpaceScope;

#[tokio::test]
async fn a_halt_withdraws_every_sheet_in_scope_and_only_the_control_centre_resumes() {
    let router = router();
    let open_sheet = |id: &str, in_space: &str| {
        router.state.lock().expect("lock").pending.insert(
            provenance::ConfirmId::parse(id).expect("id"),
            space(in_space),
        );
    };
    open_sheet("c-1", "work");
    open_sheet("c-2", "home");
    let halted = ask(
        &router,
        &control(),
        IntentsRequest::ControlHalt {
            scope: SpaceScope::Only(space("work")),
            cause: HaltCause::ControlCentre,
        },
    )
    .await;
    assert_eq!(halted, IntentsReply::Done);
    assert_eq!(
        router.seams.confirmer.cancelled(),
        vec![provenance::ConfirmId::parse("c-1").expect("id")]
    );
    let IntentsReply::State(kill) = ask(
        &router,
        &launcher_with(CallerRole::Control),
        IntentsRequest::ControlState,
    )
    .await
    else {
        panic!("state")
    };
    assert!(kill.spaces.contains_key(&space("work")) && !kill.spaces.contains_key(&space("home")));
    let denied = ask(
        &router,
        &caller("org.bardo.Compositor", CallerRole::Compositor),
        IntentsRequest::ControlResume {
            scope: SpaceScope::Any,
        },
    )
    .await;
    assert_eq!(
        denied,
        IntentsReply::Refused(WireRefusal::NotAllowed),
        "the compositor may halt, not resume"
    );
    ask(
        &router,
        &control(),
        IntentsRequest::ControlResume {
            scope: SpaceScope::Only(space("work")),
        },
    )
    .await;
    let IntentsReply::State(kill) = ask(&router, &control(), IntentsRequest::ControlState).await
    else {
        panic!()
    };
    assert!(kill.spaces.is_empty());
    let records = router.seams.sink.records();
    assert_eq!(
        records
            .iter()
            .filter(|r| matches!(r, AuditRecord::Halt { .. }))
            .count(),
        2,
        "begin and end"
    );
}

#[tokio::test]
async fn resuming_one_space_lifts_a_global_halt_for_that_space_alone() {
    let router = router();
    know_space(&router, "work");
    know_space(&router, "home");
    ask(
        &router,
        &control(),
        IntentsRequest::ControlHalt {
            scope: SpaceScope::Any,
            cause: HaltCause::ControlCentre,
        },
    )
    .await;
    ask(
        &router,
        &control(),
        IntentsRequest::ControlResume {
            scope: SpaceScope::Only(space("work")),
        },
    )
    .await;
    let IntentsReply::State(kill) = ask(&router, &control(), IntentsRequest::ControlState).await
    else {
        panic!("state")
    };
    assert_eq!(
        kill.all,
        action_core::Halt::Running,
        "no global halt is left"
    );
    assert!(
        kill.spaces.contains_key(&space("home")) && !kill.spaces.contains_key(&space("work")),
        "the other Space is still halted: {kill:?}"
    );
    assert_eq!(action_core::halted(&kill, &space("work")), None);
    assert!(action_core::halted(&kill, &space("home")).is_some());
}

fn launcher_with(role: CallerRole) -> CallerId {
    caller("org.bardo.Shell", role)
}

#[tokio::test]
async fn an_mcp_clients_arguments_are_untrusted_and_its_reads_run_but_its_writes_ask() {
    let router = router();
    let read = ask(
        &router,
        &mcp(),
        IntentsRequest::Perform {
            activation: None,
            call: call("mail.thread.read", &["t1"], vec![]),
            parent_window: None,
        },
    )
    .await;
    assert!(
        matches!(read, IntentsReply::Performed(ref r) if r.is_ok()),
        "a read runs for an outside program with no sheet: {read:?}"
    );
    let archive = ask(
        &router,
        &mcp(),
        IntentsRequest::Perform {
            activation: None,
            call: call("mail.thread.archive", &["t1"], vec![]),
            parent_window: None,
        },
    )
    .await;
    let IntentsReply::Performed(result) = archive else {
        panic!()
    };
    assert_eq!(
        *result,
        Err(CallRefusal::Unconfirmed(ConfirmEnd::Dismissed))
    );
    assert!(!router.seams.link.mail.is_archived("t1"));
}

#[tokio::test]
async fn context_looks_in_the_window_of_the_app_the_caller_names() {
    let router = router();
    let named = ask(
        &router,
        &launcher(),
        IntentsRequest::Context { app: mail_app() },
    )
    .await;
    // The fakes have no windows, so the app is asked and cannot answer.
    assert!(
        matches!(named, IntentsReply::Refused(WireRefusal::Call(_))),
        "{named:?}"
    );
}
