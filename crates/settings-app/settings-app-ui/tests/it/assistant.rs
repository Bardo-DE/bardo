//! The Assistant page's choice of assistant, over a host that answers from memory and a stand-in
//! schema that holds the key: the list, the one shown, what a pick writes, and the words when
//! there is nothing to choose.

use crate::support::Sandbox;
use crate::support::drive::{click, page_of};
use settings_app_model::{Absence, PageSlug};
use settings_app_system::assistant::FakeAssistant;
use settings_app_ui::Opening;
use settings_types::schema::{
    AgentSetting, AppId, Exposure, FilePath, Help, KeyKind, KeyPath, KeySpec, Label, Page, Schema,
    Section, WordLabels,
};
use std::sync::Arc;
use std::time::Duration;
use ui_harness::Harness;

const FILE: &str = "shell/settings.toml";
const POP_UP: &str = ".assistant-agent .ds-popup .ds-button";
const SHOWN: &str = ".assistant-agent .ds-popup .ds-button-label";
const SENTENCE: &str = ".assistant-agent";

/// The stand-in schema: the one key the page keeps its choice in, as the shell declares it.
fn shell_schema() -> Schema {
    Schema {
        footnotes: Vec::new(),
        pages: Vec::new(),
        app: AppId("shell".to_owned()),
        file: FilePath(FILE.to_owned()),
        foreign: settings_types::schema::ForeignTables::default(),
        version: 1,
        key: vec![KeySpec {
            ends: None,
            control: None,
            path: KeyPath("assistant.agent".to_owned()),
            kind: KeyKind::Text,
            default: toml::Value::String(String::new()),
            label: Label("Assistant".to_owned()),
            help: Help("The assistant you talk to.".to_owned()),
            page: Page::declared("assistant"),
            section: Section("Assistant".to_owned()),
            exposure: Exposure::Advanced,
            labels: WordLabels::default(),
            agent: AgentSetting::default(),
            note: None,
        }],
    }
}

fn world(name: &str, host: FakeAssistant) -> Sandbox {
    let sandbox = Sandbox::new(name).with_assistant(Arc::new(host));
    sandbox.remove_schema("shell");
    sandbox.install_schema(&shell_schema());
    sandbox
}

fn assistant_page() -> Opening {
    Opening {
        page: Some(PageSlug("assistant".to_owned())),
        query: String::new(),
    }
}

/// Opens the page and lets it hear what the host said: the follow loop runs on the harness's clock.
fn opened(sandbox: &Sandbox, what: &str, done: impl Fn(&Harness) -> bool) -> Harness {
    let mut harness = sandbox.harness(assistant_page());
    assert_eq!(page_of(&harness).as_deref(), Some("assistant"));
    for _ in 0..200 {
        if done(&harness) {
            return harness;
        }
        harness.advance(Duration::from_millis(50));
    }
    panic!("{what} never happened:\n{}", harness.html());
}

fn two() -> FakeAssistant {
    FakeAssistant::listing(&[("claude", "Claude Code"), ("codex", "Codex")])
}

#[test]
fn nothing_stored_shows_the_first_assistant_and_writes_nothing() {
    let sandbox = world("assistant-first", two());
    let harness = opened(&sandbox, "the choice", |h| h.count(POP_UP) == 1);
    assert_eq!(harness.text_of(SHOWN).as_deref(), Some("Claude Code"));
    assert_eq!(sandbox.read(FILE), None, "looking writes nothing");
}

#[test]
fn a_stored_choice_is_the_one_shown() {
    let sandbox = world("assistant-stored", two());
    sandbox.write(FILE, "[assistant]\nagent = \"codex\"\n");
    let harness = opened(&sandbox, "the choice", |h| h.count(POP_UP) == 1);
    assert_eq!(harness.text_of(SHOWN).as_deref(), Some("Codex"));
}

#[test]
fn a_pick_writes_the_assistant_id() {
    let sandbox = world("assistant-pick", two());
    let mut harness = opened(&sandbox, "the choice", |h| h.count(POP_UP) == 1);
    click(&mut harness, POP_UP);
    let line = ".ds-menu-item[aria-label=\"Codex\"] .ds-menu-label";
    assert_eq!(harness.count(line), 1, "{}", harness.html());
    click(&mut harness, line);

    let table: toml::Table = sandbox
        .read(FILE)
        .expect("the file was written")
        .parse()
        .expect("TOML");
    assert_eq!(table["assistant"]["agent"].as_str(), Some("codex"));
    assert_eq!(harness.text_of(SHOWN).as_deref(), Some("Codex"));
}

#[test]
fn a_stored_assistant_that_is_gone_stays_shown() {
    let sandbox = world("assistant-gone", two());
    sandbox.write(FILE, "[assistant]\nagent = \"gone\"\n");
    let harness = opened(&sandbox, "the choice", |h| h.count(POP_UP) == 1);
    assert_eq!(harness.text_of(SHOWN).as_deref(), Some("gone"));
}

#[test]
fn with_no_assistant_installed_a_sentence_says_so() {
    let sandbox = world("assistant-none", FakeAssistant::listing(&[]));
    let harness = opened(&sandbox, "the sentence", |h| {
        h.html().contains("No assistants are installed.")
    });
    assert_eq!(harness.count(POP_UP), 0);
    assert_eq!(harness.count(SENTENCE), 1);
}

#[test]
fn a_host_that_is_not_there_is_said_so() {
    let sandbox = world(
        "assistant-missing",
        FakeAssistant::missing(Absence::NotRunning),
    );
    let harness = opened(&sandbox, "the sentence", |h| {
        h.html().contains("The assistant could not be started")
    });
    assert_eq!(harness.count(POP_UP), 0);
}
