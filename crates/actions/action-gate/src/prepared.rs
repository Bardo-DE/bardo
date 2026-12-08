//! What a call is once the router has looked at it: the data every later stage reads, and the
//! small pure facts derived from it (who the actor is, what the arguments hash to).

use crate::gate::Pending;
use account_core::GrantId;
use account_core::consent::{GrantScope, Usage, Verdict};
use action_context::who::Who;
use action_core::{ActivationToken, ArgDigest, CallRefusal, GoalKey};
use action_manifest::ActionDecl;
use action_vocab::{
    ActionRef, Args, CallId, CallRequest, ParamName, TargetValue, Value, WindowKey,
};
use permission_core::{GrantCaller, Ruling};
use permission_policy::GrantState;
use provenance::{Effect, EntityId, SpaceId};

/// A call that ended before it reached the gate.
#[derive(Debug, Clone)]
pub struct Early {
    pub id: CallId,
    pub who: Who,
    pub action: ActionRef,
    pub effect: Effect,
    pub space: SpaceId,
    pub refusal: CallRefusal,
}

/// A call ready to be driven.
#[derive(Debug, Clone)]
pub struct Prepared {
    pub id: CallId,
    pub who: Who,
    pub space: SpaceId,
    pub decl: ActionDecl,
    pub request: CallRequest,
    pub ruling: Ruling,
    pub pending: Pending,
    pub goal: GoalKey,
    pub digest: ArgDigest,
    pub window: Option<WindowKey>,
    pub targets: Vec<EntityId>,
    /// The launcher's activation token, for the app's `Perform` only.
    pub activation: Option<ActivationToken>,
    /// How the call was classified, for an action that classifies per call. `decl.effect` is
    /// already the effect it used.
    pub classified: Option<action_vocab::Classification>,
    /// What standing grants say about the call; none for the person's own calls.
    pub standing: Option<crate::standing_ctx::StandingCtx>,
}

/// The things a target names, if it names things.
#[must_use]
pub fn entities(target: &TargetValue) -> Vec<EntityId> {
    match target {
        TargetValue::Entities(ids) => ids.clone(),
        TargetValue::Nothing
        | TargetValue::Handles(_)
        | TargetValue::Text(_)
        | TargetValue::Files(_) => vec![],
    }
}

/// A stable hash of what a call is about: the same action, target (things or files) and argument
/// values.
#[must_use]
pub fn digest(target: &TargetValue, args: &Args) -> ArgDigest {
    let values: std::collections::BTreeMap<&ParamName, &Value> =
        args.iter().map(|(k, v)| (k, &v.value)).collect();
    let bytes = serde_json::to_vec(&(target, values)).unwrap_or_default();
    let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    });
    ArgDigest(hash)
}

/// What a consent verdict says of the grant behind it, as the policy reads it.
#[must_use]
pub fn grant_state(v: &Verdict) -> GrantState {
    match v {
        Verdict::Granted {
            scope: GrantScope::Always,
            ..
        } => GrantState::Always,
        // A grant for one launcher session holds now but is not standing: like a once.
        Verdict::Granted {
            scope: GrantScope::Once | GrantScope::Session(_),
            ..
        } => GrantState::Once,
        Verdict::Ask => GrantState::None,
        Verdict::Denied => GrantState::Denied,
    }
}

/// What a grant the person gives with "always" is keyed by: one per data class, for the whole
/// app in this Space.
#[must_use]
pub fn grants_for(
    prepared: &Prepared,
    id: &GrantId,
    at: provenance::UnixSeconds,
    caller: &GrantCaller,
) -> Vec<permission_core::ActionGrant> {
    prepared
        .decl
        .classes
        .iter()
        .map(|class| account_core::consent::Grant {
            id: id.clone(),
            key: permission_core::ActionGrantKey {
                caller: caller.clone(),
                owner: prepared.request.action.app.clone(),
                target: permission_core::GrantTarget::App,
                class: *class,
                usage: Usage::Interactive,
                space: provenance::SpaceScope::Only(prepared.space.clone()),
            },
            decision: account_core::consent::Decision::Allow,
            scope: GrantScope::Always,
            at,
        })
        .collect()
}
