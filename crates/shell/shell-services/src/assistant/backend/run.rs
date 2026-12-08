//! The service's loop. Commands become bus calls (each on its own task, answering through the
//! message channel); events and the tap machine's wake go through the pure `step`, whose state
//! is published and whose summon effects go to the daemon.
//!
//! The conversation is a session on the agent host (`org.bardo.Agent1`, on the session bus): one
//! task opens it and forwards what the agent says; the loop keeps the session's proxy to send
//! prompts, stops and answers on. The seat arrives and leaves with the intents service; while it
//! is held the loop follows actiond's late hits and manifests, and while it is not, the
//! machines and the conversation still run and every lookup answers `Failed`.

use std::path::PathBuf;
use std::time::Duration;

use action_dbus::INTENTS_BUS;
use agent_acp_dbus::{AgentProxy, AgentSessionProxy};
use base_machine::time::stamp::Stamp;
use shell_launcher::Generation;
use shell_model::assistant::{
    Agent, Assistant, AssistantCommand, AssistantEvent, AssistantParams, AssistantService,
    ConversationEvent, SummonOut, step, wake,
};
use shell_model::service::ServiceIo;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;
use tokio::time::Instant;
use zbus::Connection;

use super::{acp, intents};
use crate::assistant::AssistantLinks;
use crate::deadline::{BUS_CALL, within};
use crate::env::{Bus, Env};
use crate::owner;
use crate::seat::SeatView;
use crate::stream::next;

/// The plain sentences the conversation shows when the agent cannot be used.
const NO_ASSISTANT: &str = "No assistant is installed.";
const UNREACHED: &str = "The assistant could not be reached.";
const ENDED: &str = "The assistant stopped.";
const TURN_FAILED: &str = "The assistant could not finish that.";

/// What the loop reaches outside the process: the session bus and where a session starts.
pub(crate) struct Reach {
    bus: Bus,
    home: PathBuf,
}

impl Reach {
    pub(crate) fn of(env: &Env) -> Reach {
        Reach {
            bus: env.buses.session.clone(),
            home: env.dirs.home.clone(),
        }
    }
}

/// What the loop's tasks tell it.
pub(super) enum Msg {
    /// Something happened: step it.
    Event(AssistantEvent),
    /// The conversation's session is open: this is where prompts go.
    Session(AgentSessionProxy<'static>),
}

/// The conversation's task and, once it is open, its session.
struct Talk {
    task: JoinHandle<()>,
    session: Option<AgentSessionProxy<'static>>,
}

pub(crate) async fn run(reach: Reach, links: AssistantLinks, io: ServiceIo<AssistantService>) {
    let ServiceIo {
        state: tx,
        mut commands,
    } = io;
    let (msgs_tx, mut msgs) = mpsc::unbounded_channel();
    let AssistantLinks { seat, summons } = links;
    let mut seat = Some(seat);
    let mut live = Live {
        state: Assistant::default(),
        tx,
        params: AssistantParams::default(),
        origin: Instant::now(),
        reach,
        connection: None,
        summons,
        msgs: msgs_tx,
        watcher: None,
        talk: None,
        queued: None,
    };
    live.seated(seat.as_ref().and_then(SeatView::current));
    loop {
        let sleeper = wake(&live.state).map(|at| live.origin + Duration::from_millis(at.0));
        tokio::select! {
            command = commands.recv() => match command {
                Some(command) => live.command(command),
                None => break,
            },
            Some(msg) = msgs.recv() => live.message(msg),
            changed = async {
                match seat.as_mut() {
                    Some(seat) => seat.changed().await,
                    None => std::future::pending().await,
                }
            } => {
                if changed.is_err() {
                    seat = None;
                    live.seated(None);
                } else {
                    live.seated(seat.as_ref().and_then(SeatView::current));
                }
            }
            () = async {
                match sleeper {
                    Some(at) => tokio::time::sleep_until(at).await,
                    None => std::future::pending().await,
                }
            } => live.feed(AssistantEvent::Elapsed),
        }
    }
    live.seated(None);
    live.forget();
}

struct Live {
    state: Assistant,
    tx: watch::Sender<Assistant>,
    params: AssistantParams,
    /// Where the machines' stamps count from.
    origin: Instant,
    reach: Reach,
    connection: Option<Connection>,
    summons: mpsc::UnboundedSender<SummonOut>,
    msgs: mpsc::UnboundedSender<Msg>,
    /// Follows actiond while the seat is held.
    watcher: Option<JoinHandle<()>>,
    talk: Option<Talk>,
    /// A prompt typed while no session was open: sent as soon as one is.
    queued: Option<String>,
}

impl Live {
    fn now(&self) -> Stamp {
        Stamp(u64::try_from(self.origin.elapsed().as_millis()).unwrap_or(u64::MAX))
    }

    /// Step the state by `event` now, publish it when it changed, and carry out the summon.
    fn feed(&mut self, event: AssistantEvent) {
        let (next, outs) = step(self.state.clone(), event, self.now(), &self.params.tap);
        if next != self.state {
            self.tx.send_replace(next.clone());
        }
        self.state = next;
        for out in outs {
            let _ = self.summons.send(out);
        }
    }

