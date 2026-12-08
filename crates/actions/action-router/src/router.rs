//! The router: the seams, the configuration and the state, with one entry point.

use crate::auth::acting_role;
use crate::seams::Seams;
use crate::taint::Taint;
use crate::terminal::TerminalGrants;
use crate::watch::Watch;
use action_context::state::RouterState;
use action_core::AgentConfig;
use action_vocab::CallerRole;
use action_wire::{CallerId, IntentsReply, IntentsRequest, WireRefusal};
use permission_core::Floor;
use permission_policy::Presets;
use std::sync::{Arc, Mutex, MutexGuard, RwLock};

/// The router over one set of seams.
#[derive(Debug)]
pub struct Router<S: Seams> {
    /// The seams.
    pub seams: S,
    /// The proposed values the router starts with.
    pub config: AgentConfig,
    /// The values the person's settings give while the daemon runs (`apply_settings`); they win
    /// over `config` once set.
    live: RwLock<Option<AgentConfig>>,
    /// The administrator's floor, read once at start by the daemon: `Floor::none()` unless it
    /// sets one. Agents only; the person's own launcher acts never meet it.
    pub floor: Floor,
    /// The policy point, swapped whole when the policy files change (`set_presets`): a call in
    /// flight keeps the set it started with.
    presets: RwLock<Arc<Presets>>,
    /// What it mutates.
    pub state: Mutex<RouterState>,
    /// What the person let the terminal do without asking, until logout.
    pub(crate) terminal: TerminalGrants,
    /// What each session has read that was not the person's own.
    pub(crate) taint: Taint,
}

impl<S: Seams> Router<S> {
    /// A router with nothing installed.
    pub fn new(seams: S, config: AgentConfig, presets: Presets) -> Self {
        Self {
            seams,
            config,
            live: RwLock::new(None),
            floor: Floor::none(),
            presets: RwLock::new(Arc::new(presets)),
            state: Mutex::new(RouterState::new()),
            terminal: TerminalGrants::default(),
            taint: Taint::default(),
        }
    }

    /// The values in force now: the person's latest settings, else the ones the router started
    /// with. Every decision reads them afresh, so a settings change applies to the next call.
    pub fn agent_config(&self) -> AgentConfig {
        match self.live.read() {
            Ok(live) => live.unwrap_or(self.config),
            Err(poisoned) => poisoned.into_inner().unwrap_or(self.config),
        }
    }

    /// Puts the person's settings in force for every call after this one.
    pub fn apply_settings(&self, config: AgentConfig) {
        match self.live.write() {
            Ok(mut live) => *live = Some(config),
            Err(poisoned) => *poisoned.into_inner() = Some(config),
        }
    }

    /// The policy sets in force now. Every decision reads them afresh.
    pub fn presets(&self) -> Arc<Presets> {
        match self.presets.read() {
            Ok(presets) => presets.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }

    /// Puts rebuilt policy sets in force for every call after this one.
    pub fn set_presets(&self, presets: Presets) {
        let presets = Arc::new(presets);
        match self.presets.write() {
            Ok(mut held) => *held = presets,
            Err(poisoned) => *poisoned.into_inner() = presets,
        }
    }

    /// The state, even if a thread that held it panicked: the data is still what a test or a
    /// halt needs to read.
    pub(crate) fn locked(&self) -> MutexGuard<'_, RouterState> {
        match self.state.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    /// Answers one request from one caller. The caller's identity is what the transport
    /// derived; the router checks that its role may make the request (`permits`) before
    /// anything else. The signature is the seam's: a future that can cross a multi-threaded
    /// runtime, written out so every implementation of the seam reads the same.
    pub fn handle(
        &self,
        caller: &CallerId,
        request: IntentsRequest,
    ) -> impl Future<Output = IntentsReply> + Send {
        self.handle_watched(caller, request, Watch::none())
    }

    /// `handle` for a request whose requester watches it: a `Run.Perform` tells `watch` how far
    /// the call is (`Previewing`, `Confirming(id)`, `Dispatched`) and waits for nothing.
    #[expect(
        clippy::manual_async_fn,
        reason = "the signature promises a `Send` future, which an `async fn` cannot say"
    )]
    pub fn handle_watched(
        &self,
        caller: &CallerId,
        request: IntentsRequest,
        watch: Watch,
    ) -> impl Future<Output = IntentsReply> + Send {
        async move {
            let Some(role) = acting_role(&caller.roles, request.member()) else {
                return IntentsReply::Refused(WireRefusal::NotAllowed);
            };
            self.answer(caller, role, request, &watch).await
        }
    }

    async fn answer(
        &self,
        caller: &CallerId,
        role: CallerRole,
        request: IntentsRequest,
        watch: &Watch,
    ) -> IntentsReply {
        use IntentsRequest as R;
        match request {
            R::Manifests => self.manifests(),
            R::IndexPush(batch) => self.index_push(caller, batch),
            R::IndexReset { epoch } => self.index_reset(caller, epoch),
            R::Search(ask) => self.search_query(&ask),
            R::SearchCancel(_) => IntentsReply::Done,
            R::Perform {
                call,
                parent_window,
                activation,
            } => {
                let who = self.locked().who_for(caller, role, self.start_mode());
                // Only the launcher's token means anything: it is the person's own click.
                let activation = activation.filter(|_| role == CallerRole::Launcher);
                match who {
                    // Boxed: the call's whole lifecycle is the largest future the router has, and
                    // it would otherwise sit inline in every caller's.
                    Ok(who) => IntentsReply::Performed(Box::new(
                        Box::pin(self.perform_chain(who, call, parent_window, activation, watch))
                            .await,
                    )),
                    Err(why) => IntentsReply::Refused(why),
                }
            }
            R::DryRun { call } => {
                let who = self.locked().who_for(caller, role, self.start_mode());
                match who {
                    Ok(who) => self.run_dry(who, call).await,
                    Err(why) => IntentsReply::Refused(why),
                }
            }
            R::Preview(id) => self.run_preview(&id).await,
            R::Suggest(ask) => self.run_suggest(ask).await,
            R::Undo(id) => self.run_undo(caller, role, id).await,
            R::UndoAll(scope) => self.run_undo_all(caller, role, scope).await,
            R::Context { app } => self.run_context(app).await,
            R::ControlHalt { scope, cause } => self.control_halt(scope, cause).await,
            R::ControlResume { scope } => self.control_resume(scope),
            R::ControlState => IntentsReply::State(self.locked().kill.clone()),
            R::ControlJournal(filter) => self.control_journal(role, &filter),
            R::ControlTerminalGrants => IntentsReply::TerminalGrants(self.terminal_grants()),
            R::ControlTerminalRevoke(action) => {
                self.revoke_terminal_grant(&action);
                IntentsReply::Done
            }
            R::ControlStandingGrants => IntentsReply::StandingGrants(self.standing_grants()),
            R::ControlStandingRevoke(id) => {
                self.revoke_standing(&id);
                IntentsReply::Done
            }
        }
    }
}
