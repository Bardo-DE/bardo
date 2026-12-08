//! The signals that say something changed inside the router: the difference between two looks at
//! its state (`changes`), and what a running daemon says on a private bus when a manifest file
//! appears or the journal grows. Signals are content-free: a name, a count. (Also: a caller that may not
//! search is refused.)

use crate::support::world::{World, everything_config, mail_router};
use account_core::AppName;
use action_core::*;
use action_daemon::{Changed, changes, marks_of};
use action_fake::fake_router;
use action_router::Router;
use action_vocab::{ActionRef, CallerRole, LabelText, UndoToken};
use provenance::Actor;

fn router() -> Router<action_fake::FakeSeams> {
    fake_router(AgentConfig::default()).expect("router")
}

fn files() -> AppName {
    AppName::parse("org.bardo.Files").expect("app")
}

#[test]
fn nothing_changed_says_nothing() {
    let router = router();
    let first = marks_of(&router);
    assert_eq!(changes(&first, &marks_of(&router)), vec![]);
}

#[test]
fn a_manifest_installed_replaced_or_removed_is_a_manifest_change() {
    let router = router();
    let installed = marks_of(&router);
    let registry = |f: &dyn Fn(&mut action_context::state::RouterState)| {
        f(&mut router.state.lock().expect("lock"));
    };

    registry(&|st| {
        st.registry.remove(&files());
    });
    let removed = marks_of(&router);
    assert_eq!(
        changes(&installed, &removed),
        vec![Changed::Manifest(files())]
    );

    registry(&|st| {
        st.registry
            .insert(action_fake::files_manifest().expect("manifest"));
    });
    let again = marks_of(&router);
    assert_eq!(changes(&removed, &again), vec![Changed::Manifest(files())]);
    assert_eq!(
        changes(&installed, &again),
        vec![],
        "the same manifest is not a change"
    );

    // The same app with a different declaration is a change.
    let edited = action_fake::FILES_MANIFEST.replace("Read", "Look at");
    registry(&|st| {
        st.registry
            .insert(action_manifest::parse(&edited).expect("manifest"));
    });
    assert_eq!(
        changes(&again, &marks_of(&router)),
        vec![Changed::Manifest(files())]
    );
}

#[tokio::test]
async fn a_row_in_the_journal_or_a_change_of_one_is_a_journal_change_with_the_row_count() {
    let router = router();
    let before = marks_of(&router);
    let id = router.state.lock().expect("lock").journal.record(
        provenance::UnixSeconds(1),
        Actor::Cli,
        ActionRef {
            app: AppName::parse("org.bardo.Mail").expect("app"),
            name: provenance::ActionName::parse("mail.thread.archive").expect("action"),
        },
        LabelText::parse("Archived 1 thread").expect("words"),
        UndoToken::parse("u-1").expect("token"),
        None,
    );
    let one = marks_of(&router);
    assert_eq!(changes(&before, &one), vec![Changed::Journal(1)]);
    router
        .state
        .lock()
        .expect("lock")
        .journal
        .mark(id, UndoState::Undone { by: Actor::Cli });
    let undone = marks_of(&router);
    assert_eq!(
        changes(&one, &undone),
        vec![Changed::Journal(1)],
        "the same number of rows, one of them changed"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_caller_that_may_not_search_gets_no_hits() {
    // The compositor may halt and nothing else: searching is not its business.
    let mut config = everything_config();
    config.roles.insert(
        CallerRole::Compositor,
        vec![AppName::parse("org.bardo.Compositor").expect("app")],
    );
    config
        .roles
        .retain(|role, _| *role == CallerRole::Compositor);
    let world = Box::pin(World::serving(mail_router(), config)).await;
    let (_, compositor) = world.client(&["org.bardo.Compositor"]).await;
    let proxy = action_dbus::SearchProxy::new(&compositor)
        .await
        .expect("proxy");
    let scope = serde_json::to_string(&SearchScope::Everything).expect("scope");
    let refused = proxy.query("Invoice", &scope, 1).await;
    assert!(refused.is_err(), "{refused:?}");
}
