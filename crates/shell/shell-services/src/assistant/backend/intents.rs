//! What the shell asks actiond as the launcher: the things apps index, the manifests that say
//! which of them open in their apps, and performing an action the person picked.

use std::collections::BTreeSet;

use action_client::{DbusTransport, Intents};
use action_core::{Hit, SearchAsk, SearchScope};
use action_dbus::{RegistryProxy, SearchProxy};
use action_vocab::{CallRequest, Generation as SearchGeneration};
use shell_launcher::Generation;
use shell_model::assistant::{AssistantEvent, Opener, openers_of};
use tokio::sync::mpsc::UnboundedSender;
use zbus::Connection;

use super::run::Msg;
use crate::call_error::CallError;
use crate::stream::next;

fn intents(connection: &Connection) -> Intents<DbusTransport> {
    Intents::over(DbusTransport::new(connection.clone()))
}

fn say(msgs: &UnboundedSender<Msg>, event: AssistantEvent) -> bool {
    msgs.send(Msg::Event(event)).is_ok()
}

/// Search the apps' indexes for `text`: the indexed hits now (late ones come by signal, see
/// [`follow`]).
pub(super) async fn search(
    connection: Connection,
    text: String,
    generation: Generation,
    msgs: UnboundedSender<Msg>,
) {
    let ask = SearchAsk {
        text,
        scope: SearchScope::Everything,
        generation: SearchGeneration(generation.0),
    };
    let event = match intents(&connection).search(ask).await {
        Ok(hits) => AssistantEvent::ThingsFound(generation, hits),
        Err(error) => {
            eprintln!("bardo-shell: assistant: searching: {error}");
            AssistantEvent::ThingsFailed(generation)
        }
    };
    say(&msgs, event);
}

/// The kinds of thing the installed manifests say apps open in their own windows.
async fn declared(connection: &Connection) -> Result<BTreeSet<Opener>, CallError> {
    intents(connection)
        .manifests()
        .await
        .map(|all| openers_of(&all))
        .map_err(CallError::from)
}

/// Perform `call` as the person asked, on no session.
pub(super) async fn perform(connection: &Connection, call: CallRequest) -> Result<(), CallError> {
    intents(connection)
        .perform(call, None, None)
        .await?
        .map(|_| ())
        .map_err(|refusal| CallError::Declined(format!("{refusal:?}")))
}

/// What actiond says on its own while it is on the bus: the hits an app answered late and the
/// apps' manifests. Ends when the bus or the receiver goes.
pub(super) async fn follow(connection: Connection, msgs: UnboundedSender<Msg>) {
    let (Ok(search), Ok(registry)) = (
        SearchProxy::new(&connection).await,
        RegistryProxy::new(&connection).await,
    ) else {
        return std::future::pending().await;
    };
    let (Ok(mut hits), Ok(mut manifests)) = (
        search.receive_hits().await,
        registry.receive_manifest_changed().await,
    ) else {
        return std::future::pending().await;
    };
    if let Ok(found) = declared(&connection).await
        && !say(&msgs, AssistantEvent::Openers(found))
    {
        return;
    }
    loop {
        let sent = tokio::select! {
            Some(signal) = next(&mut hits) => {
                let Ok(args) = signal.args() else { continue };
                let Ok(found) = serde_json::from_str::<Vec<Hit>>(args.hits()) else { continue };
                say(&msgs, AssistantEvent::ThingsLate(Generation(*args.generation()), found))
            }
            Some(_) = next(&mut manifests) => match declared(&connection).await {
                Ok(found) => say(&msgs, AssistantEvent::Openers(found)),
                Err(_) => continue,
            },
            else => return,
        };
        if !sent {
            return;
        }
    }
}
