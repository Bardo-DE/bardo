//! Why `bardo-agent` stopped.

/// Why the host could not start or went on no longer. The words are the ones the program prints,
/// after `bardo-agent: `, followed by the causes.
#[derive(Debug, thiserror::Error)]
pub enum HostError {
    /// The command line has an argument; the program takes none.
    #[error("takes no arguments")]
    Usage,
    /// The settings do not let an agent run.
    #[error("agent.acp.agents is off: no agent program starts")]
    Off,
    /// `agents.toml` is not under the configuration directory.
    #[error("no agents.toml under the configuration directory")]
    NoAgentsFile(#[source] std::io::Error),
    /// `agents.toml` is not a configuration.
    #[error("agents.toml cannot be used")]
    Agents(#[source] agent_launch::ConfigError),
    /// No sandbox: no agent is started unconfined.
    #[error("no sandbox (bubblewrap) here: no agent is started unconfined")]
    NoSandbox(#[source] sandbox_core::CannotSandboxError),
    /// The network forwarder is not beside this program.
    #[error("cannot find bardo-agent-net-forward beside this program")]
    NoForwarder,
    /// The runtime directory is not named.
    #[error("no XDG_RUNTIME_DIR")]
    NoRuntimeDir,
    /// The session bus did not answer.
    #[error("the session bus")]
    Bus(#[from] zbus::Error),
    /// The bus name is taken or refused.
    #[error("the bus name")]
    Name(#[from] dbus_kit::name::ClaimError),
    /// The accounts service did not answer.
    #[error("the accounts service")]
    Accounts(#[from] agent_launch::AccountError),
    /// `agent-acp-callers.toml` exists and cannot be used.
    #[error("agent-acp-callers.toml cannot be used")]
    Callers(#[source] action_dbus::callers::CallerFileError),
    /// The agents' own actions (the files and the commands) could not be offered to the router.
    #[error("the agent's actions cannot be served")]
    Provider(#[from] action_provider::ServeError),
    /// The manifest of those actions does not parse.
    #[error("the manifest of the agent's actions")]
    Manifest(#[from] action_manifest::ManifestFileError),
    /// The agent host has no app name.
    #[error("no app name for the agent host")]
    NoAppName,
}
