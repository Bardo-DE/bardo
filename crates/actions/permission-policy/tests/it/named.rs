//! The other named rules of the table of actions.md section 4.4, the launcher and Mcp rows, and
//! the single-query operations.

use crate::support::*;
use action_manifest::AgentReach;
use action_vocab::Origin;
use base_ids::Count;
use permission_core::{AskReason, PolicyId, Ruling, SessionSaw};
use permission_policy::*;
use provenance::{ActorKind, Effect};

#[test]
fn cells_that_ask_without_a_rule_say_why() {
    let rows = [
        (
            "the effect itself",
            with(Effect::Destructive, |_| {}),
            AskReason::Effect(Effect::Destructive),
        ),
        (
            "an untrusted recipient of a change",
            with(Effect::UndoableWrite, untrust_recipient),
            AskReason::Tainted,
        ),
    ];
    for (name, request, want) in rows {
        let got = pdp().decide(&request);
        assert_eq!(asks(&got), [want], "{name}: {got:?}");
    }
}

#[test]
#[expect(clippy::too_many_lines, reason = "a table of cases, one row each")]
fn the_named_rules_of_the_table_ask_or_deny() {
    let rows: Vec<(&str, PolicyRequest, Cell, Option<AskReason>)> = vec![
        (
            "other Space",
            with(Effect::Read, |r| {
                r.context.target_space = SpaceRelation::Other;
            }),
            Cell::Ask,
            Some(AskReason::CrossSpace),
        ),
        (
            "unbound Space reads freely",
            with(Effect::Read, |r| {
                r.context.target_space = SpaceRelation::Unbound;
            }),
            Cell::Run,
            None,
        ),
        (
            "mass",
            with(Effect::UndoableWrite, |r| r.context.count = Count(21)),
            Cell::Ask,
            Some(AskReason::Mass(Count(21))),
        ),
        (
            "at the mass threshold",
            with(Effect::UndoableWrite, |r| r.context.count = Count(20)),
            Cell::Run,
            None,
        ),
        (
            "a read of many things",
            with(Effect::Read, |r| r.context.count = Count(500)),
            Cell::Run,
            None,
        ),
        (
            "ask always",
            with(Effect::Read, |r| r.resource.reach = AgentReach::AskAlways),
            Cell::Ask,
            Some(AskReason::AskAlways),
        ),
        (
            "first use of a read",
            with(Effect::Read, |r| r.context.grant = GrantState::None),
            Cell::Run,
            None,
        ),
        (
            "first use",
            with(Effect::UndoableWrite, |r| {
                r.context.grant = GrantState::None;
            }),
            Cell::Ask,
            Some(AskReason::FirstUse),
        ),
        (
            "grant once",
            with(Effect::UndoableWrite, |r| {
                r.context.grant = GrantState::Once;
            }),
            Cell::Ask,
            Some(AskReason::FirstUse),
        ),
        (
            "hidden from an agent",
            with(Effect::Read, |r| r.resource.reach = AgentReach::Hidden),
            Cell::Deny,
            None,
        ),
        (
            "grant denied",
            with(Effect::Read, |r| r.context.grant = GrantState::Denied),
            Cell::Deny,
            None,
        ),
    ];
    for (name, request, want, reason) in rows {
        let got = pdp().decide(&request);
        assert_eq!(cell(&got), want, "row {name}: {got:?}");
        if let Some(reason) = reason {
            assert!(asks(&got).contains(&reason), "row {name}: {got:?}");
        }
    }
}

#[test]
fn a_deny_names_the_forbid() {
    let got = pdp().decide(&with(Effect::Read, |r| {
        r.resource.reach = AgentReach::Hidden;
    }));
    assert_eq!(
        got,
        Ruling::Deny(vec![PolicyId("hidden-from-agents".into())])
    );
}

#[test]
fn the_person_through_the_launcher_skips_policy() {
    let from_launcher = |effect, edit: fn(&mut PolicyRequest)| {
        with(effect, |r| {
            r.principal.kind = ActorKind::User;
            r.context.origin = Origin::Launcher;
            r.context.grant = GrantState::None;
            r.resource.reach = AgentReach::Hidden;
            edit(r);
        })
    };
    for effect in [Effect::UndoableWrite, Effect::Outbound, Effect::Destructive] {
        let got = pdp().decide(&from_launcher(effect, |_| {}));
        assert_eq!(cell(&got), Cell::Run, "{effect:?}: {got:?}");
    }
    // A hidden action is still the person's; a model standing in for the person is not.
    let impostor = with(Effect::Read, |r| {
        r.principal.kind = ActorKind::Acp;
        r.context.origin = Origin::Launcher;
        r.resource.reach = AgentReach::Hidden;
    });
    assert_eq!(cell(&pdp().decide(&impostor)), Cell::Deny);
}

