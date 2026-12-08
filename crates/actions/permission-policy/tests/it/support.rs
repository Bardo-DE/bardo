//! Shared rows and helpers of the policy grid tests.
#![allow(
    dead_code,
    reason = "shared test helpers: each test file uses only some of them"
)]

use account_core::consent::Usage;
use account_core::{AppName, DataClass, Isolation};
use action_manifest::AgentReach;
use action_vocab::Origin;
use base_ids::Count;
use permission_core::{AskReason, Mode, ModeRows, Ruling, SessionSaw, SinkIntegrity};
use permission_policy::*;
use provenance::{ActionName, ActorKind, Confidentiality, Effect, Integrity, SpaceId};
use std::collections::BTreeSet;

pub const CLEAN: SessionSaw = SessionSaw {
    private: false,
    untrusted: false,
};

/// A call from an outside agent with trusted arguments, under Auto: the starting point every row
/// edits.
pub fn base(effect: Effect) -> PolicyRequest {
    let mail = AppName::parse("org.bardo.Mail").expect("app");
    PolicyRequest {
        principal: PrincipalFacts {
            kind: ActorKind::Acp,
            caller: mail.clone(),
            isolation: Isolation::InProcess,
        },
        op: Op::Perform,
        resource: ActionFacts {
            app: mail,
            action: ActionName::parse("mail.message.send").expect("action"),
            effect,
            classes: BTreeSet::from([DataClass::Mail]),
            reach: AgentReach::Offered,
        },
        context: PolicyContext {
            space: SpaceId::parse("work").expect("space"),
            target_space: SpaceRelation::Same,
            args: Integrity::Trusted,
            confidentiality: Confidentiality::Public,
            usage: Usage::Interactive,
            origin: Origin::Mcp,
            count: Count(1),
            mass_at: Count(20),
            grant: GrantState::Always,
            terminal: TerminalGrant::NotGranted,
            saw: CLEAN,
            sinks: SinkIntegrity {
                recipient: Integrity::Trusted,
                destination: Integrity::Trusted,
                body: Integrity::Trusted,
                path: Integrity::Trusted,
            },
            halt: HaltFact::Running,
            repeat: false,
            limit: LimitFact::Free,
            taint: false,
            mode: Mode::Auto,
            rows: ModeRows::AUTO,
        },
    }
}

pub fn with(effect: Effect, edit: impl FnOnce(&mut PolicyRequest)) -> PolicyRequest {
    let mut request = base(effect);
    edit(&mut request);
    request
}

/// Puts the request in `mode`, with the rows that mode starts with.
pub fn in_mode(r: &mut PolicyRequest, mode: Mode) {
    r.context.mode = mode;
    r.context.rows = match mode {
        Mode::Auto => ModeRows::AUTO,
        Mode::Manual => ModeRows::MANUAL,
    };
}

/// The one built-in set, asked in one mode: `decide` puts each request in that mode first, so a
/// table can run the same rows under both.
pub struct InMode {
    pub pdp: Pdp,
    pub mode: Mode,
}

impl InMode {
    pub fn decide(&self, request: &PolicyRequest) -> Ruling {
        let mut request = request.clone();
        in_mode(&mut request, self.mode);
        self.pdp.decide(&request)
    }
}

/// The built-in set, asked in Auto.
pub fn pdp() -> InMode {
    InMode {
        pdp: Pdp::built_in().expect("loads"),
        mode: Mode::Auto,
    }
}

/// The built-in set, asked in Manual.
pub fn manual() -> InMode {
    InMode {
        pdp: Pdp::built_in().expect("loads"),
        mode: Mode::Manual,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cell {
    Run,
    Ask,
    Deny,
}

pub fn cell(ruling: &Ruling) -> Cell {
    match ruling {
        Ruling::Allow(_) => Cell::Run,
        Ruling::Ask(_) => Cell::Ask,
        Ruling::Deny(_) => Cell::Deny,
    }
}

pub fn asks(ruling: &Ruling) -> &[AskReason] {
    match ruling {
        Ruling::Ask(why) => why,
        Ruling::Deny(_) | Ruling::Allow(_) => &[],
    }
}

pub fn untrust_recipient(r: &mut PolicyRequest) {
    r.context.sinks.recipient = Integrity::Untrusted;
}
