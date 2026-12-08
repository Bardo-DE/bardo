//! bardo-shell's seat at the assistant.
//!
//! The double tap and the summon that decide where the prompt opens, the conversation with the
//! agent the person chose (the agent host, `org.bardo.Agent1`, over the session bus), the things
//! apps index (`org.bardo.Intents1.Search`) and the actions the person picks (`Intents1.Perform`).
//!
//! What is said to actiond goes out on the connection the intents service holds as
//! `org.bardo.Shell` (`seat`): actiond names a caller's role from the names its connection owns,
//! so a search from any other connection would not be the launcher's. Without the seat the
//! machines and the conversation still run and every lookup is `Failed`.
//!
//! The machine's effects that the daemon carries out (open, switch or close the launcher) leave
//! on [`AssistantLinks::summons`].

mod backend;

use tokio::sync::mpsc;

use shell_model::assistant::{AssistantService, SummonOut};

use crate::env::Env;
use crate::error::ServiceError;
use crate::seat::SeatView;
use crate::service::Run;
use shell_model::service::ServiceIo;

/// What the service needs from the daemon: the seat to speak on, and where a summon's launcher
/// effects go.
#[derive(Debug, Clone)]
pub struct AssistantLinks {
    /// The shell's connection at actiond.
    pub seat: SeatView,
    /// The launcher effects of a summon (`OpenLauncher`, `SwitchLauncher`, `CloseLauncher`).
    pub summons: mpsc::UnboundedSender<SummonOut>,
}

impl Run for AssistantService {
    type Kind = Self;
    type Deps = AssistantLinks;

    fn run(
        env: &Env,
        deps: AssistantLinks,
        io: ServiceIo<Self>,
    ) -> impl Future<Output = Result<(), ServiceError>> + Send + 'static {
        let reach = backend::Reach::of(env);
        async move {
            backend::run(reach, deps, io).await;
            Ok(())
        }
    }
}
