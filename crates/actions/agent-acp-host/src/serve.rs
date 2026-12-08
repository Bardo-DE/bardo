//! The loop: what `next_event` does with each message the agent sends, and how a staged request
//! runs. See `session` for the rules this keeps.

use super::event::{Event, TurnEnd};
use super::handlers::{Screened, ok};
use super::link::{FromAgent, Plain, Reply, Work};
use super::state::{AcpSession, Asking, Phase, Seams, Staged};
use agent_acp_core::call::AgentCall;
use agent_acp_core::fault;
use agent_acp_core::taint::{TaintSource, brought_in};
use agent_client_protocol::schema::v1::{
    CreateElicitationResponse, ElicitationAction, Error, PromptResponse, RequestPermissionOutcome,
    RequestPermissionResponse, SessionNotification, StopReason,
};
use serde_json::Value;
use std::time::Duration;

/// How often a pending `terminal/wait_for_exit` looks at its command when the agent is silent.
const WAIT_POLL: Duration = Duration::from_millis(50);

/// What woke the loop.
enum Next {
    /// The agent sent something (boxed: a request is hundreds of bytes, a tick none).
    Said(Box<FromAgent>),
    /// A pending wait should look again.
    Tick,
    /// The agent closed the connection, and everything it sent has been taken.
    Gone,
}

fn stop(reason: StopReason) -> TurnEnd {
    match reason {
        StopReason::EndTurn => TurnEnd::Done,
        StopReason::Refusal => TurnEnd::Refused,
        StopReason::Cancelled => TurnEnd::Cancelled,
        _ => TurnEnd::Failed,
    }
}

impl<X: Seams> AcpSession<X> {
    /// A turn is over: the end event, after whatever the agent left open.
    pub(super) fn turn_over(&mut self, outcome: Result<PromptResponse, Error>) {
        let end = match (&self.pausing, outcome) {
            (Some(trip), _) => TurnEnd::Paused(*trip),
            (None, Ok(_)) if self.cancelling => TurnEnd::Cancelled,
            (None, Ok(done)) => stop(done.stop_reason),
            (None, Err(_)) => TurnEnd::Failed,
        };
        self.finish_turn(end);
    }

    pub(super) fn finish_turn(&mut self, end: TurnEnd) {
        self.ready.push_back(Event::TurnEnded(end));
        self.cancelling = false;
        self.pausing = None;
        self.drop_staged();
        self.call_off_asks();
        self.phase = Phase::Idle;
    }

    /// Answers every permission request still waiting "cancelled": the turn it was asked in is
    /// over, and the agent must not be left waiting.
    pub(super) fn call_off_asks(&mut self) {
        for (_, asking) in std::mem::take(&mut self.asking) {
            let cancelled = RequestPermissionResponse::new(RequestPermissionOutcome::Cancelled);
            self.reply(asking.reply, ok(&cancelled));
        }
    }

    /// Answers `to`. An agent that can no longer be answered is dead.
    pub(super) fn reply(&mut self, to: Reply, answer: Result<Value, Error>) {
        if to.respond_with_result(answer).is_err() {
            self.dead = true;
        }
    }

    /// The next message, or a tick when a pending wait should look again.
    async fn hear_next(&mut self) -> Next {
        let Some(live) = self.live.as_mut() else {
            return Next::Gone;
        };
        if self.waiters.is_empty() {
            return live
                .link
                .next()
                .await
                .map_or(Next::Gone, |said| Next::Said(Box::new(said)));
        }
        tokio::select! {
            said = live.link.next() => said.map_or(Next::Gone, |said| Next::Said(Box::new(said))),
            () = tokio::time::sleep(WAIT_POLL) => Next::Tick,
        }
    }

    fn poll_waiters(&mut self) {
        let waiting = std::mem::take(&mut self.waiters);
        for (reply, asked) in waiting {
            match self.performer.poll_wait(&asked) {
                Ok(None) => self.waiters.push((reply, asked)),
                Ok(Some(done)) => self.reply(reply, ok(&done)),
                Err(error) => self.reply(reply, Err(error)),
            }
        }
    }

    pub(super) async fn pull(&mut self) -> Option<Event> {
        loop {
            if let Some(event) = self.ready.pop_front() {
                return Some(event);
            }
            self.tell_owed().await;
            if self.staged.is_some() {
                self.run_staged().await;
                continue;
            }
            if self.dead && self.phase == Phase::Answering {
                self.finish_turn(TurnEnd::Failed);
                continue;
            }
            if self.phase != Phase::Answering {
                return None;
            }
            let heard = self.hear_within().await;
            self.adopt_trip();
            match heard {
                Next::Gone => self.dead = true,
                Next::Tick => self.poll_waiters(),
                Next::Said(said) => {
                    self.take(*said);
                    self.poll_waiters();
                }
            }
        }
    }

    /// The next message, but an agent silent for the whole span is gone, as if it had closed its
    /// output. Not while the person is being asked: they may take as long as they take.
    async fn hear_within(&mut self) -> Next {
        if !self.asking.is_empty() {
            return self.hear_next().await;
        }
        tokio::time::timeout(self.waits.person, self.hear_next())
            .await
            .unwrap_or(Next::Gone)
    }

    /// The router paused the session on a call over the tool edge: the agent is told to stop,
    /// and the turn ends `Paused` when it does, as for a file call.
    fn adopt_trip(&mut self) {
        if self.pausing.is_some() {
            return;
        }
        let Some(live) = self.live.as_ref() else {
            return;
        };
        if let Some(trip) = live
            .edge
            .as_ref()
            .and_then(super::edge::ToolsEdge::take_trip)
        {
            self.pausing = Some(trip);
            self.tell_cancel();
        }
    }

