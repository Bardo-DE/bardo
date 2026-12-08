//! An app's own Space is that app's alone: a call over it from any other connection is refused
//! whatever the grants say, and its owner's own calls go on as before.

use crate::support::*;
use action_core::*;
use permission_core::DenyCode;

fn ready_in(router: &action_router::Router<action_fake::FakeSeams>, in_space: &str) {
    grant_mail(router, in_space);
}

#[tokio::test]
async fn a_call_over_another_apps_own_space_is_refused_even_with_every_grant() {
    let router = router();
    ready_in(&router, "app:org.bardo.Mail:1");
    act_in(&router, &mcp(), "app:org.bardo.Mail:1");
    let outcome = perform(&router, call("mail.thread.read", &["t1"], vec![])).await;
    assert_eq!(outcome, Err(CallRefusal::Denied(DenyCode::NotAllowed)));
    assert!(
        router.seams.confirmer.requests().is_empty(),
        "no one is asked"
    );
}

#[tokio::test]
async fn the_owner_shared_and_outside_spaces_go_on_as_before() {
    for in_space in ["app:org.example.Agent:1", "work", "desktop"] {
        let router = router();
        ready_in(&router, in_space);
        act_in(&router, &mcp(), in_space);
        let outcome = perform(&router, call("mail.thread.read", &["t1"], vec![])).await;
        assert_ne!(
            outcome,
            Err(CallRefusal::Denied(DenyCode::NotAllowed)),
            "{in_space}: {outcome:?}"
        );
    }
}
