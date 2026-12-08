//! The two interfaces of the host on the session bus: `org.bardo.Agent1` at `/org/bardo/Agent`
//! (the installed agents, and opening a session on one) and `org.bardo.AgentSession1` at
//! `/org/bardo/Agent/session/<n>` (one conversation).
//!
//! Only the shell and the Settings app may list the agents; only the shell may open a session and
//! call a session. A session answers the one connection that opened it, and
//! sends it its signals alone (a conversation is not broadcast to the bus). Each session is a
//! task that owns the `AcpSession` and races the agent's next event against the commands the
//! object sends it, so a prompt call returns when the agent's turn ends, with the updates and
//! the permission requests of the turn sent as signals meanwhile. A session ends when the caller
//! closes it or leaves the bus.

use crate::fault::HostError;
use crate::host::{Host, Session};
use action_dbus::BusConnection;
use agent_acp_dbus::{AGENT_NAME, AGENT_PATH};
use agent_acp_host::{Event, TurnEnd};
use agent_client_protocol::schema::v1::PermissionOptionId;
use base_path::AbsPath;
use futures_util::StreamExt;
use permission_core::ProgramName;
use serde::Serialize;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::{mpsc, oneshot};
use zbus::fdo::{self, NameOwnerChangedStream};
use zbus::message::Header;
use zbus::zvariant::OwnedObjectPath;

const SESSION_INTERFACE: &str = "org.bardo.AgentSession1";

/// What a session object asks its task to do.
enum Command {
    /// Begin a turn; the sender is answered when the turn ends.
    Prompt {
        text: String,
        ended: oneshot::Sender<fdo::Result<()>>,
    },
    Cancel,
    Answer {
        request: u64,
        option: PermissionOptionId,
        done: oneshot::Sender<fdo::Result<()>>,
    },
    /// End the session; the sender, if any, is told when it has ended.
    Close(Option<oneshot::Sender<()>>),
}

fn gone() -> fdo::Error {
    fdo::Error::Failed("the session has ended".to_owned())
}

/// The session's loop has stopped, so the channel to it is closed (`closed` says which way).
fn session_ended(closed: &impl std::fmt::Display) -> fdo::Error {
    fdo::Error::Failed(format!("the session has ended: {closed}"))
}

/// The root object.
struct AgentObject {
    host: Arc<Host>,
    next: AtomicU64,
}

impl AgentObject {
    /// The unique name of the caller, when it is the shell.
    async fn shell(&self, header: &Header<'_>) -> fdo::Result<String> {
        let sender = header.sender().map(zbus::names::UniqueName::as_str);
        self.host.require_shell(sender).await?;
        sender
            .map(str::to_owned)
            .ok_or_else(|| fdo::Error::AccessDenied("no sender".to_owned()))
    }
}

