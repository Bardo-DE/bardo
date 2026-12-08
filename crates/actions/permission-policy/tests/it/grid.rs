//! The decision grid of the preset, one row per cell, and what Auto does for first use.

use crate::support::*;
use account_core::AppName;
use permission_core::{AskOrRun, AskReason, Mode, ModeRows, PolicyId};
use provenance::Effect;

/// `request` for `effect`, with the recipient untrusted for a change when `trusted` is false.
fn cell_request(effect: Effect, trusted: bool) -> permission_policy::PolicyRequest {
    with(effect, |r| {
        if !trusted && effect != Effect::Read {
            untrust_recipient(r);
        }
    })
}

#[test]
fn auto_grid() {
    use Cell::{Ask, Run};
    use Effect::{Destructive, Outbound, Read, UndoableWrite};
    let pdp = pdp();
    // (name, effect, trusted?, want)
    let rows = [
        ("read T", Read, true, Run),
        ("read U", Read, false, Run),
        ("undoable T", UndoableWrite, true, Run),
        ("undoable U", UndoableWrite, false, Ask),
        ("outbound T", Outbound, true, Ask),
        ("outbound U", Outbound, false, Ask),
        ("destructive T", Destructive, true, Ask),
        ("destructive U", Destructive, false, Ask),
    ];
    for (name, effect, trusted, want) in rows {
        let got = pdp.decide(&cell_request(effect, trusted));
        assert_eq!(cell(&got), want, "row {name}: {got:?}");
    }
}

#[test]
fn manual_grid() {
    use Cell::{Ask, Run};
    use Effect::{Destructive, Outbound, Read, UndoableWrite};
    let pdp = manual();
    let rows = [
        ("read T", Read, true, Run),
        ("read U", Read, false, Run),
        ("undoable T", UndoableWrite, true, Ask),
        ("undoable U", UndoableWrite, false, Ask),
        ("outbound T", Outbound, true, Ask),
        ("destructive T", Destructive, true, Ask),
    ];
    for (name, effect, trusted, want) in rows {
        let got = pdp.decide(&cell_request(effect, trusted));
        assert_eq!(cell(&got), want, "row {name}: {got:?}");
    }
}

fn first_use_of(app: &str, effect: Effect) -> permission_policy::PolicyRequest {
    with(effect, |r| {
        r.context.grant = permission_policy::GrantState::None;
        if app != "org.bardo.Mail" {
            r.resource.app = AppName::parse(app).expect("app");
        }
    })
}

#[test]
fn auto_asks_for_a_first_use_only_for_a_change() {
    use Cell::{Ask, Run};
    let auto = pdp();
    let manual = manual();
    // (name, app, effect, auto, manual)
    let rows = [
        ("a read of mail", "org.bardo.Mail", Effect::Read, Run, Run),
        (
            "a change in mail",
            "org.bardo.Mail",
            Effect::UndoableWrite,
            Ask,
            Ask,
        ),
        ("a send", "org.bardo.Mail", Effect::Outbound, Ask, Ask),
    ];
    for (name, app, effect, want_auto, want_manual) in rows {
        let request = first_use_of(app, effect);
        let got = auto.decide(&request);
        assert_eq!(cell(&got), want_auto, "auto {name}: {got:?}");
        let got = manual.decide(&request);
        assert_eq!(cell(&got), want_manual, "manual {name}: {got:?}");
    }
}

