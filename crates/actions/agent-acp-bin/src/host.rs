//! What every session shares: the sandbox, the launcher on the accounts service, the performer
//! the router's `Perform` for the pseudo-app reaches, and the pseudo-app itself served on the
//! bus under its name `org.bardo.AcpAgent`. A session is made from it ([`Host::session`]), one
//! agent process each, and every session is held to the same rules.

use crate::callers;
use crate::fault::HostError;
use crate::places::Places;
use crate::provider::{PerformerProvider, Quiet};
use action_client::DbusTransport;
use action_dbus::BusConnection;
use action_dbus::callers::{Identity, SETTINGS, SHELL, require};
use action_manifest::ValidManifest;
use action_provider::serve_on_with;
use agent_acp_core::command_deadline::CommandDeadline;
use agent_acp_host::{AcpSession, IntentsCourt, OsFiles, Parts, Performer, Seams, ToolsOffer};
use agent_launch::dbus::DbusAccounts;
use agent_launch::{AgentSpawn, AgentsFile, BwrapProcs, ChildProc, Registry, Supervisor};
use base_path::AbsPath;
use permission_core::ProgramName;
use provenance::SessionId;
use sandbox::{BwrapSandbox, Detected};
use sandbox_core::NetworkMode;
use std::path::PathBuf;
use std::sync::Arc;

const MANIFEST: &str = include_str!("../../manifests/org.bardo.AcpAgent.toml");

/// The seams every session of this host is built from.
pub(crate) struct Hosting;

impl Seams for Hosting {
    type Spawn = AgentSpawn<DbusAccounts, BwrapProcs>;
    type Files = OsFiles;
    type Court = IntentsCourt<DbusTransport>;
    type Sandbox = Detected;
}

/// One session on an agent.
pub(crate) type Session = AcpSession<Hosting>;

/// The program `name` in the directory of this one (it may not be built).
fn sibling(name: &str) -> Option<AbsPath> {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|d| d.join(name)))
        .and_then(|p| p.to_str().and_then(|t| AbsPath::parse(t).ok()))
}

/// The programs that may start, the sandbox they start in and the performer they share.
pub(crate) struct Host {
    bus: BusConnection,
    file: Arc<AgentsFile>,
    accounts: Arc<DbusAccounts>,
    sandbox: BwrapSandbox,
    forwarder: AbsPath,
    enter: Option<AbsPath>,
    run_dir: PathBuf,
    registry: Registry<ChildProc>,
    tools: Option<ToolsOffer>,
    performer: Performer<OsFiles, Detected>,
    /// Who the callers table says is calling the host's objects.
    callers: Arc<Identity>,
}

