//! The launcher's search.
//!
//! Providers run off the UI thread, batches merge into one ranked list, stale generations are
//! dropped, and every activation is counted in `$XDG_STATE_HOME/bardo/shell/frecency.json`.
//!
//! Each [`SearchCommand::Query`] begins a generation (`Cancel::begin`, so every older query
//! reads as cancelled) and runs every provider on its own blocking task; their batches merge
//! through `step` as they arrive and the merged rows are published in the command
//! menu's groups (`arrange`: Top hit, then one run per provider in Tab order; with nothing
//! typed, the System rows then Recent). Batches of an older generation are dropped however
//! late they arrive.

mod effect;
mod frecency_file;
mod history;
mod registry;
mod run;
mod sink;
#[cfg(test)]
mod tests;

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use effect::Outlets;
use history::{History, Persist};
use shell_launcher::Provider;
use shell_model::apps::AppIndex;
use shell_model::assistant::{Assistant, AssistantCommand};
use shell_model::clipboard::Clipboard;
use shell_model::results::LauncherPolicy;
use shell_model::seed::Store;
use shell_model::session::Session;
use shell_model::windows::{WindowModel, WlCommand};
use tokio::sync::watch;

use shell_model::results::ResultsService;
use shell_model::service::Control;
use shell_model::service::ServiceIo;
use shell_services::env::Env;
use shell_services::error::ServiceError;
use shell_services::first_run::store_of;
use shell_services::service::Run;

pub use frecency_file::{FILE_NAME as FRECENCY_FILE, load_frecency, save_frecency};

/// What the search runs over.
#[derive(Clone)]
pub enum Sources {
    /// The daemon's providers, reading and sending to these services; the apps, files and emoji
    /// providers rank with the same history the runner records choices into.
    Services(ResultsLinks),
    /// These providers alone, ranking with their own frecency handles (a benchmark).
    Providers(Vec<Arc<dyn Provider>>),
}

impl fmt::Debug for Sources {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Sources::Services(links) => f.debug_tuple("Services").field(links).finish(),
            Sources::Providers(providers) => {
                f.debug_tuple("Providers").field(&providers.len()).finish()
            }
        }
    }
}

/// The services the daemon's search reads and sends to.
///
/// The ones its providers query, and the ones a chosen row's activation goes to (windows are
/// focused and closed through `wl`; the launcher surface starts apps itself, with an activation
/// token).
#[derive(Debug, Clone)]
pub struct ResultsLinks {
    pub apps: watch::Receiver<AppIndex>,
    pub windows: watch::Receiver<WindowModel>,
    pub clipboard: watch::Receiver<Clipboard>,
    /// The assistant's state, which the things provider reads, and where its two lookups go.
    pub assistant: watch::Receiver<Assistant>,
    pub assistant_control: Control<AssistantCommand>,
    /// What logind offers, which the system rows list (the session service's state).
    pub session: watch::Receiver<Session>,
    pub wl: Control<WlCommand>,
}

/// What runs [`ResultsService`].
///
/// `spawn::<ResultsRun>` starts it and hands back the service's handle. It is a runner of its own
/// because the service's marker lives in `shell-model` and [`Run`] in `shell-services`.
#[derive(Debug)]
pub struct ResultsRun;

impl Run for ResultsRun {
    type Kind = ResultsService;
    type Deps = Sources;

    fn run(
        env: &Env,
        deps: Sources,
        io: ServiceIo<ResultsService>,
    ) -> impl Future<Output = Result<(), ServiceError>> + Send + 'static {
        let dir = env.dirs.shell_state();
        let history = History::new(load_frecency(&dir));
        let installed = match &deps {
            Sources::Services(links) => Installed {
                first_run: (store_of(&dir.join(FRECENCY_FILE)) == Store::Missing)
                    .then(|| links.apps.clone()),
                renames: Some(links.apps.clone()),
            },
            Sources::Providers(_) => Installed::default(),
        };
        let (policy, policy_rx) = watch::channel(LauncherPolicy::default());
        let (providers, outlets) = match deps {
            Sources::Services(links) => (
                registry::providers(&links, env, &history, &policy_rx),
                Outlets { wl: Some(links.wl) },
            ),
            Sources::Providers(providers) => (providers, Outlets::default()),
        };
        async move {
            runner(
                providers,
                history,
                Some(dir),
                outlets,
                policy,
                installed,
                io,
            )
            .await;
            Ok(())
        }
    }
}

/// The installed apps, for the history's two ways of following them.
#[derive(Default)]
struct Installed {
    /// While a fresh account's history waits to start from them.
    first_run: Option<watch::Receiver<AppIndex>>,
    /// For the history to keep an app's uses when its id is renamed.
    renames: Option<watch::Receiver<AppIndex>>,
}

/// Run the search with `history`, saving it under `dir` when there is one.
async fn runner(
    providers: Vec<Arc<dyn Provider>>,
    history: History,
    dir: Option<PathBuf>,
    outlets: Outlets,
    policy: watch::Sender<LauncherPolicy>,
    installed: Installed,
    io: ServiceIo<ResultsService>,
) {
    let initial = history.read(Clone::clone);
    let persist = Persist::start(dir, initial);
    let (mut search, arrivals) =
        run::Search::new(providers, history, persist, outlets, policy, io.state);
    search.first_run = installed.first_run;
    search.installed = installed.renames.map(|mut apps| {
        // What is installed at the start is news too.
        apps.mark_changed();
        apps
    });
    run::run(search, io.commands, arrivals).await;
}
