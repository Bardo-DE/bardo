//! Wire shapes and words of the wire crate.

use crate::support::*;
use action_vocab::{ActionRef, Args, CallRequest, CallerRole, Origin, TargetValue};
use action_wire::{IntentsReply, IntentsRequest, Member};
use serde::{Serialize, de::DeserializeOwned};

fn round<T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug>(value: &T) -> String {
    let json = serde_json::to_string(value).expect("json");
    let back: T = serde_json::from_str(&json).unwrap_or_else(|e| panic!("{json}: {e}"));
    assert_eq!(&back, value, "{json}");
    json
}

#[test]
fn the_cli_role_word_is_pinned() {
    assert_eq!(round(&CallerRole::Cli), r#""cli""#);
}

#[test]
fn a_dry_run_is_a_member_of_its_own() {
    let request = IntentsRequest::DryRun {
        call: CallRequest {
            action: ActionRef {
                app: app("org.bardo.Mail"),
                name: action("mail.thread.archive"),
            },
            target: TargetValue::Nothing,
            args: Args::new(),
            origin: Origin::Cli,
        },
    };
    assert_eq!(request.member(), Member::DryRun);
    round(&request);
    assert_eq!(
        IntentsRequest::ControlTerminalGrants.member(),
        Member::ControlTerminalGrants
    );
    round(&IntentsReply::TerminalGrants(vec![ActionRef {
        app: app("org.bardo.Mail"),
        name: action("mail.thread.archive"),
    }]));
}
