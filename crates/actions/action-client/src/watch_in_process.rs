//! Watching a request of the router in the caller's own process. There is no runtime here to
//! run the router's future beside the caller, so the events drive it: the future is polled by
//! `Events::next`, which hands out what it said (progress, then the answer) in order. A caller
//! that proceeds or closes must keep reading the events for the router to see it.

use crate::transport::TransportError;
use crate::watch::{Boxed, Events, Said, Settled, Watched};
use action_core::CallProgress;
use action_router::{Queue, Router, Seams, Watch};
use action_wire::{CallerId, IntentsReply, IntentsRequest};
use std::pin::Pin;
use std::sync::Arc;
use std::task::Poll;

type Handling = Pin<Box<dyn Future<Output = IntentsReply> + Send>>;

struct Driven {
    handling: Option<Handling>,
    answer: Option<IntentsReply>,
    progress: Arc<Queue<CallProgress>>,
}

impl Events for Driven {
    fn next(&mut self) -> Boxed<'_, Result<Said, TransportError>> {
        Box::pin(std::future::poll_fn(move |cx| {
            if let Some(handling) = self.handling.as_mut()
                && let Poll::Ready(reply) = handling.as_mut().poll(cx)
            {
                self.handling = None;
                self.answer = Some(reply);
            }
            if let Some(progress) = self.progress.take() {
                return Poll::Ready(Ok(Said::Progress(progress)));
            }
            match (self.answer.take(), &self.handling) {
                (Some(reply), _) => Poll::Ready(Ok(Said::Answer(Box::new(reply)))),
                (None, None) => Poll::Ready(Err(TransportError::Closed)),
                (None, Some(_)) => Poll::Pending,
            }
        }))
    }
}

/// `request` handled by `router` as `caller`, watched.
pub(crate) fn watched<S: Seams + 'static>(
    router: Arc<Router<S>>,
    caller: CallerId,
    request: IntentsRequest,
) -> Watched {
    let progress = Queue::new();
    let told = Arc::clone(&progress);
    let watch = Watch::listening(move |p| {
        told.push(p);
        Box::pin(std::future::ready(()))
    });
    let handling: Handling =
        Box::pin(async move { router.handle_watched(&caller, request, watch).await });
    Watched {
        events: Box::new(Driven {
            handling: Some(handling),
            answer: None,
            progress,
        }),
        steering: Arc::new(Settled),
    }
}
