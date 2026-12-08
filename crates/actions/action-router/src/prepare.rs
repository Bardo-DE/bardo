//! Everything decided about a call before the first await: who acts, what the arguments are
//! and what they are worth, what standing consent says, what Cedar rules, and where the gate
//! sends the call. Pure over the router's state and its clock.

use crate::router::Router;
use crate::seams::{GrantStore, Seams};
use account_core::consent::{Usage, Verdict};
use action_context::labels::{
    agent_integrity, args_confidentiality, label_args, plain_target, sink_integrity,
};
use action_context::session::{
    CloseCause, SessionEffect, SessionEvent, SessionState, session_step,
};
use action_context::spacing::relation_of;
use action_context::state::{RouterState, SessionRecord};
use action_context::who::Who;
use action_core::{CallRefusal, GoalKey, repeated};
use action_gate::argcheck::{check_call, target_name};
use action_gate::consent::consent_for;
use action_gate::facts::{RunFacts, run_facts, taint_fact};
use action_gate::gate::{GateInputs, Pending, gate};
use action_gate::may_make::may_make;
use action_gate::prepared::{Early, Prepared, digest, entities, grant_state};
use action_gate::standing_ctx::StandingCtx;
use action_manifest::ActionDecl;
use action_vocab::{CallId, CallRequest, Classification, WindowKey};
use base_ids::Count;
use base_time::Clock as _;
use permission_core::{
    ActionGrant, DenyCode, LimitCall, Limited, Mode, ModeRows, Ruling, SpaceAccess, space_access,
};
use permission_policy::{
    ActionFacts, Op, PolicyContext, PolicyRequest, PrincipalFacts, SpaceRelation,
};
use provenance::{Effect, SpaceId, SpaceScope};

/// Why a session takes no call: it is over, or the breaker paused it.
fn admit(record: &SessionRecord) -> Result<(), CallRefusal> {
    if let SessionState::Closed(cause) = record.state {
        return Err(match cause {
            CloseCause::Closed | CloseCause::SpaceHalted => {
                CallRefusal::Halted(SpaceScope::Only(record.space.clone()))
            }
        });
    }
    match session_step(record.state, SessionEvent::Perform)
        .1
        .into_iter()
        .next()
    {
        Some(SessionEffect::Refuse(why)) => Err(why),
        _ => Ok(()),
    }
}

/// What the router has worked out about a call before it asks Cedar.
struct Facts<'a> {
    who: &'a Who,
    decl: &'a ActionDecl,
    request: &'a CallRequest,
    record: &'a SessionRecord,
    consent: &'a Verdict,
    count: Count,
    relation: SpaceRelation,
    run: &'a RunFacts,
    repeat: bool,
    taint: bool,
    mode: Mode,
    rows: ModeRows,
}

impl<S: Seams> Router<S> {
    /// The request Cedar rules on.
    fn policy_request(&self, f: &Facts<'_>) -> PolicyRequest {
        let saw = f.record.saw;
        let args = f
            .request
            .args
            .values()
            .map(|a| a.label.integrity)
            .chain([agent_integrity(&saw)])
            .min()
            .unwrap_or(provenance::Integrity::Trusted);
        PolicyRequest {
            principal: PrincipalFacts {
                kind: f.who.actor.kind(),
                caller: f.who.caller.app.name.clone(),
                isolation: f.who.caller.app.isolation,
            },
            op: Op::Perform,
            resource: ActionFacts {
                app: f.request.action.app.clone(),
                action: f.decl.name.clone(),
                effect: f.decl.effect,
                classes: f.decl.classes.clone(),
                reach: f.decl.reach,
            },
            context: PolicyContext {
                space: f.record.space.clone(),
                target_space: f.relation,
                args,
                confidentiality: args_confidentiality(&f.request.args),
                usage: Usage::Interactive,
                origin: f.request.origin,
                count: f.count,
                mass_at: self.agent_config().mass_at,
                grant: grant_state(f.consent),
                terminal: self.terminal.held(f.who, &f.request.action),
                saw,
                sinks: sink_integrity(f.decl, &f.request.args),
                halt: f.run.halt,
                repeat: f.repeat,
                limit: f.run.limit,
                taint: f.taint,
                mode: f.mode,
                rows: f.rows,
            },
        }
    }

