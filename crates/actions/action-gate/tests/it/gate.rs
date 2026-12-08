//! How a ruling becomes the next step: refused (worded from the facts), asked or let through.
//! Cedar decides; the gate only maps.

use action_core::*;
use action_gate::facts::run_facts;
use action_gate::gate::{GateInputs, Pending, gate};
use permission_core::{AskReason, DenyCode, Limited, PolicyId, Ruling};
use provenance::{SpaceId, SpaceScope, UnixSeconds};
use std::collections::BTreeMap;

fn running() -> KillSwitch {
    KillSwitch {
        all: Halt::Running,
        spaces: BTreeMap::new(),
    }
}

fn ids(names: &[&str]) -> Vec<PolicyId> {
    names.iter().map(|n| PolicyId((*n).to_owned())).collect()
}

fn denied_by(halt: &KillSwitch, names: &[&str]) -> Pending {
    decide(halt, &Ruling::Deny(ids(names)))
}

fn decide(halt: &KillSwitch, ruling: &Ruling) -> Pending {
    let space = SpaceId::parse("work").expect("space");
    let facts = run_facts(halt, &space, &Limited::Free);
    gate(&GateInputs {
        ruling,
        facts: &facts,
    })
}

#[test]
fn the_gate_maps_a_ruling_to_the_next_step() {
    let halted = {
        let mut halt = running();
        halt.all = Halt::Halted {
            since: UnixSeconds(0),
            by: HaltCause::KillChord,
        };
        halt
    };
    let w = running();
    let cases: Vec<(&str, Pending, Pending)> = vec![
        (
            "allow runs",
            decide(&w, &Ruling::Allow(vec![])),
            Pending::Run,
        ),
        (
            "ask confirms with its reasons, as ruled",
            decide(&w, &Ruling::Ask(vec![AskReason::Tainted])),
            Pending::Confirm(vec![AskReason::Tainted]),
        ),
        (
            "deny refuses",
            denied_by(&w, &[]),
            Pending::Refuse(CallRefusal::Denied(DenyCode::NotAllowed)),
        ),
        (
            "a denied grant is not allowed",
            denied_by(&w, &["grant-denied"]),
            Pending::Refuse(CallRefusal::Denied(DenyCode::NotAllowed)),
        ),
        (
            "a repeat is worded as one",
            denied_by(&w, &["repeated"]),
            Pending::Refuse(CallRefusal::Denied(DenyCode::Repeated)),
        ),
        (
            "a limit's never is worded as one",
            denied_by(&w, &["limit-never"]),
            Pending::Refuse(CallRefusal::Denied(DenyCode::Never)),
        ),
        (
            "another rule's deny outranks a limit's never",
            denied_by(&w, &["hidden-from-agents", "limit-never"]),
            Pending::Refuse(CallRefusal::Denied(DenyCode::NotAllowed)),
        ),
        (
            "a halt is worded by its scope and wins over a repeat",
            denied_by(&halted, &["repeated", "halted"]),
            Pending::Refuse(CallRefusal::Halted(SpaceScope::Any)),
        ),
    ];
    for (name, got, want) in cases {
        assert_eq!(got, want, "case: {name}");
    }
}

#[test]
fn a_halt_of_one_space_names_that_space() {
    let mut halt = running();
    let work = SpaceId::parse("work").expect("space");
    halt.spaces.insert(
        work.clone(),
        Halt::Halted {
            since: UnixSeconds(0),
            by: HaltCause::StopKey,
        },
    );
    assert_eq!(
        denied_by(&halt, &["halted"]),
        Pending::Refuse(CallRefusal::Halted(SpaceScope::Only(work)))
    );
}
