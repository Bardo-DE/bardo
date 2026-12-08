//! What the daemon reads and writes on disk: the person's consent file, the installed manifests
//! and the environment that says where they are.

use account_core::consent::{Decision, Grant, GrantScope, Usage};
use account_core::{AppName, DataClass, GrantId};
use action_daemon::{FileGrants, Setup, load_manifests};
use action_fake::check_grant_file_contract;
use action_router::GrantStore;
use permission_core::{ActionGrant, ActionGrantKey, GrantCaller, GrantTarget};
use provenance::{ActionName, SpaceScope, UnixSeconds};
use std::path::{Path, PathBuf};

fn grant(id: &str, action: &str, scope: GrantScope) -> ActionGrant {
    Grant {
        id: GrantId::parse(id).expect("id"),
        key: ActionGrantKey {
            caller: GrantCaller::Cli,
            owner: AppName::parse("org.bardo.Mail").expect("app"),
            target: GrantTarget::Action(ActionName::parse(action).expect("action")),
            class: DataClass::Mail,
            usage: Usage::Interactive,
            space: SpaceScope::Any,
        },
        decision: Decision::Allow,
        scope,
        at: UnixSeconds(1),
    }
}

fn write(dir: &Path, name: &str, text: &str) {
    let folder = dir.join("bardo/intents");
    std::fs::create_dir_all(&folder).expect("dir");
    std::fs::write(folder.join(name), text).expect("write");
}

#[test]
fn manifests_are_read_from_every_data_dir_and_an_earlier_dir_wins() {
    let mine = tempfile::tempdir().expect("scratch");
    let system = tempfile::tempdir().expect("scratch");
    let mail = action_fake::MAIL_MANIFEST;
    write(mine.path(), "org.bardo.Mail.toml", mail);
    write(system.path(), "org.bardo.Mail.toml", mail);
    write(
        system.path(),
        "org.bardo.Files.toml",
        action_fake::FILES_MANIFEST,
    );
    write(system.path(), "broken.toml", "this is not a manifest");
    write(system.path(), "grants.json", "[]");
    let loaded = load_manifests(&[mine.path().to_path_buf(), system.path().to_path_buf()]);
    let apps: Vec<String> = loaded
        .manifests
        .iter()
        .map(|m| m.manifest().app.to_string())
        .collect();
    assert_eq!(apps, ["org.bardo.Mail", "org.bardo.Files"]);
    assert_eq!(loaded.skipped.len(), 1, "{:?}", loaded.skipped);
    assert!(loaded.skipped[0].0.ends_with("broken.toml"));
    assert!(
        load_manifests(&[PathBuf::from("/no/such/dir")])
            .manifests
            .is_empty(),
        "a data dir that is not there holds nothing"
    );
}

#[test]
fn the_environment_says_where_everything_is() {
    let home = tempfile::tempdir().expect("scratch");
    let config = home.path().join("config");
    let data = home.path().join("data");
    write(&data, "org.bardo.Mail.toml", action_fake::MAIL_MANIFEST);
    let env = |key: &str| match key {
        "XDG_CONFIG_HOME" => Some(config.display().to_string()),
        "XDG_DATA_HOME" => Some(data.display().to_string()),
        // An empty value means the system defaults (/usr/local/share, /etc/xdg): name a missing
        // directory instead, so the machine's own manifests are never read.
        "XDG_DATA_DIRS" | "XDG_CONFIG_DIRS" => Some(home.path().join("none").display().to_string()),
        "XDG_SESSION_ID" => Some("c3".into()),
        "HOME" => Some(home.path().display().to_string()),
        _ => None,
    };
    // No file of its own: the shipped configuration.
    let setup =
        Setup::from_env(&crate::support::system::scratch(home.path()), &env).expect("setup");
    assert_eq!(
        setup.config,
        action_daemon::ActiondConfig::shipped().expect("shipped")
    );
    assert_eq!(setup.manifests.manifests.len(), 1);
    assert_eq!(setup.grants, data.join("bardo/intents/grants.json"));
    assert_eq!(setup.session.as_deref(), Some("c3"));
    // A file of its own replaces the shipped one whole.
    let folder = config.join("bardo/actions");
    std::fs::create_dir_all(&folder).expect("dir");
    let shipped = include_str!("../../../dist/actiond.toml");
    std::fs::write(
        folder.join("actiond.toml"),
        shipped.replace("org.bardo.Do", "org.bardo.Mine"),
    )
    .expect("write");
    let own = Setup::from_env(&crate::support::system::scratch(home.path()), &env).expect("setup");
    assert!(
        own.config
            .roles
            .values()
            .flatten()
            .any(|n| n.as_str() == "org.bardo.Mine")
    );
    // A file that is not a configuration stops the daemon: it is not guessed at.
    std::fs::write(folder.join("actiond.toml"), "roles = 3").expect("write");
    Setup::from_env(&crate::support::system::scratch(home.path()), &env).unwrap_err();
}

