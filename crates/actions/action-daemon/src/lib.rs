//! actiond's library: everything the daemon is made of except `main`, so each part is tested
//! without a bus. The router is pure (`action-router`); this crate gives it its seams.
//!
//! - `ActiondConfig`: which bus names play which role.
//! - `builtin_manifests`: the declarations actiond makes itself (the outside agent host's).
//! - `JournalSink`: the event sink of the router, one `tracing` event per record.
//! - `DbusLink`, `SheetConfirmer`, `FileGrants`: the system implementations of the other seams.
//! - `SystemSeams`: all of them behind `action_router::Seams`.
//! - `LiveReach`, `follow_reach`: which actions a provider says are on now (`IntentReach1`).
//! - `serve`, `serve_on`: the bus (`bus`: one handler per `Intents1` interface); `Peers`: who is on
//!   the other end of a connection; `end_terminals_at_logout`: logind; `start` and `run`: the daemon.

mod acp_gate;
mod audit;
mod builtin;
mod bus;
pub mod callers;
mod config;
mod daemon;
mod defaults;
mod floor;
mod grants;
mod index_files;
mod link;
mod logout;
mod manifests;
mod peer;
mod policies;
mod policies_watch;
mod reach;
mod search_files;
mod serve;
mod settings_watch;
mod sheet;
mod shipped;
mod signals;
mod space_watch;
mod system;

pub use account_callers::ProcRoot;
pub use acp_gate::AcpGate;
pub use audit::JournalSink;
pub use builtin::{builtin_manifests, is_builtin};
pub use config::{ActiondConfig, ConfigError};
pub use daemon::{
    DaemonError, HarnessSeams, Running, Setup, SystemFiles, data_dirs, run, run_with, start,
};
pub use defaults::{DEFAULT_GRANTS_FILE, default_grants_file, revoking};
pub use floor::{FLOOR_FILE, FloorError, read_floor};
pub use grants::FileGrants;
pub use index_files::{IndexFileError, IndexStore};
pub use link::DbusLink;
pub use logout::{Logouts, end_terminals_at_logout, watch_logind};
pub use manifests::{Loaded, intents_dir, load_manifests};
pub use peer::{PeerError, Peers};
pub use policies::{
    ADMIN_DIR, LoadedPolicies, PolicyDirs, PresetOrigin, load_policies, read_sources,
};
pub use policies_watch::{follow as follow_policies, reload as reload_policies};
pub use reach::{LiveReach, follow as follow_reach, parse_reach};
pub use search_files::{search_dir, ship_search_files};
pub use serve::{ServeError, serve, serve_on, serve_on_gated, serve_on_with};
pub use settings_watch::{apply, apply_next, watch_settings};
pub use sheet::SheetConfirmer;
pub use shipped::{ShippedEntries, ShippedError};
pub use signals::{Cadence, Changed, Marks, changes, emit, marks_of, pump, rescan, rescan_with};
pub use space_watch::SpaceKeeper;
pub use system::SystemSeams;
