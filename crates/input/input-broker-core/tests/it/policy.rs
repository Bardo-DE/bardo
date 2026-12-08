use crate::support::{MOUSE_GESTURES_CGROUP, MOUSE_GESTURES_UID, USER, listed, mouse_gestures};
use caller_identity_core::{Proof, Uid};
use input_broker_core::identity::{ActiveUid, Caller};
use input_broker_core::policy::{ControlGroupError, authorise};
use input_broker_wire::Kind;

const MOUSE_GESTURES_KINDS: [Kind; 3] = [
    Kind::MouseGesturesTouchpad,
    Kind::MouseGesturesWheel,
    Kind::MouseGesturesKeys,
];

fn seat(uid: Option<Uid>) -> ActiveUid {
    ActiveUid(uid)
}

#[test]
fn the_genuine_program_gets_its_own_devices() {
    for kind in MOUSE_GESTURES_KINDS {
        assert_eq!(
            authorise(kind, &mouse_gestures(), seat(Some(USER))),
            Ok(()),
            "{kind:?}"
        );
    }
}

#[test]
fn it_is_served_before_anyone_logs_in() {
    assert_eq!(
        authorise(Kind::MouseGesturesWheel, &mouse_gestures(), seat(None)),
        Ok(())
    );
}

/// One refusal: its name, the kind asked for, who asks, the active user, and why it is refused.
type Refusal = (&'static str, Kind, Caller, ActiveUid, ControlGroupError);

fn assert_refused(table: Vec<Refusal>) {
    for (name, kind, caller, active, want) in table {
        assert_eq!(authorise(kind, &caller, active), Err(want), "{name}");
    }
}

#[test]
fn refusals_of_the_wrong_role_or_a_weak_proof_table() {
    use ControlGroupError::*;
    assert_refused(vec![
        (
            "not in the table",
            Kind::MouseGesturesWheel,
            Caller {
                credential: None,
                ..mouse_gestures()
            },
            seat(Some(USER)),
            Unlisted,
        ),
        (
            "another role: the shell",
            Kind::MouseGesturesWheel,
            listed(
                "shell",
                Proof::Full,
                MOUSE_GESTURES_UID,
                MOUSE_GESTURES_CGROUP,
            ),
            seat(Some(USER)),
            WrongRole {
                have: "shell".to_owned(),
            },
        ),
        (
            "mouse_gestures proven by its control group only",
            Kind::MouseGesturesTouchpad,
            listed(
                "pad_daemon",
                Proof::Cgroup,
                MOUSE_GESTURES_UID,
                MOUSE_GESTURES_CGROUP,
            ),
            seat(Some(USER)),
            TooWeak,
        ),
    ]);
}

#[test]
fn refusals_of_the_wrong_user_or_place_table() {
    use ControlGroupError::*;
    let user_mouse_gestures =
        "/user.slice/user-1000.slice/user@1000.service/app.slice/bardo-mouse-gestures.service";
    assert_refused(vec![
        (
            "mouse_gestures running as the logged in user",
            Kind::MouseGesturesWheel,
            listed("pad_daemon", Proof::Full, USER, MOUSE_GESTURES_CGROUP),
            seat(Some(USER)),
            WrongUser,
        ),
        (
            "mouse_gestures as a user unit of the person",
            Kind::MouseGesturesWheel,
            listed(
                "pad_daemon",
                Proof::Full,
                MOUSE_GESTURES_UID,
                user_mouse_gestures,
            ),
            seat(Some(USER)),
            WrongPlace,
        ),
        (
            "mouse_gestures in a lookalike system unit",
            Kind::MouseGesturesWheel,
            listed(
                "pad_daemon",
                Proof::Full,
                MOUSE_GESTURES_UID,
                "/system.slice/bardo-mouse-gestures.service/x",
            ),
            seat(Some(USER)),
            WrongPlace,
        ),
    ]);
}

/// NEW-PI-4: every proof below the unit's own is refused for every kind, in the right place and
/// as the right user; only the unit's proof is enough.
#[test]
fn only_a_proven_unit_gets_devices_whatever_the_place_is() {
    let table: &[(&str, Proof, Result<(), ControlGroupError>)] = &[
        (
            "its control group only",
            Proof::Cgroup,
            Err(ControlGroupError::TooWeak),
        ),
        (
            "its control group and its image",
            Proof::Exe,
            Err(ControlGroupError::TooWeak),
        ),
        ("its unit", Proof::Full, Ok(())),
    ];
    for (name, proof, want) in table {
        let pad = listed(
            "pad_daemon",
            *proof,
            MOUSE_GESTURES_UID,
            MOUSE_GESTURES_CGROUP,
        );
        for kind in MOUSE_GESTURES_KINDS {
            assert_eq!(
                authorise(kind, &pad, seat(Some(USER))),
                *want,
                "mouse_gestures, {name}, {kind:?}"
            );
        }
    }
}