    /// Decides everything about a call that needs no await. `Early` ends the call at once
    /// (an unknown action, bad arguments, a paused or closed session).
    pub(crate) fn prepare(
        &self,
        who: &Who,
        request: CallRequest,
        window: Option<WindowKey>,
    ) -> Result<Prepared, Box<Early>> {
        self.prepare_as(None, None, who, request, window)
    }

    /// `prepare` for a call that may have been classified: the call keeps `id` if it has one,
    /// and its effect, for Cedar, the taint rule and the audit, is the effect the classification
    /// used (never above the declared one).
    pub(crate) fn prepare_as(
        &self,
        id: Option<CallId>,
        class: Option<Classification>,
        who: &Who,
        request: CallRequest,
        window: Option<WindowKey>,
    ) -> Result<Prepared, Box<Early>> {
        let grants = self.seams.grants().grants();
        let mut st = self.locked();
        let id = id.unwrap_or_else(|| CallId(u64::from(st.mint())));
        let early = |effect: Effect, refusal: CallRefusal| {
            Box::new(Early {
                id,
                who: who.clone(),
                action: request.action.clone(),
                effect,
                space: SpaceId::desktop(),
                refusal,
            })
        };
        let Some(mut decl) = st.registry.action(&request.action).cloned() else {
            let why = CallRefusal::NoSuchAction(request.action.clone());
            return Err(early(Effect::Read, why));
        };
        // The pseudo-app of the external agents is the host's alone. The host's role makes one
        // other kind of call: the agent's own tool calls over its per-session edge, which are
        // exactly the actions an MCP client is offered (reach `Offered`, not host-only).
        if !may_make(&st.registry, who.role, &request.action, &decl) {
            return Err(early(
                decl.effect,
                CallRefusal::Denied(DenyCode::NotAllowed),
            ));
        }
        if let Some(c) = &class {
            decl.effect = c.used.min(decl.effect);
        }
        match &who.session {
            None => Ok(Self::prepare_person(id, who, request, decl, window)),
            Some(session) => {
                let Some(record) = st.sessions.get(session) else {
                    return Err(early(decl.effect, CallRefusal::Halted(SpaceScope::Any)));
                };
                self.prepare_agent(&st, record, id, who, request, decl, window, &grants, class)
            }
        }
    }

