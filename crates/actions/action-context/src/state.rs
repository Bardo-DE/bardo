//! What the router keeps: one record per open session, the journal, the halts and the shadow
//! index, behind the one lock `Router` holds.

use crate::asks::Asks;
use crate::index::IndexEvent;
use crate::journal::UndoJournal;
use crate::registry::Registry;
use crate::session::{SessionEffect, SessionEvent, SessionState, session_step};
use account_core::AppName;
use action_core::{
    ArgDigest, Breaker, BreakerLimits, ConfirmId, DecisionMark, GoalKey, Halt, IndexEntry,
    IndexState, KillSwitch, note, repeated,
};
use action_vocab::CallerRole;
use base_ids::Count;
use permission_core::{BreakerTrip, CallFacts, Mode, SessionSaw};
use provenance::{Actor, EntityKey, EntityKind, SessionId, SpaceId};
use std::collections::BTreeMap;

/// One session as the router keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionRecord {
    /// Where it stands.
    pub state: SessionState,
    /// How its changes are handled: Auto or Manual. The person (the shell) switches it.
    pub mode: Mode,
    /// Who acts in it, as calls and the undo journal name them.
    pub actor: Actor,
    /// The app that opened it.
    pub opener: AppName,
    /// Its Space.
    pub space: SpaceId,
    /// How its calls have been decided.
    pub breaker: Breaker,
    /// What it has seen, computed here and never reported by the agent.
    pub saw: SessionSaw,
    /// The directory the session was opened in; a relative path the person wrote means a path
    /// under it.
    pub cwd: Option<action_vocab::Workspace>,
    /// Permission requests the person said yes to, each good for one matching call; cleared when
    /// the person speaks again.
    pub approvals: Vec<CallFacts>,
}

impl SessionRecord {
    /// A session that has seen nothing and decided nothing.
    #[must_use]
    pub fn new(actor: Actor, opener: AppName, space: SpaceId) -> Self {
        Self {
            state: SessionState::Open(false),
            mode: Mode::Auto,
            actor,
            opener,
            space,
            breaker: Breaker::new(),
            saw: SessionSaw {
                private: false,
                untrusted: false,
            },
            cwd: None,
            approvals: Vec::new(),
        }
    }

    /// The session starting in `mode`: a program that opened no session acts in one that starts
    /// in the start mode.
    #[must_use]
    pub fn starting_in(self, mode: Mode) -> Self {
        Self { mode, ..self }
    }

    /// Takes in what a value it was served carried: what it has seen can only grow, and an
    /// untrusted one taints the session for good.
    pub fn saw_more(&mut self, untrusted: bool, private: bool) {
        if untrusted {
            self.saw.untrusted = true;
            self.apply(SessionEvent::UntrustedReveal);
        }
        if private {
            self.saw.private = true;
        }
    }

    /// Whether the session already holds a denial of this goal with these arguments.
    #[must_use]
    pub fn repeats(&self, goal: &GoalKey, args: ArgDigest) -> bool {
        repeated(&self.breaker, goal, args)
    }

    /// Notes a decision on the breaker. When it trips, the session pauses and the trip is
    /// returned, to be told to the person.
    pub fn note_decision(
        &mut self,
        mark: DecisionMark,
        limits: &BreakerLimits,
    ) -> Option<BreakerTrip> {
        let (next, trip) = note(std::mem::take(&mut self.breaker), mark, limits);
        self.breaker = next;
        let effects = self.apply(SessionEvent::BreakerTrip(trip?));
        effects.into_iter().find_map(|effect| match effect {
            SessionEffect::EmitBreakerTripped(trip) => Some(trip),
            _ => None,
        })
    }

    /// The person spoke in the session again: a paused one opens and the breaker starts afresh.
    pub fn person_spoke(&mut self) {
        let (state, _) = session_step(self.state, SessionEvent::UserTurn);
        self.state = state;
        self.breaker = Breaker::new();
    }

    /// The first permission request the person said yes to that `covers` accepts; each yes is
    /// good for one matching call.
    #[must_use]
    pub fn approval_covering(&self, covers: impl Fn(&CallFacts) -> bool) -> Option<&CallFacts> {
        self.approvals.iter().find(|held| covers(held))
    }

