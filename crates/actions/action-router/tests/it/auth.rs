//! Who may call which member of Intents1.

use action_router::*;
use action_vocab::CallerRole;
use action_wire::Member;

fn role_set(member: Member) -> Vec<CallerRole> {
    CallerRole::ALL
        .into_iter()
        .filter(|r| permits(*r, member))
        .collect()
}

#[test]
fn only_control_resumes_and_only_the_compositor_and_control_halt() {
    assert_eq!(role_set(Member::ControlResume), [CallerRole::Control]);
    assert_eq!(
        role_set(Member::ControlHalt),
        [CallerRole::Compositor, CallerRole::Control]
    );
}

#[test]
fn every_member_is_reachable_by_some_role_and_the_registry_by_all() {
    for member in Member::ALL {
        assert!(!role_set(member).is_empty(), "{member:?} has no caller");
    }
    assert_eq!(role_set(Member::Manifests).len(), CallerRole::ALL.len());
}

#[test]
fn a_caller_acts_in_the_first_of_its_roles_that_may_make_the_call() {
    use std::collections::BTreeSet;
    let shell = BTreeSet::from([
        CallerRole::Launcher,
        CallerRole::Confirm,
        CallerRole::Control,
    ]);
    assert_eq!(
        acting_role(&shell, Member::Perform),
        Some(CallerRole::Launcher),
        "shell performs as the person"
    );
    assert_eq!(
        acting_role(&shell, Member::ControlResume),
        Some(CallerRole::Control)
    );
    let plain = BTreeSet::new();
    assert_eq!(
        acting_role(&plain, Member::SearchQuery),
        Some(CallerRole::App)
    );
    assert_eq!(
        acting_role(&plain, Member::ControlHalt),
        None,
        "a plain app cannot halt"
    );
}

#[test]
fn a_terminal_gets_exactly_the_members_bardo_do_uses() {
    let cli: Vec<Member> = Member::ALL
        .into_iter()
        .filter(|m| permits(CallerRole::Cli, *m))
        .collect();
    assert_eq!(
        cli,
        [
            Member::Manifests,
            Member::SearchQuery,
            Member::SearchCancel,
            Member::Perform,
            Member::DryRun,
            Member::Undo,
            Member::Context,
            Member::ControlJournal,
        ]
    );
}

#[test]
fn only_the_control_centre_shows_and_revokes_what_the_terminal_may_do_unasked() {
    assert_eq!(
        role_set(Member::ControlTerminalGrants),
        [CallerRole::Control]
    );
    assert_eq!(
        role_set(Member::ControlTerminalRevoke),
        [CallerRole::Control]
    );
}