#[test]
fn an_mcp_client_reads_and_otherwise_asks() {
    let mcp = |effect, edit: fn(&mut PolicyRequest)| {
        with(effect, |r| {
            r.principal.kind = ActorKind::Mcp;
            r.context.origin = Origin::Mcp;
            edit(r);
        })
    };
    let pdp = pdp();
    assert_eq!(cell(&pdp.decide(&mcp(Effect::Read, |_| {}))), Cell::Run);
    assert_eq!(
        cell(&pdp.decide(&mcp(Effect::UndoableWrite, |_| {}))),
        Cell::Ask
    );
    let other = mcp(Effect::Read, |r| {
        r.context.target_space = SpaceRelation::Other;
    });
    assert_eq!(
        cell(&pdp.decide(&other)),
        Cell::Deny,
        "other Space is a refusal for Mcp"
    );
}

#[test]
fn other_operations_are_one_query() {
    let pdp = pdp();
    for op in [
        Op::Search,
        Op::Preview,
        Op::Suggest,
        Op::ReadContext,
        Op::Undo,
        Op::IndexPush,
    ] {
        let got = pdp.decide(&with(Effect::Read, |r| r.op = op));
        assert_eq!(cell(&got), Cell::Run, "{op:?}: {got:?}");
        let hidden = with(Effect::Read, |r| {
            r.op = op;
            r.resource.reach = AgentReach::Hidden;
        });
        assert_eq!(cell(&pdp.decide(&hidden)), Cell::Deny, "{op:?} hidden");
    }
}

#[test]
fn nothing_loosens_the_hard_rules() {
    for (name, set) in [("auto", pdp()), ("manual", manual())] {
        for effect in [Effect::Outbound, Effect::Destructive] {
            let bad_sink = set.decide(&with(effect, |r| {
                r.context.sinks.path = provenance::Integrity::Untrusted;
            }));
            assert_eq!(cell(&bad_sink), Cell::Ask, "{name} {effect:?}");
        }
        let seen = SessionSaw {
            private: true,
            untrusted: true,
        };
        let two = set.decide(&with(Effect::Outbound, |r| r.context.saw = seen));
        assert_eq!(cell(&two), Cell::Ask, "{name}");
    }
}

fn denied_by(ruling: &Ruling) -> Vec<String> {
    match ruling {
        Ruling::Deny(ids) => ids.iter().map(|id| id.0.clone()).collect(),
        Ruling::Ask(_) | Ruling::Allow(_) => vec![],
    }
}

#[test]
fn a_fact_that_refuses_denies_by_its_rule_whatever_else_is_granted() {
    let rows: Vec<(&str, PolicyRequest, &str)> = vec![
        (
            "a halt",
            with(Effect::Read, |r| r.context.halt = HaltFact::Halted),
            "halted",
        ),
        (
            "an exact repeat",
            with(Effect::Read, |r| r.context.repeat = true),
            "repeated",
        ),
        (
            "a limit of never",
            with(Effect::Read, |r| r.context.limit = LimitFact::Never),
            "limit-never",
        ),
    ];
    for (name, request, rule) in rows {
        let got = pdp().decide(&request);
        assert_eq!(denied_by(&got), [rule], "row {name}: {got:?}");
    }
}

#[test]
fn a_limit_of_ask_asks_a_call_that_would_run_or_be_reviewed() {
    for effect in [Effect::Read, Effect::UndoableWrite] {
        let got = pdp().decide(&with(effect, |r| r.context.limit = LimitFact::Ask));
        assert_eq!(asks(&got), [AskReason::AskAlways], "{effect:?}: {got:?}");
    }
    let got = pdp().decide(&with(Effect::UndoableWrite, |r| {
        r.context.limit = LimitFact::Ask;
        r.context.grant = GrantState::None;
    }));
    assert_eq!(
        asks(&got),
        [AskReason::FirstUse, AskReason::AskAlways],
        "{got:?}"
    );
}

#[test]
fn a_tainted_always_grant_asks_with_the_taint_reason_and_only_for_a_change() {
    let rows = [
        (
            "tainted change",
            Effect::UndoableWrite,
            GrantState::Always,
            true,
            Cell::Ask,
        ),
        (
            "tainted but only a read",
            Effect::Read,
            GrantState::Always,
            true,
            Cell::Run,
        ),
        (
            "clean change",
            Effect::UndoableWrite,
            GrantState::Always,
            false,
            Cell::Run,
        ),
    ];
    for (name, effect, grant, taint, want) in rows {
        let got = pdp().decide(&with(effect, |r| {
            r.context.grant = grant;
            r.context.taint = taint;
        }));
        assert_eq!(cell(&got), want, "row {name}: {got:?}");
        if want == Cell::Ask {
            assert_eq!(asks(&got), [AskReason::Tainted], "row {name}");
        }
    }
    let user = pdp().decide(&with(Effect::UndoableWrite, |r| {
        r.principal.kind = ActorKind::User;
        r.context.origin = Origin::Launcher;
        r.context.taint = true;
    }));
    assert_eq!(cell(&user), Cell::Run, "the person's own act: {user:?}");
}

#[test]
fn a_first_use_still_says_first_use_when_the_caller_is_tainted() {
    let got = pdp().decide(&with(Effect::UndoableWrite, |r| {
        r.context.grant = GrantState::None;
        r.context.taint = true;
    }));
    assert_eq!(asks(&got), [AskReason::FirstUse], "{got:?}");
}
