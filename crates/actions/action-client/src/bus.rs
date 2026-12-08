//! `DbusTransport::call`: one match from a request to the member of `org.bardo.Intents1` that
//! carries it. Bodies are the JSON of the typed value named in `action-dbus`; a request that
//! `actiond` refuses before it is a call arrives as a bus error (`IntentsError`) and comes back
//! as `IntentsReply::Refused`, a refused call as part of its body.
//!
//! Three members answer a Request object (`Run.Perform`, `Run.Undo`, `Run.UndoAll`): the reply is the `Response` signal at the
//! returned path, whose body is the JSON of the typed answer under code 0, or of a
//! `WireRefusal` under code 2. The signal is subscribed to before the call, so an answer that
//! is quicker than the method's own reply is not lost, and it counts only from actiond's own
//! connection.

use crate::transport::TransportError;
use action_core::{CallRefusal, ContextSnapshot, Outcome, UndoFault};
use action_dbus::{
    BusConnection, ContextProxy, ControlProxy, Details, INTENTS_BUS, IndexProxy, IntentsError,
    RegistryProxy, RunProxy, SearchProxy,
};
use action_wire::{IntentsReply, IntentsRequest, UndoReport, WireRefusal};
use serde::Serialize;
use serde::de::DeserializeOwned;
use zbus::zvariant::OwnedObjectPath;

type Reply = Result<IntentsReply, TransportError>;

fn to_json<T: Serialize>(value: &T) -> Result<String, TransportError> {
    serde_json::to_string(value).map_err(|e| TransportError::Malformed(e.to_string()))
}

fn from_json<T: DeserializeOwned>(text: &str) -> Result<T, TransportError> {
    serde_json::from_str(text).map_err(|e| TransportError::Malformed(e.to_string()))
}

fn bus<E: std::fmt::Display>(error: E) -> TransportError {
    TransportError::Bus(error.to_string())
}

/// What a failed method call is: a request the router refused, or a bus that did not carry it.
fn refusal_of(error: zbus::Error) -> Result<WireRefusal, TransportError> {
    match IntentsError::from(error) {
        IntentsError::NotAllowed(_) => Ok(WireRefusal::NotAllowed),
        IntentsError::Malformed(_) => Ok(WireRefusal::Malformed),
        IntentsError::ZBus(error) => Err(fault_of(error)),
    }
}

/// A bus error that means actiond is not there is `Closed`; anything else is the bus's.
pub(crate) fn fault_of(error: zbus::Error) -> TransportError {
    match &error {
        zbus::Error::MethodError(name, _, _)
            if matches!(
                name.as_str(),
                "org.freedesktop.DBus.Error.ServiceUnknown"
                    | "org.freedesktop.DBus.Error.NameHasNoOwner"
                    | "org.freedesktop.DBus.Error.NoReply"
                    | "org.freedesktop.DBus.Error.Disconnected"
            ) =>
        {
            TransportError::Closed
        }
        zbus::Error::InputOutput(_) => TransportError::Closed,
        _ => bus(error),
    }
}

fn refused(error: zbus::Error) -> Reply {
    refusal_of(error).map(IntentsReply::Refused)
}

/// A method that answers a body.
fn body<T: DeserializeOwned>(
    answer: zbus::Result<String>,
    wrap: impl FnOnce(T) -> IntentsReply,
) -> Reply {
    match answer {
        Ok(text) => Ok(wrap(from_json(&text)?)),
        Err(error) => refused(error),
    }
}

/// A method whose body is `Result<T, CallRefusal>`: the call it stands for may be refused.
fn called<T: DeserializeOwned>(
    answer: zbus::Result<String>,
    wrap: impl FnOnce(T) -> IntentsReply,
) -> Reply {
    body(answer, |end: Result<T, CallRefusal>| match end {
        Ok(value) => wrap(value),
        Err(why) => IntentsReply::Refused(WireRefusal::Call(why)),
    })
}

/// A method that answers nothing.
fn nothing(answer: zbus::Result<()>) -> Reply {
    match answer {
        Ok(()) => Ok(IntentsReply::Done),
        Err(error) => refused(error),
    }
}

