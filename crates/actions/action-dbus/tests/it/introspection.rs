//! The checked-in introspection files are the interfaces the skeletons declare. A change to a
//! signature changes the file in the same commit.

use action_dbus::{Bus, introspection};
use std::path::PathBuf;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../dbus")
}

#[test]
fn checked_in_introspection_matches_the_interfaces() {
    for bus in Bus::ALL {
        let path = dir().join(bus.file_name());
        let expected =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let actual = introspection(bus);
        assert!(
            actual == expected,
            "{} differs from the interfaces; it should read:\n{actual}",
            path.display()
        );
    }
}

fn members(xml: &str) -> usize {
    xml.matches("<method ").count()
        + xml.matches("<signal ").count()
        + xml.matches("<property ").count()
}

#[test]
fn every_intents_member_is_declared() {
    let xml = introspection(Bus::Intents);
    let want = [
        "interface name=\"org.bardo.Intents1.Registry\"",
        "<method name=\"Manifests\">",
        "<signal name=\"ManifestChanged\">",
        "interface name=\"org.bardo.Intents1.Index\"",
        "<method name=\"Push\">",
        "<method name=\"Reset\">",
        "interface name=\"org.bardo.Intents1.Search\"",
        "<method name=\"Query\">",
        "<method name=\"Cancel\">",
        "<signal name=\"Hits\">",
        "interface name=\"org.bardo.Intents1.Run\"",
        "<method name=\"Perform\">",
        "<method name=\"Preview\">",
        "<method name=\"Suggest\">",
        "<method name=\"Undo\">",
        "<method name=\"DryRun\">",
        "<method name=\"UndoAll\">",
        "interface name=\"org.bardo.Intents1.Context\"",
        "<method name=\"Current\">",
        "interface name=\"org.bardo.Intents1.Control\"",
        "<method name=\"Halt\">",
        "<method name=\"Resume\">",
        "<method name=\"State\">",
        "<method name=\"Journal\">",
        "<method name=\"TerminalGrants\">",
        "<method name=\"RevokeTerminalGrant\">",
        "<method name=\"StandingGrants\">",
        "<method name=\"RevokeStandingGrant\">",
        "<signal name=\"Halted\">",
        "<signal name=\"Resumed\">",
        "<signal name=\"JournalChanged\">",
        "<signal name=\"BreakerTripped\">",
        "interface name=\"org.bardo.Intents1.Request\"",
        "<method name=\"Proceed\">",
        "<signal name=\"Progress\">",
        "<signal name=\"Response\">",
    ];
    for w in want {
        assert!(xml.contains(w), "missing {w}");
    }
    // One method per `Member` of action-core, plus the Request object's Close and Proceed.
    assert_eq!(
        xml.matches("<method ").count(),
        action_wire::Member::ALL.len() + 2
    );
}

#[test]
fn provider_and_confirm_members() {
    let cases: [(Bus, &[&str]); 2] = [
        (
            Bus::IntentProvider,
            &[
                "<method name=\"Perform\">",
                "<method name=\"DryRun\">",
                "<method name=\"Undo\">",
                "<method name=\"Context\">",
                "<method name=\"Search\">",
                "<method name=\"Preview\">",
                "<method name=\"Suggest\">",
                "<method name=\"Resolve\">",
                "<signal name=\"UndoChanged\">",
                "<signal name=\"IndexStale\">",
            ],
        ),
        (
            Bus::Confirm,
            &["<method name=\"Confirm\">", "<method name=\"Cancel\">"],
        ),
    ];
    for (bus, want) in cases {
        let xml = introspection(bus);
        for w in want {
            assert!(xml.contains(w), "{bus:?} is missing {w}");
        }
    }
    assert_eq!(members(&introspection(Bus::IntentProvider)), 11);
    assert_eq!(members(&introspection(Bus::Confirm)), 2);
}

#[test]
fn calls_that_start_work_carry_an_options_dict() {
    let options = "<arg name=\"options\" type=\"a{sv}\" direction=\"in\"/>";
    // Run.Perform.
    assert_eq!(introspection(Bus::Intents).matches(options).count(), 1);
    assert_eq!(
        introspection(Bus::IntentProvider).matches(options).count(),
        3,
        "Perform, Classify and DryRun"
    );
}
