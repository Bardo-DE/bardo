//! The named hard rules of the policy set (Rule of Two, untrusted sink) and the reasons a cell
//! gives when it asks.

use crate::support::*;
use action_manifest::ArgSink;
use permission_core::{AskReason, Ruling, SessionSaw, SinkIntegrity};
use provenance::{Effect, Integrity};

#[test]
fn rule_of_two_requires_confirm_in_every_preset() {
    let seen = SessionSaw {
        private: true,
        untrusted: true,
    };
    for (name, set) in [("auto", pdp()), ("manual", manual())] {
        let got = set.decide(&with(Effect::Outbound, |r| r.context.saw = seen));
        assert!(
            matches!(&got, Ruling::Ask(why) if why.contains(&AskReason::RuleOfTwo)),
            "{name}: {got:?}"
        );
    }
}

#[test]
fn rule_of_two_off_when_only_two_legs() {
    let rows = [
        ("no private", false, true),
        ("no untrusted", true, false),
        ("neither", false, false),
    ];
    for (name, private, untrusted) in rows {
        // Outbound always asks; with fewer than three legs it asks for the effect alone, never
        // for the Rule of Two.
        let got = pdp().decide(&with(Effect::Outbound, |r| {
            r.context.saw = SessionSaw { private, untrusted };
        }));
        assert_eq!(
            asks(&got),
            [AskReason::Effect(Effect::Outbound)],
            "{name}: {got:?}"
        );
    }
}

#[test]
fn rule_of_two_does_not_apply_to_other_effects() {
    let seen = SessionSaw {
        private: true,
        untrusted: true,
    };
    let got = pdp().decide(&with(Effect::UndoableWrite, |r| r.context.saw = seen));
    assert_eq!(cell(&got), Cell::Run, "{got:?}");
}

#[test]
fn an_untrusted_recipient_asks() {
    for effect in [Effect::Outbound, Effect::Destructive] {
        let got = pdp().decide(&with(effect, |r| {
            untrust_recipient(r);
        }));
        assert!(
            asks(&got).contains(&AskReason::UntrustedSink(ArgSink::Recipient)),
            "{effect:?}: {got:?}"
        );
    }
}

#[test]
fn every_sink_has_its_own_reason() {
    type Spoil = fn(&mut SinkIntegrity);
    let rows: [(&str, Spoil, ArgSink); 4] = [
        (
            "recipient",
            |s| s.recipient = Integrity::Untrusted,
            ArgSink::Recipient,
        ),
        (
            "destination",
            |s| s.destination = Integrity::Untrusted,
            ArgSink::Destination,
        ),
        ("path", |s| s.path = Integrity::Untrusted, ArgSink::Path),
        ("body", |s| s.body = Integrity::Untrusted, ArgSink::Body),
    ];
    for (name, edit, sink) in rows {
        let got = pdp().decide(&with(Effect::Outbound, |r| edit(&mut r.context.sinks)));
        assert_eq!(
            asks(&got),
            [AskReason::UntrustedSink(sink)],
            "{name}: {got:?}"
        );
    }
}

#[test]
fn an_untrusted_body_of_an_undoable_write_asks_as_a_tainted_cell() {
    // The untrusted-sink rule is for outbound and destructive acts; an undoable write asks only
    // because its row cannot let an untrusted value through.
    let got = pdp().decide(&with(Effect::UndoableWrite, |r| {
        r.context.sinks.body = Integrity::Untrusted;
    }));
    assert_eq!(asks(&got), [AskReason::Tainted], "{got:?}");
}

#[test]
fn the_forbid_rules_are_named_in_the_reasons() {
    let got = pdp().decide(&with(Effect::Outbound, |r| {
        r.context.saw = SessionSaw {
            private: true,
            untrusted: true,
        };
        untrust_recipient(r);
    }));
    let why = asks(&got);
    assert!(why.contains(&AskReason::RuleOfTwo), "{why:?}");
    assert!(
        why.contains(&AskReason::UntrustedSink(ArgSink::Recipient)),
        "{why:?}"
    );
}
