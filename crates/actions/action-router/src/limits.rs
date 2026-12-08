//! "Always ask" and "never" in the router. A limit only tightens: the strongest covering limit
//! reaches the policy as a fact (`limit`), which asks or refuses, and no grant, standing grant or
//! approval lifts it back. The administrator's floor is consulted with
//! the person's own entries; the strongest wins. Only agents meet limits: the person's own
//! launcher acts never reach this file.

use crate::router::Router;
use crate::seams::{GrantStore, Seams};
use action_gate::prepared::Prepared;
use base_time::Clock as _;
use permission_core::{
    Limit, LimitCall, LimitCaller, LimitKey, LimitLevel, LimitMaker, LimitScope, Limited, limited,
};
use provenance::SpaceScope;

impl<S: Seams> Router<S> {
    /// What the limits (the person's and the floor's) say about `call`.
    pub(crate) fn limits_on(&self, call: &LimitCall<'_>) -> Limited {
        limited(&self.seams.grants().limits(), self.floor.locked(), call)
    }

    /// Writes `limit` as a rule in its file and puts the rebuilt policy in force, so the next call
    /// meets it.
    fn write_rule(&self, limit: &Limit) {
        self.seams.grants().add_rule(limit);
        self.reload_rules();
    }

    /// Puts in force the policy sets the rules files make now, after a rule was added or removed.
    pub(crate) fn reload_rules(&self) {
        if let Some(presets) = self.seams.grants().rebuilt() {
            self.set_presets(presets);
        }
    }

    /// The person said "never" on the sheet of `p`: the call is refused (the caller ends it)
    /// and the action is never asked about again in this Space, until the person removes it. It
    /// is a rule in the person's `never.cedar`.
    pub(crate) fn record_never(&self, p: &Prepared) {
        let key = LimitKey {
            caller: LimitCaller::Only(p.who.grant_caller()),
            scope: LimitScope::Action(p.request.action.clone()),
            space: SpaceScope::Only(p.space.clone()),
            from: p.decl.effect,
            level: LimitLevel::Never,
        };
        let limit = Limit::new(key, LimitMaker::Person, self.seams.clock().now());
        self.write_rule(&limit);
    }
}
