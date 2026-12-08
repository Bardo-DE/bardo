//! The terminal rows of the decision grid (cli.md section 3): `Actor::Cli`, the same in every
//! preset. A read runs; an undoable, outbound or destructive act asks; an action that asks every
//! time asks; a hidden action is denied. A standing grant
//! the person gave from the sheet is the only way to skip the ask, and it lifts nothing else.

use crate::support::*;
use action_manifest::AgentReach;
use action_vocab::Origin;
use permission_core::{AskReason, SessionSaw};
use permission_policy::{GrantState, PolicyRequest, TerminalGrant};
use provenance::{ActorKind, Effect, Integrity};

fn every_preset() -> [(&'static str, InMode); 2] {
    [("auto", pdp()), ("manual", manual())]
}

/// A call from `bardo-do`: arguments are untrusted (the person or an agent typed them), no
/// class grants exist for a terminal.
fn cli(effect: Effect, edit: impl FnOnce(&mut PolicyRequest)) -> PolicyRequest {
    with(effect, |r| {
        r.principal.kind = ActorKind::Cli;
        r.context.origin = Origin::Cli;
        r.context.args = Integrity::Untrusted;
        r.context.grant = GrantState::Once;
        r.context.terminal = TerminalGrant::NotGranted;
        edit(r);
    })
}

fn granted(r: &mut PolicyRequest) {
    r.context.terminal = TerminalGrant::Granted;
}

#[test]
#[expect(clippy::too_many_lines, reason = "a table of cases, one row each")]
fn terminal_grid() {
    use Cell::{Ask, Deny, Run};
    use Effect::{Destructive, Outbound, Read, UndoableWrite};
    // (row, effect, edit, want)
    type Edit = fn(&mut PolicyRequest);
    let rows: Vec<(&str, Effect, Edit, Cell)> = vec![
        ("read", Read, |_| {}, Run),
        ("undoable asks", UndoableWrite, |_| {}, Ask),
        ("outbound asks", Outbound, |_| {}, Ask),
        ("destructive asks", Destructive, |_| {}, Ask),
        ("ask_always read asks", Read, ask_always, Ask),
        ("ask_always undoable asks", UndoableWrite, ask_always, Ask),
        ("hidden read is denied", Read, hidden, Deny),
        ("hidden undoable is denied", UndoableWrite, hidden, Deny),
        ("hidden outbound is denied", Outbound, hidden, Deny),
        ("hidden destructive is denied", Destructive, hidden, Deny),
        ("denied consent is denied", Read, denied, Deny),
        ("read with no class grant", Read, no_grant, Run),
        (
            "undoable with trusted arguments still asks",
            UndoableWrite,
            trusted,
            Ask,
        ),
        (
            "outbound with trusted arguments still asks",
            Outbound,
            trusted,
            Ask,
        ),
        (
            "undoable with a standing grant",
            UndoableWrite,
            granted,
            Run,
        ),
        ("outbound with a standing grant", Outbound, granted, Run),
        (
            "destructive with a standing grant asks",
            Destructive,
            granted,
            Ask,
        ),
        (
            "ask_always with a standing grant asks",
            UndoableWrite,
            |r| {
                granted(r);
                ask_always(r);
            },
            Ask,
        ),
        (
            "hidden with a standing grant is denied",
            UndoableWrite,
            |r| {
                granted(r);
                hidden(r);
            },
            Deny,
        ),
        (
            "outbound grant, untrusted recipient asks",
            Outbound,
            |r| {
                granted(r);
                untrust_recipient(r);
            },
            Ask,
        ),
        (
            "outbound grant after the rule of two asks",
            Outbound,
            |r| {
                granted(r);
                r.context.saw = SessionSaw {
                    private: true,
                    untrusted: true,
                };
            },
            Ask,
        ),
        (
            "undoable grant over the mass threshold asks",
            UndoableWrite,
            |r| {
                granted(r);
                r.context.count = base_ids::Count(21);
            },
            Ask,
        ),
        ("read with a standing grant", Read, granted, Run),
    ];
    for (name, effect, edit, want) in &rows {
        for (preset, set) in every_preset() {
            let request = cli(*effect, edit);
            let ruling = set.decide(&request);
            assert_eq!(cell(&ruling), *want, "{name} ({preset}): {ruling:?}");
        }
    }
}

fn ask_always(r: &mut PolicyRequest) {
    r.resource.reach = AgentReach::AskAlways;
}
fn hidden(r: &mut PolicyRequest) {
    r.resource.reach = AgentReach::Hidden;
}
fn denied(r: &mut PolicyRequest) {
    r.context.grant = GrantState::Denied;
}
fn no_grant(r: &mut PolicyRequest) {
    r.context.grant = GrantState::None;
}
fn trusted(r: &mut PolicyRequest) {
    r.context.args = Integrity::Trusted;
}

#[test]
fn the_terminal_names_its_reason() {
    let got = pdp().decide(&cli(Effect::UndoableWrite, |_| {}));
    assert_eq!(asks(&got), [AskReason::FromTerminal], "{got:?}");
    let got = pdp().decide(&cli(Effect::Destructive, granted));
    assert_eq!(
        asks(&got),
        [AskReason::Effect(Effect::Destructive)],
        "{got:?}"
    );
    let got = pdp().decide(&cli(Effect::Outbound, |r| {
        untrust_recipient(r);
    }));
    assert!(asks(&got).contains(&AskReason::FromTerminal), "{got:?}");
    assert!(
        asks(&got)
            .iter()
            .any(|r| matches!(r, AskReason::UntrustedSink(_))),
        "{got:?}"
    );
}

#[test]
fn a_standing_grant_is_for_the_terminal_alone() {
    // The same context on any other caller is not a grant: an outside agent still takes its own row.
    let pdp = pdp();
    for kind in [ActorKind::Acp, ActorKind::Mcp] {
        let request = with(Effect::Outbound, |r| {
            r.principal.kind = kind;
            r.context.terminal = TerminalGrant::Granted;
        });
        assert_ne!(cell(&pdp.decide(&request)), Cell::Run, "{kind:?}");
    }
}