/// Starts a request and waits for its `Response`: the code and body, or the error of the
/// method that did not start one.
async fn requested(
    connection: &BusConnection,
    start: impl Future<Output = zbus::Result<OwnedObjectPath>>,
) -> Result<(u32, String), TransportError> {
    match crate::awaiting::requested(connection, INTENTS_BUS, start).await? {
        Ok(response) => Ok(response),
        Err(error) => match refusal_of(error) {
            Ok(refusal) => Ok((2, to_json(&refusal)?)),
            Err(fault) => Err(fault),
        },
    }
}

/// Reads the `Response` of a request: the typed answer under code 0, a refusal under code 2.
pub(crate) fn response<T: DeserializeOwned>(
    answer: Result<(u32, String), TransportError>,
    wrap: impl FnOnce(T) -> IntentsReply,
) -> Reply {
    let (code, reply) = answer?;
    match code {
        0 => Ok(wrap(from_json(&reply)?)),
        2 => Ok(IntentsReply::Refused(from_json(&reply)?)),
        _ => Err(TransportError::Closed),
    }
}

/// The `options` of a request whose caller watches it.
fn watching_options() -> Details {
    let mut options = Details::new();
    if let Ok(on) = zbus::zvariant::OwnedValue::try_from(zbus::zvariant::Value::Bool(true)) {
        options.insert(action_dbus::OPTION_WATCH.to_owned(), on);
    }
    options
}

/// `options` with the launcher's activation token added, when there is one.
fn with_activation(mut options: Details, token: Option<&action_core::ActivationToken>) -> Details {
    let value = token.and_then(|t| {
        zbus::zvariant::OwnedValue::try_from(zbus::zvariant::Value::from(t.as_str())).ok()
    });
    if let Some(value) = value {
        options.insert(action_dbus::OPTION_ACTIVATION.to_owned(), value);
    }
    options
}

/// `Run.Perform` for a caller that watches it: the option tells actiond to say how far the
/// request is. Any other request is answered in one piece.
pub(crate) async fn watch(
    connection: &BusConnection,
    request: IntentsRequest,
) -> Result<crate::watch::Watched, TransportError> {
    let options = watching_options();
    match request {
        IntentsRequest::Perform {
            call,
            parent_window,
            activation,
        } => {
            let options = with_activation(options, activation.as_ref());
            let run = RunProxy::new(connection).await.map_err(bus)?;
            let (call, window) = (to_json(&call)?, to_json(&parent_window)?);
            let start = run.perform(&call, &window, &options);
            let started =
                crate::watch_bus::watching(connection, start, crate::watch_bus::perform_reading)
                    .await?;
            match started {
                Ok(watched) => Ok(watched),
                Err(error) => Ok(crate::watch::Watched::answered(refused(error)?)),
            }
        }
        other => Ok(crate::watch::Watched::answered(
            call(connection, other).await?,
        )),
    }
}