    /// A call an agent made: arguments labelled and checked, then consent, Cedar and the gate.
    #[expect(
        clippy::too_many_arguments,
        reason = "the gate's inputs are gathered once by the caller and handed over as they are"
    )]
    #[expect(
        clippy::too_many_lines,
        reason = "one sequence of steps over shared locals, in the order the rules apply; the parts have no use apart"
    )]
    fn prepare_agent(
        &self,
        st: &RouterState,
        record: &SessionRecord,
        id: CallId,
        who: &Who,
        request: CallRequest,
        decl: ActionDecl,
        window: Option<WindowKey>,
        grants: &[ActionGrant],
        classified: Option<Classification>,
    ) -> Result<Prepared, Box<Early>> {
        let space = record.space.clone();
        let action = request.action.clone();
        let end = |refusal: CallRefusal| {
            Box::new(Early {
                id,
                who: who.clone(),
                action: action.clone(),
                effect: decl.effect,
                space: space.clone(),
                refusal,
            })
        };
        admit(record).map_err(end)?;
        // An app's own Space is that app's alone, whatever the grants or the policy would say.
        if let SpaceAccess::Refused(_) =
            space_access(&SpaceScope::Only(space.clone()), &who.caller.app.name)
        {
            return Err(end(CallRefusal::Denied(DenyCode::NotAllowed)));
        }
        let target = plain_target(request.target.clone()).map_err(|why| {
            end(CallRefusal::BadArgs {
                param: target_name(),
                why,
            })
        })?;
        let args = label_args(record, &who.voice, request.args.clone())
            .and_then(|a| check_call(&decl, &request.action.app, &target, a))
            .map_err(|(param, why)| end(CallRefusal::BadArgs { param, why }))?;
        let request = CallRequest {
            args,
            target,
            ..request
        };
        let targets = entities(&request.target);
        let count = Count(u32::try_from(targets.len()).unwrap_or(u32::MAX));
        let taint = taint_fact(record.saw.untrusted, decl.effect);
        let consent = consent_for(
            grants,
            &who.grant_caller(),
            &decl,
            &request.action.app,
            &space,
            Usage::Interactive,
        );
        // The conversation's mode, read afresh for every call, so a switch applies from the next
        // step; the administrator's floor holds it, and locks rows to "asks".
        let (mode, rows) = self.mode_in_force(st, who.session.as_ref());
        // Everything stateful is gathered here and ruled on by Cedar: the kill switch, the
        // breaker, the limits (the person's and the floor's) and the taint.
        let caller = who.grant_caller();
        let limited = self.limits_on(&LimitCall {
            caller: &caller,
            app: &request.action.app,
            action: Some(&decl.name),
            space: &space,
            effect: decl.effect,
        });
        let goal = GoalKey {
            app: request.action.app.clone(),
            action: decl.name.clone(),
            kind: targets.first().map(|e| e.kind.clone()),
        };
        let digest = digest(&request.target, &request.args);
        let run = run_facts(&st.kill, &space, &limited);
        let repeat = repeated(&record.breaker, &goal, digest);
        let presets = self.presets();
        let ruled = presets.pdp().decide_checked(&self.policy_request(&Facts {
            who,
            decl: &decl,
            request: &request,
            record,
            consent: &consent,
            count,
            relation: relation_of(st, &space, &decl.on, &targets),
            run: &run,
            repeat,
            taint,
            mode,
            rows,
        }));
        action_gate::policylog::log_faults(&ruled);
        let ruling = ruled.ruling;
        let gated = gate(&GateInputs {
            ruling: &ruling,
            facts: &run,
        });
        // A standing grant replaces only the ask: the refusals above have already run.
        let breaker_tripped = admit(record).is_err();
        let ctx = StandingCtx::new(caller, &decl, &request, breaker_tripped);
        // A limit outranks every allowance: under one, no standing grant or approval stands in
        // for the question (the policy has already asked or refused for it).
        let limited = match limited {
            Limited::Free => action_gate::limits::rule_limit(&ruling),
            held => held,
        };
        let (pending, standing) = match limited {
            Limited::Free => ctx.lifted(
                &self.seams.grants().standing(),
                &record.approvals,
                &decl,
                gated,
            ),
            limit => (gated, ctx.limited(limit)),
        };
        Ok(Prepared {
            id,
            who: who.clone(),
            space,
            decl,
            request,
            ruling,
            pending,
            goal,
            digest,
            window,
            targets,
            activation: None,
            classified,
            standing: Some(standing),
        })
    }

    /// A call the person made through their own surface: the arguments are checked, and
    /// nothing else stands between it and the app (the app's own alerts apply).
    fn prepare_person(
        id: CallId,
        who: &Who,
        request: CallRequest,
        decl: ActionDecl,
        window: Option<WindowKey>,
    ) -> Prepared {
        let targets = entities(&request.target);
        let (pending, request) = match check_call(
            &decl,
            &request.action.app,
            &request.target,
            request.args.clone(),
        ) {
            Ok(args) => (Pending::Run, CallRequest { args, ..request }),
            Err((param, why)) => (
                Pending::Refuse(CallRefusal::BadArgs { param, why }),
                request,
            ),
        };
        Prepared {
            id,
            who: who.clone(),
            space: SpaceId::desktop(),
            goal: GoalKey {
                app: request.action.app.clone(),
                action: decl.name.clone(),
                kind: targets.first().map(|e| e.kind.clone()),
            },
            digest: digest(&request.target, &request.args),
            decl,
            request,
            ruling: Ruling::Allow(vec![]),
            pending,
            window,
            targets,
            activation: None,
            // The person's own calls are not gated, so they are not classified.
            classified: None,
            standing: None,
        }
    }
}
