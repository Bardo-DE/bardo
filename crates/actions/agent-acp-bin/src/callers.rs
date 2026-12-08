//! `agent-acp-callers.toml`: who may call this process, and who it takes to be the router.
//!
//! The shipped file is `dist/agent-acp-callers.toml`. It names actiond's unit (the only process
//! that may ask or answer for the router, and the only one the performer of the agent's calls
//! answers), the shell (the only process that may open a session and talk in it) and the Settings
//! app (which may list the agents, as the shell may). The system's copy under `/etc/bardo` and the
//! person's under their configuration directory are laid over each other (`action_dbus::callers::read_table`), and only the
//! system's can give a fixed role.

use action_dbus::callers::{CallerFileError, CallerTable, read_table};

/// The file name in both directories.
pub const FILE: &str = "agent-acp-callers.toml";

/// The table of this machine: `/etc/bardo/agent-acp-callers.toml` with the person's file over it.
///
/// # Errors
///
/// [`CallerFileError`] when the system's or the person's callers file cannot be read or does not
/// parse.
pub fn read(env: &impl Fn(&str) -> Option<String>) -> Result<CallerTable, CallerFileError> {
    read_table(FILE, env)
}
