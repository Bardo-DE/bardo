//! What the router records in the journal, as `tracing` events in this serde form. Never content:
//! ids, kinds, decisions, codes.

use crate::call::CallEnd;
use crate::confirm::{ConfirmEnd, GrantScope};
use crate::halt::HaltCause;
use crate::undo::UndoState;
use action_vocab::{ActionRef, CallId, UndoId};
use permission_core::{BreakerTrip, GrantCaller, PolicyId, ScopeKind, StandingGrantId};
use provenance::{
    Actor, ConfirmId, ConfirmReceipt, Effect, EntityId, InputProof, SessionId, SpaceId, SpaceScope,
    UnixSeconds,
};
use serde::{Deserialize, Serialize};

/// Who decided a call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "v", rename_all = "snake_case")]
pub enum DecidedBy {
    /// Policy alone, by these rules.
    Policy(Vec<PolicyId>),
    /// The person, by this receipt.
    User(ConfirmReceipt),
}

/// How a confirmation was answered. Not `Copy`: a session-scoped grant names its session.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "v", rename_all = "snake_case")]
pub enum ConfirmAnswerKind {
    /// Yes, once or always.
    Allowed(GrantScope),
    /// Yes, and the terminal may run this action until logout.
    AllowedFromTerminal,
    /// Never: refused, and a "never" kept for it.
    Never,
    /// It ended without a yes.
    Ended(ConfirmEnd),
}

/// One thing the router records.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "v", rename_all = "snake_case")]
pub enum AuditRecord {
    /// A call ended.
    Call {
        /// When.
        at: UnixSeconds,
        /// Which.
        call: CallId,
        /// Who.
        actor: Actor,
        /// The action.
        action: ActionRef,
        /// What it touched.
        targets: Vec<EntityId>,
        /// Its effect.
        effect: Effect,
        /// The Space.
        space: SpaceId,
        /// Who decided.
        decided: DecidedBy,
        /// How it ended.
        end: CallEnd,
    },
    /// A call to an action that classifies per call was classified: both the ceiling and the
    /// effect the call was gated on are recorded. Written before the call's own record; a
    /// reclassification at the ceiling (after `ClassificationChanged`) writes another.
    Classified {
        /// When.
        at: UnixSeconds,
        /// Which call.
        call: CallId,
        /// The action.
        action: ActionRef,
        /// What was decided.
        classification: action_vocab::Classification,
    },
    /// A call that classified itself as delegating ended its delegation.
    Delegation {
        /// When.
        at: UnixSeconds,
        /// The outer call.
        call: CallId,
        /// The action it said it delegates to.
        to: ActionRef,
        /// How it ended.
        end: action_vocab::DelegationEnd,
    },
    /// A confirmation was answered.
    Confirm {
        /// When.
        at: UnixSeconds,
        /// Which.
        id: ConfirmId,
        /// How.
        answer: ConfirmAnswerKind,
        /// What the answer came from, if a yes.
        input: Option<InputProof>,
    },
    /// An undo ended.
    Undo {
        /// When.
        at: UnixSeconds,
        /// Which entry.
        entry: UndoId,
        /// Who undid it.
        by: Actor,
        /// How it ended.
        end: UndoState,
    },
    /// The person gave a standing grant ("allow always", scoped). Never the scope's content:
    /// Settings reads the grant from the store.
    StandingGranted {
        /// When.
        at: UnixSeconds,
        /// Which grant.
        grant: StandingGrantId,
        /// Whose.
        caller: GrantCaller,
        /// What kind of scope, and the action.
        kind: ScopeKind,
        /// The action it covers.
        action: ActionRef,
    },
    /// A standing grant stood in for the ask on a call (the rest of the gate still ran).
    StandingUsed {
        /// When.
        at: UnixSeconds,
        /// The call.
        call: CallId,
        /// Which grant.
        grant: StandingGrantId,
        /// Whose.
        caller: GrantCaller,
    },
    /// A permission request the person already said yes to stood in for the ask on the call it
    /// named (the rest of the gate still ran). One use.
    ApprovalUsed {
        /// When.
        at: UnixSeconds,
        /// The call that ran on it.
        call: CallId,
        /// The action.
        action: ActionRef,
    },
    /// A standing grant was revoked: the next call asks again.
    StandingRevoked {
        /// When.
        at: UnixSeconds,
        /// Which grant.
        grant: StandingGrantId,
    },
    /// Standing consent ended without the person ending it: its Space is gone, was never one
    /// The accounts service knows, or is another app's own. The grants are dropped, never moved to another
    /// Space. Never what the grants were for.
    GrantsEnded {
        /// When.
        at: UnixSeconds,
        /// Why, and how many.
        ended: permission_core::Ended,
    },
    /// A halt began or ended.
    Halt {
        /// When.
        at: UnixSeconds,
        /// Which Spaces.
        scope: SpaceScope,
        /// Why.
        cause: HaltCause,
    },
    /// The breaker tripped.
    Breaker {
        /// When.
        at: UnixSeconds,
        /// The session.
        session: SessionId,
        /// Why.
        trip: BreakerTrip,
    },
}
