//! `bardo-agent`: the host of the outside coding agents the person listed in `agents.toml`
//! (Claude Code through its ACP adapter, Gemini CLI, any ACP agent), on the session bus.
//!
//! It is the ACP client. It serves two interfaces for the assistant in the shell
//! (`agent-acp-dbus` has the caller's side): `org.bardo.Agent1`, which lists the installed agents
//! and opens a session on one, and `org.bardo.AgentSession1`, one conversation (prompt, cancel,
//! answer a permission request, close; updates and permission requests arrive as signals, each
//! the protocol's own JSON). Each session is one agent process, started by `agent-launch` under
//! the sandbox, driven by `agent-acp-host`.
//!
//! It also plays the pseudo-app `org.bardo.AcpAgent` for the router: every call an agent asks of
//! the host (a file, a command) is made as a router call and performed only after the router
//! allowed it. The person is asked the way every call is: the router's sheet, through actiond's
//! confirmer (the shell's). Standing grants live in the actions service's store, listed and
//! revoked in Settings, not here.
//!
//! Off unless `agent.acp.agents` is on in the settings file; the programs come from
//! `agents.toml` under the configuration directory. The program takes no arguments and reads no
//! environment below [`run`].
//!
//! Two small programs ship beside it, which the host starts from its own directory: the exec
//! stage every agent starts behind (`bardo-agent-net-enter`) and the forwarder an agent that is
//! limited to some network starts behind (`bardo-agent-net-forward`).

mod callers;
mod fault;
mod host;
mod places;
mod provider;
mod service;

use fault::HostError;
use places::Places;
use std::process::ExitCode;

/// Serves the host until the bus connection closes.
///
/// `argv` is the command line after the program's name (there are no arguments), `env` the
/// environment `main` hands in. Exit code 2
/// for a bad command line, a setting that is off or a configuration that is wrong; 1 for
/// anything else.
pub async fn run(
    argv: impl IntoIterator<Item = String>,
    env: impl Fn(&str) -> Option<String> + Send + Sync + 'static,
) -> ExitCode {
    action_log::init("bardo-agent");
    let ended = serve(argv, env).await;
    match ended {
        Ok(()) => ExitCode::SUCCESS,
        Err(fault) => {
            let mut words = fault.to_string();
            let mut cause = std::error::Error::source(&fault);
            while let Some(next) = cause {
                words.push_str(": ");
                words.push_str(&next.to_string());
                cause = next.source();
            }
            eprintln!("bardo-agent: {words}");
            match fault {
                HostError::Usage
                | HostError::Off
                | HostError::NoAgentsFile(_)
                | HostError::Agents(_) => ExitCode::from(2),
                _ => ExitCode::FAILURE,
            }
        }
    }
}

async fn serve(
    argv: impl IntoIterator<Item = String>,
    env: impl Fn(&str) -> Option<String> + Send + Sync + 'static,
) -> Result<(), HostError> {
    if argv.into_iter().next().is_some() {
        return Err(HostError::Usage);
    }
    let places = Places::read(env);
    let bus = dbus_kit::connect::session_from_env(&|name: &str| places.var(name)).await?;
    let host = host::Host::start(bus.clone(), &places).await?;
    service::serve(host, &bus).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn an_argument_is_a_bad_command_line() {
        let ended = serve(vec!["--serve".to_owned()], |_: &str| None).await;
        assert!(matches!(ended, Err(HostError::Usage)), "{ended:?}");
    }

    #[tokio::test]
    async fn without_a_session_bus_it_stops_with_the_bus_as_the_cause() {
        // A bus that is not there: nothing of the real session is reached.
        let env = |name: &str| {
            (name == "DBUS_SESSION_BUS_ADDRESS")
                .then(|| "unix:path=/nonexistent/bardo-agent-test-bus".to_owned())
        };
        let ended = serve(Vec::new(), env).await;
        assert!(matches!(ended, Err(HostError::Bus(_))), "{ended:?}");
    }
}
