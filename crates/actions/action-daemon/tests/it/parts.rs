//! actiond's parts without a bus: the configuration, the binary with no bus, and the packaged
//! units.

use account_core::AppName;
use action_core::AgentConfig;
use action_daemon::ActiondConfig;
use action_vocab::CallerRole;
use std::path::PathBuf;

fn fixture() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/actiond.toml");
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn the_fixture_parses_and_one_name_may_play_several_roles() {
    let config = ActiondConfig::parse(&fixture()).expect("a configuration");
    let shell = AppName::parse("org.bardo.Shell").expect("app");
    let roles = config.roles_of(&shell);
    assert_eq!(
        roles.into_iter().collect::<Vec<_>>(),
        [
            CallerRole::Launcher,
            CallerRole::Confirm,
            CallerRole::Control
        ]
    );
    let bardo_do = AppName::parse("org.bardo.Do").expect("app");
    assert_eq!(
        config.roles_of(&bardo_do).into_iter().collect::<Vec<_>>(),
        [CallerRole::Cli],
        "any process running bardo-do plays the cli role"
    );
    let temor = AppName::parse("org.bardo.Temor").expect("app");
    assert_eq!(
        config.roles_of(&temor).into_iter().collect::<Vec<_>>(),
        [CallerRole::Cli]
    );
    let plain = AppName::parse("org.bardo.Mail").expect("app");
    assert!(
        config.roles_of(&plain).is_empty(),
        "an unlisted name is a plain app"
    );
    assert_eq!(config.agent, AgentConfig::default());
}

#[test]
fn the_binary_with_no_bus_to_serve_on_says_so_and_exits_one() {
    let exe = env!("CARGO_BIN_EXE_bardo-actiond");
    let dir = tempfile::tempdir().expect("scratch");
    let nowhere = format!("unix:path={}", dir.path().join("none.sock").display());
    let output = std::process::Command::new(exe)
        .env_clear()
        .env("HOME", dir.path())
        .env("XDG_DATA_HOME", dir.path())
        .env("XDG_CONFIG_HOME", dir.path())
        .env(
            action_daemon::callers::SYSTEM_CALLERS_VAR,
            crate::support::system::scratch(dir.path()).callers,
        )
        .env("DBUS_SESSION_BUS_ADDRESS", nowhere)
        .output()
        .expect("runs");
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).starts_with("actiond: "));
}

#[test]
fn every_unit_carries_the_sandbox_lines_and_every_activation_file_names_a_unit() {
    let dist = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../dist");
    let mut units = Vec::new();
    for entry in std::fs::read_dir(&dist).expect("dist") {
        let path = entry.expect("entry").path();
        if path.extension().is_some_and(|e| e == "service") {
            units.push(path);
        }
    }
    assert!(units.len() >= 2, "bardo-actiond and bardo-actions-mcp");
    for path in &units {
        let text = std::fs::read_to_string(path).expect("unit");
        // The host of coding agents is the one named exception (owner 2026-10-17): the limits of
        // its unit pass to the agents it starts, which reach their own service over the network
        // and run a JIT (Node), and bubblewrap needs namespace syscalls. It carries every line that
        // breaks none of that, and the agent is confined by the sandbox the host starts it in.
        let host = path.file_name().is_some_and(|n| n == "bardo-agent.service");
        let lines: &[&str] = if host {
            &[
                "NoNewPrivileges=yes",
                "RestrictSUIDSGID=yes",
                "LockPersonality=yes",
                "RestrictRealtime=yes",
            ]
        } else {
            &[
                "RestrictAddressFamilies=AF_UNIX",
                "NoNewPrivileges=yes",
                "MemoryDenyWriteExecute=yes",
                "SystemCallFilter=@system-service",
                "CapabilityBoundingSet=",
            ]
        };
        for line in lines.iter().copied() {
            assert!(
                text.lines().any(|l| l == line),
                "{} lacks {line}",
                path.display()
            );
        }
        // The settings that need a mount namespace are a drop-in, which the installer leaves out on
        // a system that refuses one for user units.
        let dropin = std::fs::read_to_string(format!("{}.d/sandbox.conf", path.display()))
            .expect("sandbox drop-in");
        let dropin_lines: &[&str] = if host {
            &["ProtectSystem=full", "PrivateTmp=yes", "PrivateDevices=yes"]
        } else {
            &["PrivateNetwork=yes", "ProtectSystem=strict"]
        };
        for line in dropin_lines.iter().copied() {
            assert!(
                dropin.lines().any(|l| l == line),
                "{}.d/sandbox.conf lacks {line}",
                path.display()
            );
        }
    }
    for entry in std::fs::read_dir(dist.join("dbus")).expect("dbus") {
        let path = entry.expect("entry").path();
        let text = std::fs::read_to_string(&path).expect("activation file");
        let unit = text
            .lines()
            .find_map(|l| l.strip_prefix("SystemdService="))
            .expect("SystemdService");
        assert!(
            dist.join(unit).exists(),
            "{} names {unit}, which is not in dist/",
            path.display()
        );
    }
}

#[test]
fn actionds_unit_ends_with_the_graphical_session_and_makes_the_directory_it_may_write() {
    let dist = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../dist");
    let text = std::fs::read_to_string(dist.join("bardo-actiond.service")).expect("unit");
    let has = |line: &str| text.lines().any(|l| l == line);
    assert!(
        has("PartOf=graphical-session.target"),
        "grants end with the login"
    );
    assert!(has("Type=dbus") && has("BusName=org.bardo.Intents1"));
    // A read-write path that does not exist stops a sandboxed unit, so it is made first, outside
    // the sandbox.
    assert!(has(
        "ExecStartPre=+/usr/bin/mkdir -p %h/.local/share/bardo/intents"
    ));
    let dropin = std::fs::read_to_string(dist.join("bardo-actiond.service.d/sandbox.conf"))
        .expect("drop-in");
    assert!(
        dropin
            .lines()
            .any(|l| l == "ReadWritePaths=%h/.local/share/bardo/intents")
    );
    let activation = std::fs::read_to_string(dist.join("dbus/org.bardo.Intents1.service"))
        .expect("activation file");
    assert!(activation.contains("Name=org.bardo.Intents1"));
    assert!(activation.contains("SystemdService=bardo-actiond.service"));
}
