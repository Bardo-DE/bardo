//! A request the caller watches: `Request.Progress` comes out as it happens and the caller may
//! say `Proceed` or `Close` while it runs. When the router is about to ask the person it says
//! `Confirming(id)`.
//!
//! A transport that cannot watch (the default of `Transport::watch`) answers once: its events
//! are the answer alone, and `proceed` and `close` do nothing.

use crate::intents::{ClientError, Intents};
use crate::transport::{Transport, TransportError};
use action_core::{ActivationToken, CallProgress, CallRefusal, Outcome};
use action_vocab::{CallRequest, WindowKey};
use action_wire::{IntentsReply, IntentsRequest};
use std::pin::Pin;
use std::sync::Arc;

/// A boxed future, so the two ends of a watch are trait objects.
pub type Boxed<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// One thing a watched request says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said {
    /// How far it is.
    Progress(CallProgress),
    /// Its answer. Nothing follows.
    Answer(Box<IntentsReply>),
}

/// What a watched request says, in order.
pub trait Events: Send {
    /// The next thing it says: progress, then the answer, then `Closed`.
    fn next(&mut self) -> Boxed<'_, Result<Said, TransportError>>;
}

/// What the caller says back to a request in flight.
pub trait Steering: Send + Sync {
    /// The caller is ready: the router may show the sheet.
    fn proceed(&self) -> Boxed<'_, Result<(), TransportError>>;
    /// Takes the request back: no answer follows, and a sheet that is up is withdrawn.
    fn close(&self) -> Boxed<'_, Result<(), TransportError>>;
    /// The request's object path on the bus (`/org/bardo/Intents1/request/<n>`), for a transport
    /// that has one; none for the router in process.
    fn request(&self) -> Option<String> {
        None
    }
}

/// The two ends of one watched request.
pub struct Watched {
    /// What it says.
    pub events: Box<dyn Events>,
    /// What may be said to it.
    pub steering: Arc<dyn Steering>,
}

impl std::fmt::Debug for Watched {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Watched")
    }
}

/// A request answered in one piece: its events are the answer alone.
#[derive(Debug)]
struct Once(Option<IntentsReply>);

impl Events for Once {
    fn next(&mut self) -> Boxed<'_, Result<Said, TransportError>> {
        let said = self.0.take().map(|reply| Said::Answer(Box::new(reply)));
        Box::pin(std::future::ready(said.ok_or(TransportError::Closed)))
    }
}

/// Nothing to proceed or close: the request is already answered, or nobody on the other end
/// takes the word.
#[derive(Debug)]
pub(crate) struct Settled;

impl Steering for Settled {
    fn proceed(&self) -> Boxed<'_, Result<(), TransportError>> {
        Box::pin(std::future::ready(Ok(())))
    }

    fn close(&self) -> Boxed<'_, Result<(), TransportError>> {
        Box::pin(std::future::ready(Ok(())))
    }
}

impl Watched {
    /// A request that was answered in one piece.
    #[must_use]
    pub fn answered(reply: IntentsReply) -> Self {
        Self {
            events: Box::new(Once(Some(reply))),
            steering: Arc::new(Settled),
        }
    }
}

/// What a watched `Run.Perform` says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PerformEvent {
    /// How far the call is: `Reviewing`, `Previewing`, `Confirming(id)` (the sheet is up),
    /// `Dispatched`.
    Progress(CallProgress),
    /// The call's own end. Nothing follows.
    Done(Box<Result<Outcome, CallRefusal>>),
}

/// A `Run.Perform` in flight: read what it says. Nothing waits for the caller.
pub struct PerformWatch {
    events: Box<dyn Events>,
    request: Option<String>,
}

impl std::fmt::Debug for PerformWatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PerformWatch")
    }
}

impl PerformWatch {
    /// The request's object path on the bus, for a transport that has one (a call over D-Bus);
    /// none for the router in process.
    #[must_use]
    pub fn request(&self) -> Option<&str> {
        self.request.as_deref()
    }

    /// The next event; the call's end is the last, and a refused request is an error.
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the request could not be made or the service's reply was not
    /// the one wanted.
    pub async fn next(&mut self) -> Result<PerformEvent, ClientError> {
        match self.events.next().await? {
            Said::Progress(progress) => Ok(PerformEvent::Progress(progress)),
            Said::Answer(reply) => match *reply {
                IntentsReply::Performed(end) => Ok(PerformEvent::Done(end)),
                IntentsReply::Refused(why) => Err(ClientError::Refused(why)),
                _ => Err(ClientError::Unexpected),
            },
        }
    }
}

impl<T: Transport> Intents<T> {
    /// `perform`, watched: the progress of the call comes out as it happens (a person's sheet is
    /// announced as `Confirming(id)` as it is drawn) and the end is the last event. A transport
    /// that cannot watch gives the end alone.
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the request could not be made or the service's reply was not
    /// the one wanted.
    pub async fn perform_watched(
        &self,
        call: CallRequest,
        parent_window: Option<WindowKey>,
    ) -> Result<PerformWatch, ClientError> {
        self.perform_watched_activated(call, parent_window, None)
            .await
    }

    /// `perform_watched` with the launcher's activation token (see `perform_activated`).
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the request could not be made or the service's reply was not
    /// the one wanted.
    pub async fn perform_watched_activated(
        &self,
        call: CallRequest,
        parent_window: Option<WindowKey>,
        activation: Option<ActivationToken>,
    ) -> Result<PerformWatch, ClientError> {
        let Watched { events, steering } = self
            .transport()
            .watch(IntentsRequest::Perform {
                activation,
                call,
                parent_window,
            })
            .await?;
        Ok(PerformWatch {
            events,
            request: steering.request(),
        })
    }
}