#[zbus::interface(name = "org.bardo.Agent1")]
impl AgentObject {
    async fn agents(
        &self,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<Vec<(String, String)>> {
        let sender = header.sender().map(zbus::names::UniqueName::as_str);
        self.host.require_agent_list_reader(sender).await?;
        Ok(self.host.agents())
    }

    async fn open(
        &self,
        agent: String,
        cwd: String,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &zbus::Connection,
        #[zbus(object_server)] server: &zbus::ObjectServer,
    ) -> fdo::Result<OwnedObjectPath> {
        let owner = self.shell(&header).await?;
        let invalid = |e: &dyn std::fmt::Display| fdo::Error::InvalidArgs(e.to_string());
        let program = ProgramName::parse(&agent).map_err(|e| invalid(&e))?;
        let cwd = AbsPath::parse(&cwd).map_err(|e| invalid(&e))?;
        let n = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        let mut session = self
            .host
            .session(&program, n)
            .ok_or_else(|| fdo::Error::InvalidArgs(format!("{agent} is not an installed agent")))?;
        // Subscribed before the agent starts, so a caller that leaves meanwhile ends the session.
        let leaving = fdo::DBusProxy::new(connection)
            .await?
            .receive_name_owner_changed_with_args(&[(0, owner.as_str())])
            .await?;
        if let Err(error) = session.start(cwd).await {
            session.close().await;
            return Err(fdo::Error::Failed(error.to_string()));
        }
        let path = format!("{AGENT_PATH}/session/{n}");
        let (commands, inbox) = mpsc::channel(8);
        let object = SessionObject {
            commands,
            owner: owner.clone(),
        };
        if let Err(error) = server.at(path.as_str(), object).await {
            session.close().await;
            return Err(error.into());
        }
        let out = Out {
            connection: connection.clone(),
            path: path.clone(),
            to: owner,
        };
        tokio::spawn(run(session, inbox, out, leaving));
        OwnedObjectPath::try_from(path).map_err(|e| fdo::Error::Failed(e.to_string()))
    }
}

/// One conversation, as the bus sees it: it passes the calls to the session's task.
struct SessionObject {
    commands: mpsc::Sender<Command>,
    owner: String,
}

impl SessionObject {
    fn opener(&self, header: &Header<'_>) -> fdo::Result<()> {
        match header.sender() {
            Some(sender) if sender.as_str() == self.owner => Ok(()),
            _ => Err(fdo::Error::AccessDenied("not your session".to_owned())),
        }
    }

    async fn send(&self, command: Command) -> fdo::Result<()> {
        self.commands
            .send(command)
            .await
            .map_err(|closed| session_ended(&closed))
    }
}

#[zbus::interface(name = "org.bardo.AgentSession1")]
impl SessionObject {
    async fn prompt(&self, text: String, #[zbus(header)] header: Header<'_>) -> fdo::Result<()> {
        self.opener(&header)?;
        let (ended, turn) = oneshot::channel();
        self.send(Command::Prompt { text, ended }).await?;
        turn.await.map_err(|closed| session_ended(&closed))?
    }

    async fn cancel(&self, #[zbus(header)] header: Header<'_>) -> fdo::Result<()> {
        self.opener(&header)?;
        self.send(Command::Cancel).await
    }

    async fn answer(
        &self,
        request: String,
        option: String,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<()> {
        self.opener(&header)?;
        let request = request.parse().map_err(|error| {
            fdo::Error::InvalidArgs(format!("{request} is not a request: {error}"))
        })?;
        let (done, answered) = oneshot::channel();
        let option = PermissionOptionId::new(option);
        self.send(Command::Answer {
            request,
            option,
            done,
        })
        .await?;
        answered.await.map_err(|closed| session_ended(&closed))?
    }

    async fn close(&self, #[zbus(header)] header: Header<'_>) -> fdo::Result<()> {
        self.opener(&header)?;
        let (done, closed) = oneshot::channel();
        if self.send(Command::Close(Some(done))).await.is_ok() {
            // The task answers once the session has ended; a task that is gone has ended it.
            let _ = closed.await;
        }
        Ok(())
    }
}

/// Where a session's signals go: its opener, from its object.
struct Out {
    connection: zbus::Connection,
    path: String,
    to: String,
}

impl Out {
    async fn signal<B: Serialize + zbus::zvariant::DynamicType>(&self, name: &str, body: &B) {
        let sent = self
            .connection
            .emit_signal(
                Some(self.to.as_str()),
                self.path.as_str(),
                SESSION_INTERFACE,
                name,
                body,
            )
            .await;
        if let Err(error) = sent {
            tracing::debug!(%error, name, "the session's caller could not be told");
        }
    }

