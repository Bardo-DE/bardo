//! The removal question and the list's transitions.

use super::{
    RemovalAsk, RemovalStage, SpaceKey, SpaceRow, SpacesEffect, SpacesInput, SpacesState,
    spaces_step,
};

fn trip() -> RemovalAsk {
    RemovalAsk::of(SpaceKey("space-1".to_owned()), "Trip".to_owned())
}

fn ready() -> SpacesState {
    let rows = vec![
        SpaceRow {
            id: SpaceKey("space-1".to_owned()),
            name: "Trip".to_owned(),
        },
        SpaceRow {
            id: SpaceKey("space-2".to_owned()),
            name: "Work".to_owned(),
        },
    ];
    spaces_step(SpacesState::Looking, SpacesInput::Found(Ok(rows))).0
}

fn asked() -> SpacesState {
    spaces_step(
        ready(),
        SpacesInput::AskRemove(SpaceKey("space-1".to_owned())),
    )
    .0
}

#[test]
fn asking_opens_the_question_and_cancel_sends_nothing() {
    let SpacesState::Ready(ready) = asked() else {
        panic!("the list is there");
    };
    assert_eq!(ready.stage, RemovalStage::Asking(trip()));
    let (after, effects) = spaces_step(SpacesState::Ready(ready), SpacesInput::Cancel);
    assert!(effects.is_empty(), "Cancel sends nothing");
    let SpacesState::Ready(after) = after else {
        panic!("still the list");
    };
    assert_eq!(after.stage, RemovalStage::Idle);
}

#[test]
fn confirming_sends_the_removal_of_that_space_once() {
    let (after, effects) = spaces_step(asked(), SpacesInput::Confirm);
    assert_eq!(
        effects,
        [SpacesEffect::Remove {
            space: SpaceKey("space-1".to_owned()),
        }]
    );
    let (_, again) = spaces_step(after, SpacesInput::Confirm);
    assert!(
        again.is_empty(),
        "the question is gone, so a second press sends nothing"
    );
}

#[test]
fn nothing_else_is_asked_while_a_removal_is_under_way() {
    let (under_way, _) = spaces_step(asked(), SpacesInput::Confirm);
    let (after, _) = spaces_step(
        under_way,
        SpacesInput::AskRemove(SpaceKey("space-2".to_owned())),
    );
    let SpacesState::Ready(after) = after else {
        panic!("the list is there");
    };
    assert_eq!(
        after.stage,
        RemovalStage::Removing(SpaceKey("space-1".to_owned())),
        "the first removal goes on and no second question opens"
    );
}

#[test]
fn a_failed_removal_is_told_and_the_list_read_again() {
    let (under_way, _) = spaces_step(asked(), SpacesInput::Confirm);
    let (after, effects) = spaces_step(under_way, SpacesInput::Removed(Err("no".to_owned())));
    assert_eq!(
        effects,
        [SpacesEffect::Tell("no".to_owned()), SpacesEffect::Reload]
    );
    let SpacesState::Ready(after) = after else {
        panic!("the list is there");
    };
    assert_eq!(after.stage, RemovalStage::Idle);
}
