//! The seam between the host of an external agent and the router.
//!
//! Every call the agent asks of its host (a file read or write, a command) is made through it as
//! an ordinary router call of the `org.bardo.AcpAgent` pseudo-app (`call`), and the host performs
//! it only after the router has allowed it. The host decides nothing: not whether to ask the
//! person, not whether a grant stands in, not whether the breaker is tripped.
//!
//! What the host does before a call is form it: a path is confined to the session's directory
//! (links and secrets included) before the call exists, because a path outside is not a call
//! the router should be asked to weigh.

use crate::call::AgentCall;
use action_core::{CallRefusal, Outcome};
use action_manifest::ValidManifest;

/// How the router ruled on a call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ruled {
    /// It went ahead, and this is what the host performed (a read's text, a terminal's name).
    Done(Box<Outcome>),
    /// It did not.
    Refused(CallRefusal),
    /// The router could not be asked or did not answer: nothing was done.
    Lost,
}

/// The router, as the host of an external agent sees it. `Clone` because the host and the tool
/// edge each hold one.
///
/// **Cancel safety.** The host may drop the future of `call` and ask again with the same `n`
/// (the call's number in this connection); an implementation must then go on waiting for the
/// one call and make no second one, or the person would see two sheets and the command would run
/// twice.
pub trait Court: Send + Clone + 'static {
    /// Makes one call as the router rules.
    fn call(&mut self, n: u64, call: &AgentCall) -> impl Future<Output = Ruled> + Send;

    /// The registry's manifests, for the tools the agent's edge offers.
    fn registry(&mut self) -> impl Future<Output = Option<Vec<ValidManifest>>> + Send;
}