    /// The signal `name` with the one string `json`.
    async fn json<T: Serialize>(&self, name: &str, value: &T) {
        match serde_json::to_string(value) {
            Ok(json) => self.signal(name, &(json,)).await,
            Err(error) => tracing::warn!(%error, name, "a session value could not be written"),
        }
    }
}

/// What the task of a session heard.
enum Step {
    Command(Option<Command>),
    Event(Option<Event>),
}

/// The session's task: returns when the session has ended and its object is gone.
async fn run(
    mut session: Session,
    mut inbox: mpsc::Receiver<Command>,
    out: Out,
    leaving: NameOwnerChangedStream,
) {
    let departed = departed(leaving);
    tokio::pin!(departed);
    let mut turn: Option<oneshot::Sender<fdo::Result<()>>> = None;
    let mut closer = None;
    let reason = loop {
        let in_turn = session.in_turn();
        let step = tokio::select! {
            command = inbox.recv() => Step::Command(command),
            event = session.next_event(), if in_turn => Step::Event(event),
            () = &mut departed => break "the caller left",
        };
        match step {
            Step::Event(Some(Event::Update(update))) => out.json("Update", &update).await,
            Step::Event(Some(Event::Permission { request, ask })) => {
                match serde_json::to_string(&ask) {
                    Ok(json) => out.signal("Ask", &(request.to_string(), json)).await,
                    Err(error) => {
                        tracing::warn!(%error, "a permission request could not be written");
                    }
                }
            }
            Step::Event(Some(Event::TurnEnded(end))) => {
                let ended = match end {
                    TurnEnd::Failed => Err(fdo::Error::Failed(
                        "the agent could not finish the turn".to_owned(),
                    )),
                    _ => Ok(()),
                };
                answer(&mut turn, ended);
            }
            Step::Event(None) => answer(&mut turn, Err(gone())),
            Step::Command(None) => break "closed",
            Step::Command(Some(Command::Close(done))) => {
                closer = done;
                break "closed";
            }
            Step::Command(Some(Command::Prompt { text, ended })) => {
                match session.prompt(text) {
                    Ok(()) => turn = Some(ended),
                    Err(error) => {
                        // The caller may have gone away; nothing to tell then.
                        let _ = ended.send(Err(fdo::Error::Failed(error.to_string())));
                    }
                }
            }
            Step::Command(Some(Command::Cancel)) => session.cancel(),
            Step::Command(Some(Command::Answer {
                request,
                option,
                done,
            })) => {
                let told = session
                    .answer_permission(request, &option)
                    .map_err(|e| fdo::Error::InvalidArgs(e.to_string()));
                let _ = done.send(told);
            }
        }
    };
    session.close().await;
    answer(&mut turn, Err(gone()));
    out.signal("Ended", &(reason,)).await;
    if let Some(done) = closer {
        let _ = done.send(());
    }
    // After the close call has its answer: removing the object waits for the calls still in it.
    let removed = out
        .connection
        .object_server()
        .remove::<SessionObject, _>(out.path.as_str())
        .await;
    if let Err(error) = removed {
        tracing::debug!(%error, "the session's object could not be removed");
    }
}

/// Answers the prompt call that waits for the turn, if one does.
fn answer(turn: &mut Option<oneshot::Sender<fdo::Result<()>>>, ended: fdo::Result<()>) {
    if let Some(waiting) = turn.take() {
        // A caller that stopped waiting needs no answer.
        let _ = waiting.send(ended);
    }
}

/// Resolves when the caller's connection leaves the bus.
async fn departed(mut owners: NameOwnerChangedStream) {
    while let Some(signal) = owners.next().await {
        if signal.args().is_ok_and(|args| args.new_owner().is_none()) {
            return;
        }
    }
}

/// Serves `Agent1` on `bus` and takes the name; returns when the bus connection closes.
///
/// # Errors
///
/// [`HostError`] when the bus refuses the object or the name.
pub(crate) async fn serve(host: Host, bus: &BusConnection) -> Result<(), HostError> {
    let object = AgentObject {
        host: Arc::new(host),
        next: AtomicU64::new(0),
    };
    bus.object_server().at(AGENT_PATH, object).await?;
    dbus_kit::ready::serving(bus).await?;
    dbus_kit::name::claim(bus, AGENT_NAME).await?;
    let mut messages = zbus::MessageStream::from(bus);
    while messages.next().await.is_some() {}
    Ok(())
}
