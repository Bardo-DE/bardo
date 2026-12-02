//! Settings' screen-sharing actions, called over a private bus the way actiond calls an app, with
//! an in-memory portal and desktop entries in a scratch folder: the list names who may share and
//! who could, and an app is let in or taken back only by an id the list gives.

use crate::support::{Listed, World, key, text};
use action_core::{AppRefusal, Undoable};
use action_vocab::Value;
use provenance::Integrity;
use settings_app_model::{
    Absence, AccountsPane, ProgramSubject, ScreenGrant, ShareLength, UnixSeconds,
};
use settings_app_system::screen_sharing::FakeScreenSharing;

const CALL: &str = "org.example.Call";

fn subject(id: &str) -> ProgramSubject {
    ProgramSubject(id.to_owned())
}

/// A portal that lets `Call` share, and a computer with `Call`, `Meet` and `RustDesk` installed.
async fn world(test: &str) -> World {
    let portal = FakeScreenSharing::granting(vec![ScreenGrant {
        app: subject(CALL),
        length: ShareLength::UntilRemoved,
        granted: UnixSeconds(5),
    }]);
    World::start_sharing(
        test,
        &[],
        Listed(Ok(AccountsPane::default())),
        portal,
        &[(CALL, "Call"), ("meet", "Meet"), ("rustdesk", "RustDesk")],
    )
    .await
}

fn failed(refusal: AppRefusal) -> String {
    match refusal {
        AppRefusal::Failed(why) => why.0,
        other => panic!("expected a refusal with words, got {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_list_names_who_may_share_and_who_could_and_trusts_none_of_it() {
    let world = world("sharing-list").await;
    let out = world
        .perform("settings.screen_sharing.list", &[])
        .await
        .expect("listed");
    let told = out.value.expect("a value");
    assert_eq!(
        told.value,
        Value::Text(
            "Allowed to share the screen without asking:\n\
             org.example.Call (Call): until taken back\n\
             Could be allowed:\n\
             meet (Meet)\n\
             rustdesk (RustDesk)"
                .to_owned()
        )
    );
    assert_eq!(told.label.integrity, Integrity::Untrusted);
    assert_eq!(out.undo, Undoable::No);
}

#[tokio::test(flavor = "multi_thread")]
async fn no_portal_is_a_refusal_with_words() {
    let world = World::start_sharing(
        "sharing-no-portal",
        &[],
        Listed(Ok(AccountsPane::default())),
        FakeScreenSharing::missing(Absence::NotRunning),
        &[],
    )
    .await;
    let why = failed(
        world
            .perform("settings.screen_sharing.list", &[])
            .await
            .expect_err("refused"),
    );
    assert!(why.contains("not running"), "{why}");
}

#[tokio::test(flavor = "multi_thread")]
async fn allowing_an_app_the_list_names_lets_it_in_and_undo_takes_it_back() {
    let world = world("sharing-allow").await;
    let out = world
        .perform(
            "settings.screen_sharing.allow",
            &[("app", text("rustdesk"))],
        )
        .await
        .expect("allowed");
    assert_eq!(world.portal.allowed(), [subject("rustdesk")]);
    let said = out.said.expect("words");
    assert!(said.as_str().contains("rustdesk (RustDesk)"), "{said:?}");
    let Undoable::Yes(token) = out.undo else {
        panic!("an allow can be taken back: {:?}", out.undo);
    };

    // It is on the list now, and no longer among those that could be let in.
    let listed = world
        .perform("settings.screen_sharing.list", &[])
        .await
        .expect("listed");
    let Value::Text(listing) = listed.value.expect("a value").value else {
        panic!("text");
    };
    assert!(
        listing.contains("rustdesk (RustDesk): until taken back"),
        "{listing}"
    );
    assert!(!listing.ends_with("rustdesk (RustDesk)"), "{listing}");

    world.undo(&token).await.expect("undone");
    assert_eq!(world.portal.revoked(), [subject("rustdesk")]);
    assert_eq!(
        world.undo(&token).await,
        Err(action_core::UndoFault::Gone),
        "only once"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_the_list_does_not_name_is_refused_with_the_way_to_the_list() {
    let world = world("sharing-allow-unknown").await;
    for app in ["nonexistent", "/usr/bin/rustdesk", ""] {
        let why = failed(
            world
                .perform("settings.screen_sharing.allow", &[("app", text(app))])
                .await
                .expect_err("refused"),
        );
        assert!(why.contains("settings.screen_sharing.list"), "{app}: {why}");
    }
    assert_eq!(world.portal.allowed(), []);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_that_may_already_share_is_not_allowed_again() {
    let world = world("sharing-allow-twice").await;
    let why = failed(
        world
            .perform("settings.screen_sharing.allow", &[("app", text(CALL))])
            .await
            .expect_err("refused"),
    );
    assert!(why.contains("already"), "{why}");
    assert_eq!(world.portal.allowed(), []);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_portal_saying_no_is_a_refusal_in_its_words() {
    let world = world("sharing-portal-refuses").await;
    world.portal.refuses("Screen sharing could not be changed.");
    let why = failed(
        world
            .perform("settings.screen_sharing.allow", &[("app", text("meet"))])
            .await
            .expect_err("refused"),
    );
    assert_eq!(why, "Screen sharing could not be changed.");
}

#[tokio::test(flavor = "multi_thread")]
async fn revoking_takes_an_allowed_app_back_and_has_no_undo() {
    let world = world("sharing-revoke").await;
    let out = world
        .perform("settings.screen_sharing.revoke", &[("app", text(CALL))])
        .await
        .expect("taken back");
    assert_eq!(world.portal.revoked(), [subject(CALL)]);
    assert_eq!(
        out.undo,
        Undoable::No,
        "putting an app back is an allow, which asks"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn revoking_an_app_that_may_not_share_is_refused_with_the_way_to_the_list() {
    let world = world("sharing-revoke-unknown").await;
    let why = failed(
        world
            .perform(
                "settings.screen_sharing.revoke",
                &[("app", text("rustdesk"))],
            )
            .await
            .expect_err("refused"),
    );
    assert!(why.contains("settings.screen_sharing.list"), "{why}");
    assert_eq!(world.portal.revoked(), []);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_app_argument_is_needed_and_is_text() {
    let world = world("sharing-args").await;
    for action in [
        "settings.screen_sharing.allow",
        "settings.screen_sharing.revoke",
    ] {
        let missing = world.perform(action, &[]).await.expect_err("refused");
        assert!(
            matches!(missing, AppRefusal::NeedsParam { .. }),
            "{missing:?}"
        );
        let wrong = world
            .perform(action, &[("app", key("dock.magnification"))])
            .await
            .expect_err("refused");
        assert!(failed(wrong).contains("app must be text"));
    }
    assert_eq!(world.portal.allowed(), []);
    assert_eq!(world.portal.revoked(), []);
}
