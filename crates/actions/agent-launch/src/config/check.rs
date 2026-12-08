//! Reading one `[[agent]]` table into an [`Entry`]: every field checked, and the route that
//! decides what the entry must say.

use super::{ConfigError, Entry, Raw, Route};
use crate::reach::Reach;
use agent_acp_host::{ModelId, SignIn};
use agent_registry::dirs::AgentsDir;
use base_path::AbsPath;
use permission_core::ProgramName;
use sandbox_core::NetworkMode;

use account_capability::{AgentProgram, EnvName};
use account_core::DataClass;

/// The longest label, in characters.
const LABEL_MAX: usize = 64;

fn label(program: &str, text: Option<String>) -> Result<Option<String>, ConfigError> {
    let Some(text) = text else { return Ok(None) };
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(bad(program, "a label may not be empty"));
    }
    if trimmed.chars().count() > LABEL_MAX {
        return Err(bad(program, "a label is at most 64 characters"));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(bad(
            program,
            "a label holds no control character or newline",
        ));
    }
    Ok(Some(trimmed.to_owned()))
}

fn bad(program: &str, why: &str) -> ConfigError {
    ConfigError::Entry {
        program: program.to_owned(),
        why: why.to_owned(),
    }
}

/// [`bad`] for a value that failed to parse: `why`, then what the parser said.
fn bad_value(program: &str, why: &str, cause: &impl std::fmt::Display) -> ConfigError {
    bad(program, &format!("{why}: {cause}"))
}

fn abs(program: &str, text: &str) -> Result<AbsPath, ConfigError> {
    let path =
        AbsPath::parse(text).map_err(|e| bad_value(program, "a path must be absolute", &e))?;
    if path.is_root() {
        Err(bad(program, "a path must not be /"))
    } else {
        Ok(path)
    }
}

fn env(program: &str, name: Option<&String>) -> Result<Option<EnvName>, ConfigError> {
    name.map(|n| {
        EnvName::parse(n).map_err(|e| bad_value(program, "not an environment variable name", &e))
    })
    .transpose()
}

/// Variables the person's `set` table may not touch: the dynamic linker, the search path, and
/// anything that runs code before the program does, and the desktop's own `BARDO_` variables.
fn forbidden(name: &str) -> bool {
    name.starts_with("LD_")
        || matches!(
            name,
            "PATH" | "HOME" | "BASH_ENV" | "ENV" | "IFS" | "PYTHONSTARTUP"
        )
        || name.starts_with("BARDO_")
}

/// What starts the program and what it may see, from `command` or from the registry.
struct Source {
    command: AbsPath,
    args: Vec<String>,
    reads: Vec<AbsPath>,
    state: Vec<AbsPath>,
    home: Option<AbsPath>,
    set: Vec<(String, String)>,
}

fn source(at: &str, raw: &Raw, dir: Option<&AgentsDir>) -> Result<Source, ConfigError> {
    let paths = |list: &[String]| -> Result<Vec<AbsPath>, ConfigError> {
        list.iter().map(|p| abs(at, p)).collect()
    };
    let args = raw.args.clone();
    let set = raw.set.clone().into_iter().collect::<Vec<_>>();
    match (&raw.command, &raw.registry, &raw.version) {
        (Some(command), None, None) => Ok(Source {
            command: abs(at, command)?,
            args,
            reads: paths(&raw.reads)?,
            state: paths(&raw.state)?,
            home: raw.home.as_deref().map(|p| abs(at, p)).transpose()?,
            set,
        }),
        (None, Some(_), Some(_)) if !raw.state.is_empty() || raw.home.is_some() => Err(bad(
            at,
            "a registry agent has a home of its own: no state or home",
        )),
        (None, Some(id), Some(version)) => {
            let dir = dir.ok_or_else(|| bad(at, "a registry agent needs the agents directory"))?;
            let launch =
                crate::registry::launch(dir, id, version).map_err(|why| ConfigError::Registry {
                    program: at.to_owned(),
                    why,
                })?;
            let path = |p: &std::path::Path| {
                p.to_str()
                    .ok_or_else(|| bad(at, "the agents directory is not UTF-8"))
                    .and_then(|t| abs(at, t))
            };
            let home = path(&launch.home)?;
            let reads = [path(&launch.files)?]
                .into_iter()
                .chain(paths(&raw.reads)?)
                .collect();
            Ok(Source {
                command: path(&launch.command)?,
                args: launch.args.into_iter().chain(args).collect(),
                reads,
                state: vec![home.clone()],
                home: Some(home),
                set: launch.env.into_iter().chain(set).collect(),
            })
        }
        (None, Some(_), None) => Err(bad(at, "a registry agent needs a pinned version")),
        _ => Err(bad(
            at,
            "name either command, or registry with version (not both)",
        )),
    }
}