    fn say(&mut self, event: ConversationEvent) {
        self.feed(AssistantEvent::Conversation(event));
    }

    fn message(&mut self, msg: Msg) {
        match msg {
            Msg::Event(event) => {
                if matches!(
                    event,
                    AssistantEvent::Conversation(ConversationEvent::Closed(_))
                ) {
                    // The session is gone: the next prompt opens a new one.
                    self.talk = None;
                    self.queued = None;
                }
                self.feed(event);
            }
            Msg::Session(session) => {
                if let Some(talk) = self.talk.as_mut() {
                    talk.session = Some(session);
                }
                self.say(ConversationEvent::Opened);
                if let Some(text) = self.queued.take() {
                    self.prompt(text);
                }
            }
        }
    }

    /// The seat was taken (`Some`) or given up (`None`).
    fn seated(&mut self, connection: Option<Connection>) {
        if let Some(watcher) = self.watcher.take() {
            watcher.abort();
        }
        self.connection.clone_from(&connection);
        match connection {
            None => self.feed(AssistantEvent::Reached(false)),
            Some(connection) => {
                self.feed(AssistantEvent::Reached(true));
                let msgs = self.msgs.clone();
                self.watcher = Some(tokio::spawn(async move {
                    Box::pin(owner::while_owned(
                        &connection,
                        INTENTS_BUS,
                        || intents::follow(connection.clone(), msgs.clone()),
                        || {},
                    ))
                    .await;
                }));
            }
        }
    }

    fn command(&mut self, command: AssistantCommand) {
        match command {
            AssistantCommand::Params(params) => {
                let changed = params.agent != self.params.agent;
                self.params = params;
                if changed && self.talk.is_some() {
                    self.forget();
                    self.say(ConversationEvent::Closed(None));
                }
            }
            AssistantCommand::Tap(facts) => self.feed(AssistantEvent::Tapped(facts)),
            AssistantCommand::Summon(facts) => self.feed(AssistantEvent::Summoned(facts)),
            AssistantCommand::Dismiss => self.feed(AssistantEvent::Dismissed),
            AssistantCommand::LauncherClosed => self.feed(AssistantEvent::LauncherClosed),
            AssistantCommand::Open => self.open(),
            AssistantCommand::Prompt(text) => self.prompt(text),
            AssistantCommand::Stop => {
                if let Some(session) = self.session() {
                    tokio::spawn(async move {
                        if let Err(error) = session.cancel().await {
                            eprintln!("bardo-shell: assistant: stopping: {error}");
                        }
                    });
                }
            }
            AssistantCommand::Answer { request, option } => {
                if let Some(session) = self.session() {
                    tokio::spawn(async move {
                        if let Err(error) = session.answer(&request, &option).await {
                            eprintln!("bardo-shell: assistant: answering: {error}");
                        }
                    });
                    self.say(ConversationEvent::Answered);
                }
            }
            AssistantCommand::Forget => {
                self.forget();
                self.say(ConversationEvent::Closed(None));
            }
            AssistantCommand::Things { text, generation } => self.things(text, generation),
            AssistantCommand::Perform(call) => {
                if let Some(connection) = self.connection.clone() {
                    tokio::spawn(async move {
                        match within(
                            BUS_CALL,
                            "performing an action",
                            intents::perform(&connection, *call),
                        )
                        .await
                        {
                            Ok(Ok(())) => {}
                            Ok(Err(why)) => {
                                eprintln!("bardo-shell: assistant: performing an action: {why}");
                            }
                            Err(silent) => eprintln!("bardo-shell: assistant: {silent}"),
                        }
                    });
                }
            }
        }
    }

    fn session(&self) -> Option<AgentSessionProxy<'static>> {
        self.talk.as_ref().and_then(|talk| talk.session.clone())
    }

    fn things(&mut self, text: String, generation: Generation) {
        self.feed(AssistantEvent::ThingsAsked(generation));
        match self.connection.clone() {
            Some(connection) => {
                tokio::spawn(intents::search(
                    connection,
                    text,
                    generation,
                    self.msgs.clone(),
                ));
            }
            None => self.feed(AssistantEvent::ThingsFailed(generation)),
        }
    }

    /// Start the conversation if none is open or opening.
    fn open(&mut self) {
        if self.talk.is_some() {
            return;
        }
        let task = tokio::spawn(converse(
            self.reach.bus.clone(),
            self.reach.home.clone(),
            self.params.agent.clone(),
            self.msgs.clone(),
        ));
        self.talk = Some(Talk {
            task,
            session: None,
        });
    }

