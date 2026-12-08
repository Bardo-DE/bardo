//! Only offered actions become tools, names and hints follow the manifest, and every argument
//! a client sends is untrusted.

use action_manifest::{Manifest, ValidManifest, validate};
use action_tools::*;
use provenance::Effect;
use std::path::PathBuf;

fn mail() -> ValidManifest {
    manifest("action-fake/fixtures/manifests/org.bardo.Mail.intents.toml")
}

fn manifest(file: &str) -> ValidManifest {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(file);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    validate(toml::from_str::<Manifest>(&text).expect("manifest")).expect("valid")
}

#[test]
fn tools_only_offered_actions() {
    let registry = [mail()];
    let names: Vec<String> = offered(&registry)
        .into_iter()
        .map(|(_, a)| a.name.to_string())
        .collect();
    assert!(names.contains(&"mail.thread.read".to_owned()));
    assert!(
        !names.contains(&"mail.thread.open".to_owned()),
        "a hidden action is never a tool"
    );
    let mut names = names;
    names.sort();
    assert_eq!(
        names,
        [
            "mail.draft.create",
            "mail.message.forward",
            "mail.message.send",
            "mail.thread.archive",
            "mail.thread.delete",
            "mail.thread.read",
            "mail.thread.related",
        ],
        "the seven offered actions of the mail app"
    );
}

#[test]
fn tool_names_are_the_app_slug_and_the_action_with_underscores() {
    let mail = mail();
    let read = mail
        .manifest()
        .actions
        .iter()
        .find(|a| a.name.as_str() == "mail.thread.read")
        .expect("read");
    let name = tool_name(&mail.manifest().app, read).expect("name");
    assert_eq!(name.as_str(), "mail__mail_thread_read");
    assert!(
        name.as_str()
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    );
}

#[test]
fn a_name_over_sixty_four_characters_has_no_tool() {
    let mail = mail();
    let mut action = mail.manifest().actions[0].clone();
    action.name =
        provenance::ActionName::parse(&format!("mail.{}.{}", "a".repeat(30), "b".repeat(30)))
            .expect("action");
    assert_eq!(
        tool_name(&mail.manifest().app, &action),
        Err(ToolError::TooLong)
    );
}

#[test]
fn tool_hints_follow_effect() {
    let cases = [
        (Effect::Read, ToolHints::ReadOnly),
        (Effect::UndoableWrite, ToolHints::Undoable),
        (Effect::Outbound, ToolHints::OpenWorld),
        (Effect::Destructive, ToolHints::Destructive),
    ];
    for (effect, want) in cases {
        assert_eq!(hints_of(effect), want, "{effect:?}");
    }
}

#[test]
fn the_registry_becomes_tools_with_schemas() {
    let registry = [mail()];
    let offered = offered(&registry).len();
    let tools = tools(&registry);
    assert_eq!(tools.len(), offered, "one tool for each offered action");
    assert!(tools.iter().all(|t| t.schema.0.get("type").is_some()));
}

#[test]
fn a_host_only_app_is_not_offered_to_clients() {
    let registry = [mail(), manifest("manifests/org.bardo.AcpAgent.toml")];
    assert!(
        offered(&registry)
            .into_iter()
            .all(|(m, _)| m.manifest().app.as_str() != "org.bardo.AcpAgent"),
        "the pseudo-app's calls are refused to a client"
    );
}