/// Sends `request` over `connection` and reads its one reply.
#[expect(
    clippy::too_many_lines,
    reason = "one arm per request kind, each a single bus call: the match is the table of the wire, and splitting it would only scatter the arms"
)]
pub(crate) async fn call(connection: &BusConnection, request: IntentsRequest) -> Reply {
    use IntentsRequest as Q;
    let c = connection;
    let options = Details::new();
    match request {
        Q::Manifests => {
            let rows = RegistryProxy::new(c).await.map_err(bus)?.manifests().await;
            match rows {
                Ok(rows) => {
                    let manifests = rows
                        .iter()
                        .map(|(_, text)| from_json(text))
                        .collect::<Result<Vec<_>, _>>()?;
                    Ok(IntentsReply::Manifests(manifests))
                }
                Err(error) => refused(error),
            }
        }
        Q::IndexPush(batch) => {
            let index = IndexProxy::new(c).await.map_err(bus)?;
            nothing(index.push(&to_json(&batch)?).await)
        }
        Q::IndexReset { epoch } => {
            let index = IndexProxy::new(c).await.map_err(bus)?;
            nothing(index.reset(epoch).await)
        }
        Q::Search(ask) => {
            let search = SearchProxy::new(c).await.map_err(bus)?;
            let answer = search
                .query(&ask.text, &to_json(&ask.scope)?, ask.generation.0)
                .await;
            body(answer, IntentsReply::Hits)
        }
        Q::SearchCancel(generation) => {
            let search = SearchProxy::new(c).await.map_err(bus)?;
            nothing(search.cancel(generation.0).await)
        }
        Q::Perform {
            call,
            parent_window,
            activation,
        } => {
            let options = with_activation(options, activation.as_ref());
            let run = RunProxy::new(c).await.map_err(bus)?;
            let (call, window) = (to_json(&call)?, to_json(&parent_window)?);
            let start = run.perform(&call, &window, &options);
            response(
                requested(c, start).await,
                |end: Result<Outcome, CallRefusal>| IntentsReply::Performed(Box::new(end)),
            )
        }
        Q::DryRun { call } => {
            let run = RunProxy::new(c).await.map_err(bus)?;
            let answer = run.dry_run(&to_json(&call)?).await;
            called(answer, IntentsReply::Preview)
        }
        Q::Preview(entity) => {
            let run = RunProxy::new(c).await.map_err(bus)?;
            called(run.preview(&to_json(&entity)?).await, IntentsReply::Preview)
        }
        Q::Suggest(ask) => {
            let run = RunProxy::new(c).await.map_err(bus)?;
            called(
                run.suggest(&to_json(&ask)?).await,
                IntentsReply::Suggestions,
            )
        }
        Q::Undo(entry) => {
            let run = RunProxy::new(c).await.map_err(bus)?;
            response(
                requested(c, run.undo(entry.0)).await,
                |end: Result<(), UndoFault>| IntentsReply::Undone(end),
            )
        }
        Q::UndoAll(scope) => {
            let run = RunProxy::new(c).await.map_err(bus)?;
            let scope = to_json(&scope)?;
            let start = run.undo_all(&scope);
            response(requested(c, start).await, |r: UndoReport| {
                IntentsReply::UndoneAll(r)
            })
        }
        Q::Context { app } => {
            let context = ContextProxy::new(c).await.map_err(bus)?;
            let answer = context.current(app.as_str()).await;
            called(answer, |view: ContextSnapshot| {
                IntentsReply::Context(Box::new(view))
            })
        }
        Q::ControlHalt { scope, cause } => {
            let proxy = ControlProxy::new(c).await.map_err(bus)?;
            nothing(proxy.halt(&to_json(&scope)?, &to_json(&cause)?).await)
        }
        Q::ControlResume { scope } => {
            let proxy = ControlProxy::new(c).await.map_err(bus)?;
            nothing(proxy.resume(&to_json(&scope)?).await)
        }
        Q::ControlState => {
            let proxy = ControlProxy::new(c).await.map_err(bus)?;
            body(proxy.state().await, IntentsReply::State)
        }
        Q::ControlJournal(filter) => {
            let proxy = ControlProxy::new(c).await.map_err(bus)?;
            body(
                proxy.journal(&to_json(&filter)?).await,
                IntentsReply::Journal,
            )
        }
        Q::ControlTerminalGrants => {
            let proxy = ControlProxy::new(c).await.map_err(bus)?;
            body(proxy.terminal_grants().await, IntentsReply::TerminalGrants)
        }
        Q::ControlTerminalRevoke(action) => {
            let proxy = ControlProxy::new(c).await.map_err(bus)?;
            nothing(proxy.revoke_terminal_grant(&to_json(&action)?).await)
        }
        Q::ControlStandingGrants => {
            let proxy = ControlProxy::new(c).await.map_err(bus)?;
            body(proxy.standing_grants().await, IntentsReply::StandingGrants)
        }
        Q::ControlStandingRevoke(id) => {
            let proxy = ControlProxy::new(c).await.map_err(bus)?;
            nothing(proxy.revoke_standing_grant(&to_json(&id)?).await)
        }
    }
}