/// The plain variables an entry sets: none may be a key, a reserved name or hold a control
/// character.
fn plain_variables(
    at: &str,
    set: &[(String, String)],
    key_env: Option<&EnvName>,
) -> Result<Vec<(EnvName, String)>, ConfigError> {
    set.iter()
        .map(|(k, v)| {
            let name = EnvName::parse(k)
                .map_err(|e| bad_value(at, "not an environment variable name", &e))?;
            let fine = !forbidden(k) && Some(&name) != key_env && !v.chars().any(char::is_control);
            if fine {
                Ok((name, v.clone()))
            } else {
                Err(bad(
                    at,
                    "a `set` variable may not be a key, PATH, HOME or a loader switch",
                ))
            }
        })
        .collect()
}

/// What the route requires of the network mode, and what network makes sense for it.
fn check_network(at: &str, route: Route, network: NetworkMode) -> Result<(), ConfigError> {
    match (route, network) {
        (_, NetworkMode::EndpointOnly) => Err(bad(at, "network is none, allowlist or host")),
        (Route::Handoff, NetworkMode::None) => Err(bad(
            at,
            "a handed-off key is for a program that reaches its provider: network allowlist or host",
        )),
        _ => Ok(()),
    }
}

/// What the route requires an entry to name.
fn check_route_needs(at: &str, route: Route, raw: &Raw) -> Result<(), ConfigError> {
    if route == Route::Handoff && raw.key_env.is_none() {
        return Err(bad(at, "the handoff route needs key_env"));
    }
    Ok(())
}

pub(super) fn check(raw: Raw, dir: Option<&AgentsDir>) -> Result<Entry, ConfigError> {
    let at = raw.program.clone();
    let name =
        ProgramName::parse(&raw.program).map_err(|e| bad_value(&at, "not a program name", &e))?;
    let program = AgentProgram::parse(&raw.program).map_err(|e| {
        bad_value(
            &at,
            "a program is lower-case letters, digits and - (the accounts service's grammar)",
            &e,
        )
    })?;
    let claude_code = match raw.profile.as_deref() {
        None => false,
        Some("claude-code") => true,
        Some(_) => return Err(bad(&at, "profile is claude-code")),
    };
    let src = source(&at, &raw, dir)?;
    let route = raw
        .route
        .or_else(|| raw.registry.as_ref().map(|_| Route::Login))
        .ok_or_else(|| bad(&at, "route is required"))?;
    if src.args.iter().any(|a| a.contains('\0')) {
        return Err(bad(&at, "an argument holds a NUL"));
    }
    let label = label(&at, raw.label.clone())?;
    let key_env = env(&at, raw.key_env.as_ref())?;
    let set = plain_variables(&at, &src.set, key_env.as_ref())?;
    check_network(&at, route, raw.network)?;
    let reach = match raw.network {
        NetworkMode::Allowlist => Some(Reach::new(&at, &raw.allow, &raw.deny, &raw.ports)?),
        _ if raw.allow.is_empty() && raw.deny.is_empty() && raw.ports.is_empty() => None,
        _ => return Err(bad(&at, "allow, deny and ports go with network allowlist")),
    };
    check_route_needs(&at, route, &raw)?;
    Ok(Entry {
        name,
        program,
        command: src.command,
        args: src.args,
        route,
        network: raw.network,
        reach,
        key_env,
        class: raw.class.unwrap_or(DataClass::Files),
        reads: src.reads,
        state: src.state,
        home: src.home,
        set,
        login: raw.login,
        logout: raw.logout,
        tools: raw.tools,
        label,
        claude_code,
        sign_in: raw
            .sign_in
            .as_deref()
            .map(SignIn::parse)
            .transpose()
            .map_err(|e| bad_value(&at, "sign_in is 1 to 64 letters, digits, - _ or .", &e))?,
        model: raw
            .model
            .as_deref()
            .map(ModelId::parse)
            .transpose()
            .map_err(|e| bad_value(&at, "a model id has no spaces or control characters", &e))?,
        registry: raw.registry.clone(),
    })
}
