//! A requester that watches its request: what the router tells it while a `Run.Perform` is in
//! flight (`Request.Progress`). The router is pure, so the report is a callback the transport
//! fills in; a request nobody watches has none (`Watch::none`).
//!
//! `Queue` is the small async primitive a transport needs to build a `Watch` without a runtime
//! of its own: values read one at a time, in order.

use action_core::CallProgress;
use std::collections::VecDeque;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::{Poll, Waker};

type Telling = Arc<dyn Fn(CallProgress) -> Pin<Box<dyn Future<Output = ()> + Send>> + Send + Sync>;

/// How a requester takes part in its own request.
#[derive(Clone, Default)]
pub struct Watch {
    progress: Option<Telling>,
}

impl std::fmt::Debug for Watch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Watch")
            .field("watched", &self.progress.is_some())
            .finish_non_exhaustive()
    }
}

impl Watch {
    /// Nobody watches: progress goes nowhere.
    #[must_use]
    pub fn none() -> Self {
        Self::default()
    }

    /// A watcher: `progress` carries each step to it.
    pub fn listening<P>(progress: P) -> Self
    where
        P: Fn(CallProgress) -> Pin<Box<dyn Future<Output = ()> + Send>> + Send + Sync + 'static,
    {
        Self {
            progress: Some(Arc::new(progress)),
        }
    }

    /// Tells the watcher how far the call is.
    pub(crate) async fn tell(&self, progress: CallProgress) {
        if let Some(tell) = &self.progress {
            tell(progress).await;
        }
    }
}

fn locked<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[derive(Debug)]
struct QueueState<T> {
    items: VecDeque<T>,
    wakers: Vec<Waker>,
}

/// Values handed from one side to the other and read one at a time, in order.
#[derive(Debug)]
pub struct Queue<T>(Mutex<QueueState<T>>);

impl<T> Default for Queue<T> {
    fn default() -> Self {
        Self(Mutex::new(QueueState {
            items: VecDeque::new(),
            wakers: Vec::new(),
        }))
    }
}

impl<T: Send> Queue<T> {
    /// An empty queue.
    #[must_use]
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Adds a value and wakes the reader.
    pub fn push(&self, item: T) {
        let mut state = locked(&self.0);
        state.items.push_back(item);
        state.wakers.drain(..).for_each(Waker::wake);
    }

    /// The next value if one is waiting.
    pub fn take(&self) -> Option<T> {
        locked(&self.0).items.pop_front()
    }

    /// The next value, waiting for one.
    pub fn next(self: &Arc<Self>) -> impl Future<Output = T> + Send + use<T> {
        let queue = Arc::clone(self);
        std::future::poll_fn(move |cx| {
            let mut state = locked(&queue.0);
            if let Some(item) = state.items.pop_front() {
                Poll::Ready(item)
            } else {
                state.wakers.push(cx.waker().clone());
                Poll::Pending
            }
        })
    }
}