#[test]
fn the_shipped_configuration_gives_a_terminal_the_cli_role_and_shell_the_rest() {
    use action_vocab::CallerRole as R;
    let config = action_daemon::ActiondConfig::shipped().expect("shipped");
    let roles = |name: &str| {
        config
            .roles_of(&AppName::parse(name).expect("app"))
            .into_iter()
            .collect::<Vec<_>>()
    };
    assert_eq!(roles("org.bardo.Do"), [R::Cli]);
    assert_eq!(
        roles("org.bardo.Temor"),
        [R::Cli],
        "a terminal in an app scope"
    );
    assert_eq!(
        roles("org.bardo.Shell"),
        [R::Launcher, R::Confirm, R::Control]
    );
    assert!(roles("org.bardo.Mail").is_empty(), "an app is a plain app");
}

// ---- shipped default grants ----

/// The defaults file's text: the shell's own data, allowed always, in both usages.
fn defaults_text() -> String {
    let list: Vec<ActionGrant> = [Usage::Interactive, Usage::Background]
        .into_iter()
        .enumerate()
        .map(|(n, usage)| Grant {
            id: GrantId::parse(&format!("g-default-shell-{n}")).expect("id"),
            key: shell_key(usage),
            decision: Decision::Allow,
            scope: GrantScope::Always,
            at: UnixSeconds(0),
        })
        .collect();
    serde_json::to_string_pretty(&list).expect("json")
}

fn shell_key(usage: Usage) -> ActionGrantKey {
    ActionGrantKey {
        caller: GrantCaller::Cli,
        owner: AppName::parse("org.bardo.Shell").expect("app"),
        target: GrantTarget::App,
        class: DataClass::AppOwn,
        usage,
        space: SpaceScope::Any,
    }
}

fn verdict(store: &FileGrants, key: &ActionGrantKey) -> account_core::consent::Verdict {
    account_core::consent::decide(&store.grants(), key)
}

fn granted(v: &account_core::consent::Verdict) -> bool {
    matches!(v, account_core::consent::Verdict::Granted { .. })
}

/// A data directory holding `text` as the shipped defaults, and a store over it.
fn with_defaults(text: &str) -> (tempfile::TempDir, FileGrants) {
    let data = tempfile::tempdir().expect("scratch");
    write(data.path(), action_daemon::DEFAULT_GRANTS_FILE, text);
    let store = FileGrants::at(data.path().join("bardo/intents/grants.json"))
        .with_defaults(&[data.path().to_path_buf()]);
    (data, store)
}

#[test]
fn defaults_allow_the_shell_in_both_usages_and_nothing_else() {
    let (_data, store) = with_defaults(&defaults_text());
    for usage in [Usage::Interactive, Usage::Background] {
        assert!(granted(&verdict(&store, &shell_key(usage))), "{usage:?}");
    }
    assert_eq!(store.grants().len(), 2);
    let other_app = ActionGrantKey {
        owner: AppName::parse("dev.notes").expect("app"),
        ..shell_key(Usage::Interactive)
    };
    let other_class = ActionGrantKey {
        class: DataClass::Mail,
        ..shell_key(Usage::Interactive)
    };
    let other_caller = ActionGrantKey {
        caller: GrantCaller::App(AppName::parse("org.bardo.Other").expect("app")),
        ..shell_key(Usage::Interactive)
    };
    for key in [other_app, other_class, other_caller] {
        assert_eq!(
            verdict(&store, &key),
            account_core::consent::Verdict::Ask,
            "{key:?}"
        );
    }
}

#[test]
fn without_a_defaults_file_nothing_is_granted() {
    let data = tempfile::tempdir().expect("scratch");
    let store =
        FileGrants::at(data.path().join("grants.json")).with_defaults(&[data.path().to_path_buf()]);
    assert!(store.grants().is_empty());
}

#[test]
fn a_denial_the_person_records_wins_over_a_default_and_the_defaults_file_stays_as_it_was() {
    let (data, store) = with_defaults(&defaults_text());
    let defaults = store.grants();
    for (n, default) in defaults.iter().enumerate() {
        let id = GrantId::parse(&format!("g-revoked-{n}")).expect("id");
        store.record(action_daemon::revoking(default, id, UnixSeconds(100)));
    }
    for usage in [Usage::Interactive, Usage::Background] {
        assert_eq!(
            verdict(&store, &shell_key(usage)),
            account_core::consent::Verdict::Denied,
            "{usage:?}"
        );
    }
    let kept = std::fs::read_to_string(
        data.path()
            .join("bardo/intents")
            .join(action_daemon::DEFAULT_GRANTS_FILE),
    )
    .expect("read");
    assert_eq!(kept, defaults_text(), "the defaults file is never written");
    // The revocation survives a restart, and an allowance given later brings the default's
    // effect back for that key.
    let reopened = FileGrants::at(data.path().join("bardo/intents/grants.json"))
        .with_defaults(&[data.path().to_path_buf()]);
    assert_eq!(
        verdict(&reopened, &shell_key(Usage::Interactive)),
        account_core::consent::Verdict::Denied
    );
    let mut again = grant("g-again", "shell.unused", GrantScope::Always);
    again.key = shell_key(Usage::Interactive);
    again.at = UnixSeconds(200);
    reopened.record(again);
    assert!(granted(&verdict(&reopened, &shell_key(Usage::Interactive))));
}