impl Host {
    /// Reads the settings and `agents.toml`, finds the sandbox, registers the programs with the
    /// accounts service and serves the pseudo-app on `bus`.
    ///
    /// # Errors
    ///
    /// [`HostError`] when agents are switched off, a file is wrong, there is no sandbox, or the bus or
    /// the accounts service does not answer.
    pub(crate) async fn start(bus: BusConnection, places: &Places) -> Result<Self, HostError> {
        if !places.agent_settings().agents {
            return Err(HostError::Off);
        }
        let text = std::fs::read_to_string(places.config_dir().join("actions/agents.toml"))
            .map_err(HostError::NoAgentsFile)?;
        let agents = places.agents_dir();
        let file = Arc::new(AgentsFile::parse_in(&text, Some(&agents)).map_err(HostError::Agents)?);
        let sandbox = match Detected::probe(places.path()) {
            Detected::Bwrap(sandbox) => sandbox,
            Detected::Missing(why) => return Err(HostError::NoSandbox(why)),
        };
        let forwarder = sibling("bardo-agent-net-forward").ok_or(HostError::NoForwarder)?;
        // Without the exec stage the agent is held by the sandbox alone: say so, never hide it.
        let enter =
            sibling("bardo-agent-net-enter").filter(|p| std::path::Path::new(p.as_str()).exists());
        if enter.is_none() {
            tracing::warn!(
                "no bardo-agent-net-enter beside this program: the kernel does not limit the agent's files or network"
            );
        }
        let run_dir = places
            .runtime_dir()
            .ok_or(HostError::NoRuntimeDir)?
            .to_path_buf();
        // The desktop's actions go to the agent as an MCP server it starts itself: the
        // `bardo-actions-mcp` program beside this one, as the bridge to this host. Whether a
        // program is offered it (an entry can switch it off) is decided per session.
        let tools = sibling("bardo-actions-mcp")
            .filter(|bridge| std::path::Path::new(bridge.as_str()).exists())
            .map(|bridge| ToolsOffer {
                run_dir: run_dir.clone(),
                bridge,
            });
        if tools.is_none() {
            tracing::warn!(
                "no agent is offered the desktop's actions: no bardo-actions-mcp beside this program"
            );
        }
        let table = callers::read(&|name: &str| places.var(name)).map_err(HostError::Callers)?;
        let callers = Arc::new(Identity::on_system(bus.clone(), table));
        let accounts = Arc::new(DbusAccounts::connect(&bus).await?);
        let registry: Registry<ChildProc> = Registry::default();
        let supervisor = Supervisor::new(
            Arc::clone(&accounts),
            Arc::clone(&file),
            registry.clone(),
            places.login_runner(),
        );
        supervisor.register().await?;
        tokio::spawn(async move { supervisor.run().await });

        // The agent process's own network counts for the commands it runs: the performer is
        // shared, so it assumes the widest network any listed program has.
        let widest = file
            .programs()
            .iter()
            .filter_map(|program| file.by_program(program))
            .map(|entry| entry.network)
            .find(|mode| !matches!(mode, NetworkMode::None))
            .unwrap_or(NetworkMode::None);
        let performer = Performer::new(OsFiles, Detected::Bwrap(sandbox.clone()))
            .with_agent_network(widest)
            .with_command_deadline(CommandDeadline::DEFAULT);
        let manifest: ValidManifest = action_manifest::parse(MANIFEST)?;
        let quiet = Quiet(permission_core::acp_agent_app().ok_or(HostError::NoAppName)?);
        // The pseudo-app's provider answers the process the table names as actiond.
        serve_on_with(
            &bus,
            PerformerProvider::new(manifest, performer.clone()),
            quiet,
            Arc::clone(&callers),
        )
        .await?;
        Ok(Self {
            bus,
            file,
            accounts,
            sandbox,
            forwarder,
            enter,
            run_dir,
            registry,
            tools,
            performer,
            callers,
        })
    }

    /// Whether the connection that sent a call is the shell: the only caller that may open a
    /// session and talk in it.
    ///
    /// # Errors
    ///
    /// `AccessDenied` when it is not.
    pub(crate) async fn require_shell(&self, sender: Option<&str>) -> zbus::fdo::Result<()> {
        require(&*self.callers, sender, &[SHELL]).await?;
        Ok(())
    }

    /// Whether the connection that sent a call is the shell or the Settings app: the callers that
    /// may list the installed agents.
    ///
    /// # Errors
    ///
    /// `AccessDenied` when it is neither.
    pub(crate) async fn require_agent_list_reader(
        &self,
        sender: Option<&str>,
    ) -> zbus::fdo::Result<()> {
        require(&*self.callers, sender, &[SHELL, SETTINGS]).await?;
        Ok(())
    }

    /// The listed programs as `(id, name the person reads)`.
    pub(crate) fn agents(&self) -> Vec<(String, String)> {
        self.file
            .programs()
            .iter()
            .filter_map(|program| self.file.by_program(program))
            .map(|entry| {
                let id = entry.name.as_str().to_owned();
                let shown = entry.label.clone().unwrap_or_else(|| id.clone());
                (id, shown)
            })
            .collect()
    }

    /// A session on `program`, not yet started and named `n` for the launcher, or none when
    /// `agents.toml` does not list it.
    pub(crate) fn session(&self, program: &ProgramName, n: u64) -> Option<Session> {
        let entry = self.file.get(program)?;
        let name = SessionId::parse(&format!("s-{n}")).ok()?;
        let spawn = AgentSpawn::new(
            Arc::clone(&self.file),
            Arc::clone(&self.accounts),
            BwrapProcs::new(self.sandbox.clone(), self.run_dir.clone()),
            self.run_dir.clone(),
            self.forwarder.clone(),
            self.registry.clone(),
        );
        let spawn = match &self.enter {
            Some(enter) => spawn.with_landlock(enter.clone()),
            None => spawn,
        };
        // Each session numbers its calls from one, so each has a court of its own.
        let court = IntentsCourt::over(DbusTransport::new(self.bus.clone()));
        let tools = entry.tools.then(|| self.tools.clone()).flatten();
        Some(AcpSession::new(Parts {
            program: program.clone(),
            session: name,
            spawn,
            performer: self.performer.clone(),
            court,
            tools,
        }))
    }
}