    /// Holds the person's yes to the call `facts` describe, good once.
    pub fn approve(&mut self, facts: CallFacts) {
        self.approvals.push(facts);
    }

    /// Spends the approval for `facts`: false when none is held.
    pub fn spend_approval(&mut self, facts: &CallFacts) -> bool {
        match self.approvals.iter().position(|held| held == facts) {
            Some(at) => {
                self.approvals.remove(at);
                true
            }
            None => false,
        }
    }

    /// Applies a session event and returns what the router must do about it.
    pub fn apply(&mut self, event: SessionEvent) -> Vec<SessionEffect> {
        let (next, effects) = session_step(self.state, event);
        self.state = next;
        effects
    }
}

/// Everything the router mutates, behind one lock.
#[derive(Debug)]
pub struct RouterState {
    /// The installed manifests.
    pub registry: Registry,
    /// Open sessions.
    pub sessions: BTreeMap<SessionId, SessionRecord>,
    /// The undo journal.
    pub journal: UndoJournal,
    /// The halts.
    pub kill: KillSwitch,
    /// Each app's shadow index.
    pub index: BTreeMap<AppName, IndexState>,
    /// The entries each app pushed.
    pub shadow: BTreeMap<AppName, BTreeMap<(EntityKind, EntityKey), IndexEntry>>,
    /// The entries each app ships in its search file: a `Reset` never touches them.
    pub shipped: BTreeMap<AppName, BTreeMap<(EntityKind, EntityKey), IndexEntry>>,
    /// The session an app or MCP client that opened none acts in.
    pub implicit: BTreeMap<(CallerRole, AppName), SessionId>,
    /// Confirmations on a sheet right now, by Space, so a halt can withdraw them.
    pub pending: BTreeMap<ConfirmId, SpaceId>,
    /// The sheets open now, with the calls waiting on each.
    pub(crate) asks: Asks,
    /// The counter every minted id draws from.
    pub minted: Count,
}

impl RouterState {
    /// A router that has seen nothing: nothing installed, nothing halted.
    #[must_use]
    pub fn new() -> Self {
        Self {
            registry: Registry::new(),
            sessions: BTreeMap::new(),
            journal: UndoJournal::new(),
            kill: KillSwitch {
                all: Halt::Running,
                spaces: BTreeMap::new(),
            },
            index: BTreeMap::new(),
            shadow: BTreeMap::new(),
            shipped: BTreeMap::new(),
            implicit: BTreeMap::new(),
            pending: BTreeMap::new(),
            asks: Asks::default(),
            minted: Count(0),
        }
    }

    /// Makes sure no id minted from now on is `number` or below: a restored session brings its
    /// own numbers (ids, calls) back, and a new one must not take them again.
    pub fn reserve(&mut self, number: u64) {
        let number = u32::try_from(number).unwrap_or(u32::MAX);
        self.minted = Count(self.minted.0.max(number));
    }

    /// Applies an index event for an app and returns the action to take.
    pub fn index_event(&mut self, app: &AppName, event: IndexEvent) -> crate::index::IndexAction {
        let state = self.index.get(app).copied().unwrap_or(IndexState::Unknown);
        let (next, action) = crate::index::index_step(state, event);
        self.index.insert(app.clone(), next);
        action
    }

    /// The next number for an id (a call, a session, a confirmation).
    pub fn mint(&mut self) -> u32 {
        self.minted = Count(self.minted.0.saturating_add(1));
        self.minted.0
    }

    /// The mode `session` is in. None when the session is not held.
    #[must_use]
    pub fn mode_of(&self, session: &SessionId) -> Option<Mode> {
        self.sessions.get(session).map(|record| record.mode)
    }

    /// The terminal sessions: every implicit session of the `Cli` role.
    #[must_use]
    pub fn terminal_sessions(&self) -> Vec<SessionId> {
        self.implicit
            .iter()
            .filter(|((role, _), _)| *role == CallerRole::Cli)
            .map(|(_, session)| session.clone())
            .collect()
    }
}

impl Default for RouterState {
    fn default() -> Self {
        Self::new()
    }
}
