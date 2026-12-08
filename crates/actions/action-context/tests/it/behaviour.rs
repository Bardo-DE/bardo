//! The registry, over the shipped manifest.

use account_core::AppName;
use action_context::registry::Registry;
use action_manifest::parse;
use action_manifest::{ManifestError, ManifestFileError};
use action_vocab::ActionRef;
use std::path::PathBuf;

fn app(s: &str) -> AppName {
    AppName::parse(s).expect("app")
}

fn shipped(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../manifests")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn the_registry_reads_the_shipped_manifest_and_finds_its_actions() {
    let mut registry = Registry::new();
    let file = "org.bardo.AcpAgent.toml";
    registry.insert(parse(&shipped(file)).unwrap_or_else(|e| panic!("{file}: {e}")));
    let run = ActionRef {
        app: app("org.bardo.AcpAgent"),
        name: provenance::ActionName::parse("acpagent.terminal.run").expect("action"),
    };
    assert!(registry.action(&run).is_some());
    let missing = ActionRef {
        app: app("org.bardo.AcpAgent"),
        name: provenance::ActionName::parse("acpagent.nothing.here").expect("action"),
    };
    assert!(registry.action(&missing).is_none());
    assert!(
        registry.unresolved().is_empty(),
        "the shipped manifest names only kinds it declares"
    );
    assert_eq!(registry.all().count(), 1);
}

#[test]
fn an_action_naming_a_kind_no_app_declares_is_unresolved() {
    let text = shipped("org.bardo.AcpAgent.toml").replace(
        "on = { kind = \"nothing\" }",
        "on = { kind = \"one\", v = \"acpagent.ghost\" }",
    );
    let mut registry = Registry::new();
    registry.insert(parse(&text).expect("valid by itself"));
    let faults = registry.unresolved();
    assert!(!faults.is_empty(), "{faults:?}");
    assert!(
        matches!(&faults[0], ManifestError::UnknownKind { kind, .. } if kind.as_str() == "acpagent.ghost")
    );
}

#[test]
fn parse_names_what_is_wrong() {
    assert!(matches!(
        parse("vocab = \"x\""),
        Err(ManifestFileError::Toml(_))
    ));
    let outside = shipped("org.bardo.AcpAgent.toml").replace(
        "name = \"acpagent.terminal.run\"",
        "name = \"files.terminal.run\"",
    );
    assert!(matches!(
        parse(&outside),
        Err(ManifestFileError::Invalid(ManifestError::ActionOutsideApp(
            _
        )))
    ));
}
