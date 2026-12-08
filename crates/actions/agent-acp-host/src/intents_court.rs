//! `IntentsCourt`: the router as `Intents1`, over any `action-client` transport (the session bus
//! in the process, an in-process router in a test). The host's role is `acp_agent`: it performs
//! the agent's calls.
//!
//! A call runs as a task of its own that outlives a dropped `call` future, and asking again with
//! the same number waits for that one task: the session's pull is cancel-safe (see `Court`), and a
//! second router call would put a second sheet in front of the person.

use action_client::{Intents, Transport};
use action_core::CallRefusal;
use agent_acp_core::call::AgentCall;
use agent_acp_core::court::{Court, Ruled};
use permission_core::DenyCode;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};
use tokio::sync::Notify;

/// One call in flight, and where its answer lands.
#[derive(Debug, Default)]
struct Flight {
    done: Mutex<Option<Ruled>>,
    wake: Notify,
}

fn locked<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The router, as the host of an external agent calls it.
pub struct IntentsCourt<T: Transport + 'static> {
    intents: Arc<Intents<T>>,
    flights: Arc<Mutex<BTreeMap<u64, Arc<Flight>>>>,
}

impl<T: Transport + 'static> Clone for IntentsCourt<T> {
    fn clone(&self) -> Self {
        Self {
            intents: Arc::clone(&self.intents),
            flights: Arc::clone(&self.flights),
        }
    }
}

impl<T: Transport + 'static> std::fmt::Debug for IntentsCourt<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("IntentsCourt")
    }
}

impl<T: Transport + 'static> IntentsCourt<T> {
    /// Calls the router through `transport`.
    pub fn over(transport: T) -> Self {
        Self {
            intents: Arc::new(Intents::over(transport)),
            flights: Arc::default(),
        }
    }

    /// The flight numbered `n`, started with `request` if there is none yet.
    fn flight(&self, n: u64, call: &AgentCall) -> Arc<Flight> {
        let mut flights = locked(&self.flights);
        if let Some(flight) = flights.get(&n) {
            return Arc::clone(flight);
        }
        let flight = Arc::new(Flight::default());
        flights.insert(n, Arc::clone(&flight));
        let request = call.request();
        let (intents, landing) = (Arc::clone(&self.intents), Arc::clone(&flight));
        tokio::spawn(async move {
            let ruled = match request {
                // A name or path the router's grammar refuses is not a call it was asked.
                None => Ruled::Refused(CallRefusal::Denied(DenyCode::NotAllowed)),
                Some(request) => match intents.perform(request, None).await {
                    Ok(Ok(outcome)) => Ruled::Done(Box::new(outcome)),
                    Ok(Err(why)) => Ruled::Refused(why),
                    Err(error) => {
                        tracing::debug!(%error, "the router could not be asked");
                        Ruled::Lost
                    }
                },
            };
            *locked(&landing.done) = Some(ruled);
            landing.wake.notify_one();
        });
        flight
    }
}

impl<T: Transport + 'static> Court for IntentsCourt<T> {
    async fn call(&mut self, n: u64, call: &AgentCall) -> Ruled {
        let flight = self.flight(n, call);
        loop {
            if let Some(ruled) = locked(&flight.done).take() {
                locked(&self.flights).remove(&n);
                return ruled;
            }
            flight.wake.notified().await;
        }
    }

    async fn registry(&mut self) -> Option<Vec<action_manifest::ValidManifest>> {
        self.intents.manifests().await.ok()
    }
}