    /// Tells the agent to cancel its session; nothing when it has none.
    fn tell_cancel(&mut self) {
        let Some(live) = self.live.as_ref() else {
            return;
        };
        let Some(agent) = live.agent.as_ref() else {
            return;
        };
        if live.link.cancel(agent).is_err() {
            self.dead = true;
        }
    }

    fn take(&mut self, said: FromAgent) {
        match said {
            FromAgent::Prompt(outcome) => self.turn_over(outcome),
            FromAgent::Update(note) => self.hear(*note),
            FromAgent::Ruled(work, reply) => self.stage(work, reply),
            FromAgent::Plain(plain, reply) => self.answer_plain(plain, reply),
        }
    }

    fn hear(&mut self, note: SessionNotification) {
        let Some(live) = self.live.as_mut() else {
            return;
        };
        if live.agent.as_ref() != Some(&note.session_id) {
            return;
        }
        if let Some(kind) = brought_in(&note.update) {
            live.tainted_by.get_or_insert(TaintSource::Reported(kind));
            // What a tool the agent ran itself brought in is never seen here.
            self.performer.note_unseen(&live.session);
            self.next_ask += 1;
            self.owed.push_back((self.next_ask, kind));
        }
        self.ready.push_back(Event::Update(Box::new(note.update)));
    }

    /// Tells the router what the agent's own tools brought in, so the session is tainted by it.
    /// What the router says changes nothing: it already happened.
    async fn tell_owed(&mut self) {
        while let Some(&(n, kind)) = self.owed.front() {
            let _ = self.ask(n, &AgentCall::Reported(kind)).await;
            self.owed.pop_front();
        }
    }

    /// A request the router rules on: held for its turn, or turned away while the turn ends.
    fn stage(&mut self, work: Work, reply: Reply) {
        let refusing = self.cancelling || self.pausing.is_some();
        match work {
            Work::Permission(_) if refusing => {
                let cancelled = RequestPermissionResponse::new(RequestPermissionOutcome::Cancelled);
                self.reply(reply, ok(&cancelled));
            }
            _ if refusing => self.reply(reply, Err(fault::not_now("the turn is ending"))),
            work => self.hold(work, reply),
        }
    }

    fn hold(&mut self, work: Work, reply: Reply) {
        self.next_ask += 1;
        self.staged = Some(Staged {
            work,
            reply,
            stage: None,
            n: self.next_ask,
        });
    }

    /// A request answered at once: a terminal's output, kill and release never ask and never
    /// block; its wait is answered when the command has ended.
    fn answer_plain(&mut self, plain: Plain, reply: Reply) {
        let answer = match plain {
            Plain::Wait(asked) => {
                self.waiters.push((reply, asked));
                return;
            }
            Plain::Output(asked) => self.performer.terminal_output(&asked).and_then(|a| ok(&a)),
            Plain::Kill(asked) => self.performer.terminal_kill(&asked).and_then(|a| ok(&a)),
            Plain::Release(asked) => self.performer.terminal_release(&asked).and_then(|a| ok(&a)),
            Plain::Elicitation => ok(&CreateElicitationResponse::new(ElicitationAction::Decline)),
        };
        self.reply(reply, answer);
    }

    /// Runs the staged request: the router rules on it, and the agent is answered as the router
    /// ruled. A permission request is the person's to answer, so it goes out as an event and
    /// waits for `answer_permission`.
    async fn run_staged(&mut self) {
        let Some(staged) = self.staged.as_ref() else {
            return;
        };
        let (work, n) = (staged.work.clone(), staged.n);
        let ran = match self.run(&work, n).await {
            Screened::Ran(ran) => ran,
            Screened::Person(ask) => {
                // Nothing is awaited from here: the request leaves `staged` and goes to the
                // person in one step.
                if let Some(staged) = self.staged.take() {
                    self.ready.push_back(Event::Permission {
                        request: n,
                        ask: ask.clone(),
                    });
                    self.asking.insert(
                        n,
                        Asking {
                            reply: staged.reply,
                            ask: *ask,
                        },
                    );
                }
                return;
            }
        };
        // From here to the end of the function nothing is awaited: the call has run, and its
        // reply and the clearing of `staged` happen together.
        let Some(staged) = self.staged.take() else {
            return;
        };
        self.reply(staged.reply, ran.reply);
        if let (Some(trip), None) = (ran.paused, self.pausing)
            && self.live.is_some()
        {
            // The router paused the session: the agent is told to stop, and the turn ends
            // `Paused` when it does.
            self.pausing = Some(trip);
            self.tell_cancel();
        }
    }

    /// Forgets the staged request, and the host's hold on it.
    pub(super) fn drop_staged(&mut self) {
        if let Some(stage) = self.staged.take().and_then(|s| s.stage) {
            self.performer.drop_stage(&stage);
        }
    }

    /// Stops the turn in progress: a call that is staged and has not run never will, the agent
    /// is told "cancelled", and the turn ends when the agent answers its prompt.
    pub(super) fn stop_turn(&mut self) {
        if self.phase != Phase::Answering || self.cancelling {
            return;
        }
        self.cancelling = true;
        if let Some(staged) = self.staged.take() {
            // The router may still rule "yes" on the flight that outlives this: with the hold
            // gone it finds no request, and nothing runs after the agent heard "cancelled".
            if let Some(stage) = &staged.stage {
                self.performer.drop_stage(stage);
            }
            match staged.work {
                Work::Permission(_) => {
                    let cancelled =
                        RequestPermissionResponse::new(RequestPermissionOutcome::Cancelled);
                    self.reply(staged.reply, ok(&cancelled));
                }
                _ => self.reply(staged.reply, Err(fault::not_now("cancelled"))),
            }
        }
        self.call_off_asks();
        self.tell_cancel();
    }
}