#[test]
fn a_default_broader_than_app_own_allowances_is_skipped() {
    let mut list: Vec<ActionGrant> = serde_json::from_str(&defaults_text()).expect("shipped");
    let mut mail = list[0].clone();
    mail.key.class = DataClass::Mail;
    let mut once = list[0].clone();
    once.scope = GrantScope::Once;
    once.key.usage = Usage::Background;
    let mut deny = list[0].clone();
    deny.decision = Decision::Deny;
    list.truncate(1);
    list.extend([mail, once, deny]);
    let (_data, store) = with_defaults(&serde_json::to_string(&list).expect("json"));
    let all = store.grants();
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!(all[0].key.class, DataClass::AppOwn);
    assert_eq!(all[0].at, UnixSeconds(0), "a default is dated the epoch");
}

#[test]
fn a_damaged_defaults_file_grants_nothing() {
    for text in ["", "{", "{\"not\": \"a list\"}"] {
        let (_data, store) = with_defaults(text);
        assert!(store.grants().is_empty(), "{text:?}");
    }
}

#[test]
fn the_consent_file_follows_the_shared_store_rules() {
    let dir = tempfile::tempdir().expect("scratch");
    check_grant_file_contract(
        dir.path(),
        |path| FileGrants::at(path.to_owned()),
        "standing.json",
    );
}

#[test]
fn the_floor_file_is_none_when_missing_and_an_error_when_it_does_not_read() {
    use action_daemon::{FloorError, read_floor};
    use permission_core::Strictness;
    let dir = tempfile::tempdir().expect("scratch");
    let path = dir.path().join("actions-floor.toml");
    assert_eq!(
        read_floor(&path).expect("no file is no floor"),
        permission_core::Floor::none()
    );
    let rows = [
        ("not toml at all", "this is = = not toml"),
        ("an unknown key", "strictnes = \"default\""),
        ("an unknown level", "[[locked]]\nlevel = \"always_allow\"\n"),
        (
            "an action without its app",
            "[[locked]]\nlevel = \"never\"\naction = \"files.file.delete\"\n",
        ),
    ];
    for (row, text) in rows {
        std::fs::write(&path, text).expect("write");
        assert!(
            matches!(read_floor(&path), Err(FloorError::Parse { .. })),
            "{row}"
        );
    }
    std::fs::write(
        &path,
        "strictness = \"default\"\n[[locked]]\nlevel = \"never\"\napp = \"org.bardo.Files\"\naction = \"files.file.delete\"\nfrom = \"destructive\"\n",
    )
    .expect("write");
    let floor = read_floor(&path).expect("a floor");
    assert_eq!(floor.clamp(Strictness::TrustMore), Strictness::Default);
    assert_eq!(floor.locked().len(), 1);
}

#[test]
fn limits_are_kept_beside_the_grants_and_removed_by_the_one_revoke_path() {
    use permission_core::{Limit, LimitCaller, LimitKey, LimitLevel, LimitMaker, LimitScope};
    let dir = tempfile::tempdir().expect("scratch");
    let path = dir.path().join("bardo/grants.json");
    let store = FileGrants::at(path.clone());
    assert!(store.limits().is_empty(), "no file is no limits");
    let limit = Limit::new(
        LimitKey {
            caller: LimitCaller::AnyAgent,
            scope: LimitScope::App(AppName::parse("org.bardo.Files").expect("app")),
            space: SpaceScope::Any,
            from: provenance::Effect::UndoableWrite,
            level: LimitLevel::Never,
        },
        LimitMaker::Person,
        None,
        UnixSeconds(1),
    );
    store.add_limit(limit.clone());
    assert_eq!(FileGrants::at(path.clone()).limits(), vec![limit.clone()]);
    // A grant file written before limits holds none and is not disturbed.
    assert!(store.grants().is_empty());
    assert!(store.revoke_standing(&limit.id));
    assert!(store.limits().is_empty());
    // A damaged limits file asks about everything, and is not written over.
    std::fs::create_dir_all(path.parent().expect("dir")).expect("dir");
    std::fs::write(path.with_file_name("limits.json"), "{not a list").expect("write");
    let held = store.limits();
    assert_eq!(held.len(), 1);
    assert_eq!(held[0].key.level, LimitLevel::AlwaysAsk);
    store.add_limit(limit);
    assert_eq!(
        std::fs::read_to_string(path.with_file_name("limits.json")).expect("read"),
        "{not a list"
    );
}