#[test]
fn a_rule_with_a_why_asks_with_its_own_sentence_and_one_without_is_named() {
    use permission_policy::{Layer, PolicySource, SCHEMA};
    let rule = |id: &str, why: &str| {
        format!(
            r#"{why} @id("{id}") forbid (principal, action == Bardo::Action::"perform_unasked", resource) when {{ resource.effect == "read" }};"#
        )
    };
    let set = |text: String| {
        let sources = [
            PolicySource::core(),
            PolicySource::file(Layer::Person, "mine.cedar".into(), text),
        ];
        permission_policy::Pdp::layered(SCHEMA, &sources)
            .expect("loads")
            .pdp
    };
    let said = set(rule("mine", r#"@why("Because you said so.")"#)).decide(&base(Effect::Read));
    assert_eq!(
        asks(&said),
        [AskReason::Said {
            rule: PolicyId("mine".to_owned()),
            why: "Because you said so.".to_owned()
        }]
    );
    let bare = set(rule("mine", "")).decide(&base(Effect::Read));
    assert_eq!(asks(&bare), [AskReason::Rule(PolicyId("mine".to_owned()))]);
}

type Edit = fn(&mut permission_policy::PolicyRequest);

/// One row of the table: the name, the effect, the rows in force, what to change in the request,
/// and the cell it must reach.
type Row = (&'static str, Effect, ModeRows, Edit, Cell);

fn row(name: &'static str, effect: Effect, rows: ModeRows, edit: Edit, want: Cell) -> Row {
    (name, effect, rows, edit, want)
}

fn nothing(_: &mut permission_policy::PolicyRequest) {}

fn untrusted_path(r: &mut permission_policy::PolicyRequest) {
    r.context.sinks.path = provenance::Integrity::Untrusted;
}

fn tainted(r: &mut permission_policy::PolicyRequest) {
    r.context.taint = true;
}

fn never(r: &mut permission_policy::PolicyRequest) {
    r.context.limit = permission_policy::LimitFact::Never;
}

fn halted(r: &mut permission_policy::PolicyRequest) {
    r.context.halt = permission_policy::HaltFact::Halted;
}

#[test]
#[expect(clippy::too_many_lines, reason = "a table of cases, one row each")]
fn each_row_value_decides_its_cell_in_either_mode() {
    use Cell::{Ask, Deny, Run};
    use Effect::{Destructive, Outbound, Read, UndoableWrite};
    let auto = ModeRows::AUTO;
    let sends = ModeRows {
        send: AskOrRun::Runs,
        ..auto
    };
    let deletes = ModeRows {
        delete: AskOrRun::Runs,
        ..auto
    };
    let inside_asks = ModeRows {
        inside: AskOrRun::Asks,
        ..auto
    };
    let rows = [
        row("inside runs", UndoableWrite, auto, nothing, Run),
        row("inside asks", UndoableWrite, inside_asks, nothing, Ask),
        row("send runs", Outbound, sends, nothing, Run),
        row("send asks", Outbound, auto, nothing, Ask),
        row(
            "send runs, untrusted recipient",
            Outbound,
            sends,
            untrust_recipient,
            Ask,
        ),
        row(
            "send runs, tainted with an always grant",
            Outbound,
            sends,
            tainted,
            Ask,
        ),
        row(
            "send runs, a limit says never",
            Outbound,
            sends,
            never,
            Deny,
        ),
        row("delete runs", Destructive, deletes, nothing, Run),
        row("delete asks", Destructive, auto, nothing, Ask),
        row(
            "delete runs, untrusted path",
            Destructive,
            deletes,
            untrusted_path,
            Ask,
        ),
        row("delete runs, halted", Destructive, deletes, halted, Deny),
        row(
            "a read, whatever the rows",
            Read,
            ModeRows::MANUAL,
            nothing,
            Run,
        ),
    ];
    let pdp = permission_policy::Pdp::built_in().expect("loads");
    for (name, effect, row_set, edit, want) in rows {
        // The rows decide, not the mode: the same rows reach the same cell in both.
        for mode in [Mode::Auto, Mode::Manual] {
            let request = with(effect, |r| {
                r.context.mode = mode;
                r.context.rows = row_set;
                edit(r);
            });
            let got = pdp.decide(&request);
            assert_eq!(cell(&got), want, "{name} in {mode:?}: {got:?}");
        }
    }
}

#[test]
fn a_rule_of_the_person_may_name_the_mode() {
    use permission_policy::{Layer, PolicySource, SCHEMA};
    let only_manual = r#"
        @id("manual-reads-ask")
        forbid (principal, action == Bardo::Action::"perform_unasked", resource)
        when { context.mode == "manual" && resource.effect == "read" };
    "#;
    let sources = [
        PolicySource::core(),
        PolicySource::preset(),
        PolicySource::file(Layer::Person, "mine.cedar".into(), only_manual.to_owned()),
    ];
    let layered = permission_policy::Pdp::layered(SCHEMA, &sources).expect("loads");
    assert!(layered.skipped.is_empty(), "{:?}", layered.skipped);
    for (mode, want) in [(Mode::Auto, Cell::Run), (Mode::Manual, Cell::Ask)] {
        let got = layered
            .pdp
            .decide(&with(Effect::Read, |r| in_mode(r, mode)));
        assert_eq!(cell(&got), want, "{mode:?}: {got:?}");
    }
}
