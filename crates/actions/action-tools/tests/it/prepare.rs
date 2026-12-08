//! One tool list and one tool call made into a request, for every edge: the menu narrows both,
//! an argument that does not fit is refused, and a call carries the client's label.

use action_manifest::{ArgsError, Manifest, ValidManifest, validate};
use action_tools::{ToolError, listing, prepare, tools};
use action_vocab::Origin;
use provenance::{ClientName, Integrity};
use serde_json::{Value as Json, json};
use std::path::PathBuf;

fn manifest(file: &str) -> ValidManifest {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(file);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    validate(toml::from_str::<Manifest>(&text).expect("manifest")).expect("valid")
}

fn client() -> ClientName {
    ClientName::parse("Claude Desktop").expect("client")
}

fn mail() -> [ValidManifest; 1] {
    [manifest(
        "action-fake/fixtures/manifests/org.bardo.Mail.intents.toml",
    )]
}

#[test]
fn the_listing_is_the_tools_of_the_registry_with_their_labels() {
    let registry = mail();
    let listed: Vec<_> = listing(&registry, |_| true)
        .into_iter()
        .map(|(tool, _)| tool)
        .collect();
    assert_eq!(listed, tools(&registry));
}

#[test]
fn the_menu_narrows_the_listing() {
    let registry = mail();
    assert!(listing(&registry, |_| false).is_empty());
    let only_read = listing(&registry, |a| a.name.as_str() == "mail.thread.read");
    assert_eq!(only_read.len(), 1);
    assert_eq!(only_read[0].0.name.as_str(), "mail__mail_thread_read");
}

#[test]
fn a_tool_off_the_menu_is_unknown() {
    let registry = mail();
    assert_eq!(
        prepare(
            &registry,
            "mail__mail_thread_read",
            &Json::Null,
            &client(),
            |_| false
        ),
        Err(ToolError::UnknownTool)
    );
    assert_eq!(
        prepare(&registry, "nothing__here", &Json::Null, &client(), |_| true),
        Err(ToolError::UnknownTool)
    );
}

#[test]
fn arguments_that_are_not_an_object_are_refused() {
    let registry = mail();
    assert_eq!(
        prepare(
            &registry,
            "mail__mail_thread_read",
            &json!([1]),
            &client(),
            |_| true
        ),
        Err(ArgsError::NotAnObject.into())
    );
}

#[test]
fn a_prepared_call_names_the_action_and_comes_from_a_client() {
    let registry = mail();
    let call = prepare(
        &registry,
        "mail__mail_draft_create",
        &json!({ "body": "hi" }),
        &client(),
        |_| true,
    )
    .expect("prepared");
    assert_eq!(call.action.name.as_str(), "mail.draft.create");
    assert_eq!(call.origin, Origin::Mcp);
    assert!(
        call.args
            .values()
            .all(|held| held.label.integrity == Integrity::Untrusted),
        "every argument from a client is untrusted"
    );
}