    /// Send `text` to the agent; with no session open it waits for one.
    fn prompt(&mut self, text: String) {
        if text.trim().is_empty() {
            return;
        }
        let Some(session) = self.session() else {
            self.queued = Some(text);
            self.open();
            return;
        };
        if !self.state.conversation.can_prompt() {
            return;
        }
        self.say(ConversationEvent::Prompted(text.clone()));
        let msgs = self.msgs.clone();
        tokio::spawn(async move {
            // The call returns when the turn is over.
            let notice = match session.prompt(&text).await {
                Ok(()) => None,
                Err(error) => {
                    eprintln!("bardo-shell: assistant: the turn failed: {error}");
                    Some(TURN_FAILED.to_owned())
                }
            };
            let _ = msgs.send(Msg::Event(AssistantEvent::Conversation(
                ConversationEvent::TurnEnded(notice),
            )));
        });
    }

    /// Drop the conversation's session and task, closing the session on the host.
    fn forget(&mut self) {
        self.queued = None;
        if let Some(talk) = self.talk.take() {
            talk.task.abort();
            if let Some(session) = talk.session {
                tokio::spawn(async move {
                    if let Err(error) = session.close().await {
                        eprintln!("bardo-shell: assistant: closing the session: {error}");
                    }
                });
            }
        }
    }
}

fn send(msgs: &mpsc::UnboundedSender<Msg>, event: AssistantEvent) -> bool {
    msgs.send(Msg::Event(event)).is_ok()
}

fn closed(msgs: &mpsc::UnboundedSender<Msg>, notice: &str) {
    send(
        msgs,
        AssistantEvent::Conversation(ConversationEvent::Closed(Some(notice.to_owned()))),
    );
}

/// The conversation's task: list the agents, open a session with the one the person chose, then
/// forward what the agent says until the session ends.
async fn converse(bus: Bus, home: PathBuf, preferred: String, msgs: mpsc::UnboundedSender<Msg>) {
    let connection = match bus.try_connect().await {
        Ok(connection) => connection,
        Err(error) => {
            eprintln!("bardo-shell: assistant: the session bus: {error}");
            return closed(&msgs, UNREACHED);
        }
    };
    let listed = async {
        let host = AgentProxy::new(&connection).await?;
        host.agents().await
    };
    let agents = match within(BUS_CALL, "the agent list", listed).await {
        Ok(Ok(agents)) => agents,
        Ok(Err(error)) => {
            eprintln!("bardo-shell: assistant: listing the agents: {error}");
            return closed(&msgs, UNREACHED);
        }
        Err(silent) => {
            eprintln!("bardo-shell: assistant: {silent}");
            return closed(&msgs, UNREACHED);
        }
    };
    let agents: Vec<Agent> = agents
        .into_iter()
        .map(|(id, name)| Agent { id, name })
        .collect();
    let chosen = agents
        .iter()
        .find(|agent| agent.id == preferred)
        .or_else(|| agents.first())
        .map(|agent| agent.id.clone());
    send(&msgs, AssistantEvent::Agents(agents));
    let Some(chosen) = chosen else {
        return closed(&msgs, NO_ASSISTANT);
    };
    send(
        &msgs,
        AssistantEvent::Conversation(ConversationEvent::Opening(chosen.clone())),
    );
    let opened = async {
        let host = AgentProxy::new(&connection).await?;
        let path = host.open(&chosen, &home.to_string_lossy()).await?;
        let session = AgentSessionProxy::builder(&connection)
            .path(path)?
            .build()
            .await?;
        let updates = session.receive_update().await?;
        let asks = session.receive_ask().await?;
        let ended = session.receive_ended().await?;
        Ok::<_, zbus::Error>((session, updates, asks, ended))
    };
    // Starting an agent can take a while: the open call is not bounded by the bus limit.
    let (session, mut updates, mut asks, mut ended) = match opened.await {
        Ok(opened) => opened,
        Err(error) => {
            eprintln!("bardo-shell: assistant: opening a session: {error}");
            return closed(&msgs, UNREACHED);
        }
    };
    if msgs.send(Msg::Session(session)).is_err() {
        return;
    }
    loop {
        let event = tokio::select! {
            Some(signal) = next(&mut updates) => {
                let Ok(args) = signal.args() else { continue };
                match acp::change_of(args.update()) {
                    Ok(Some(change)) => ConversationEvent::Update(change),
                    Ok(None) => continue,
                    Err(error) => {
                        eprintln!("bardo-shell: assistant: an update: {error}");
                        continue;
                    }
                }
            }
            Some(signal) = next(&mut asks) => {
                let Ok(args) = signal.args() else { continue };
                match acp::permission_of(args.request(), args.json()) {
                    Ok(ask) => ConversationEvent::Asked(ask),
                    Err(error) => {
                        eprintln!("bardo-shell: assistant: a question: {error}");
                        continue;
                    }
                }
            }
            Some(signal) = next(&mut ended) => {
                if let Ok(args) = signal.args() {
                    eprintln!("bardo-shell: assistant: the session ended: {}", args.reason());
                }
                closed(&msgs, ENDED);
                return;
            }
            else => return,
        };
        if !send(&msgs, AssistantEvent::Conversation(event)) {
            return;
        }
    }
}
