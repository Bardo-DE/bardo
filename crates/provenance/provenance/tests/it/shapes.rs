//! The frozen shapes of prov: every wire type survives its serde form, the pinned JSON of the
//! forms other programs read, the ordering the policy tables rely on, and the redaction.

use provenance::*;
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::fmt::Debug;

fn round_trip<T: Serialize + DeserializeOwned + PartialEq + Debug>(value: &T) -> String {
    let json = serde_json::to_string(value).expect("serializes");
    assert_eq!(
        &serde_json::from_str::<T>(&json).expect("deserializes"),
        value,
        "{json}"
    );
    json
}

fn app(name: &str) -> AppName {
    AppName::parse(name).expect("app name")
}

fn space(id: &str) -> SpaceId {
    SpaceId::parse(id).expect("space id")
}

fn every_actor() -> Vec<Actor> {
    vec![
        Actor::User {
            via: app("org.bardo.Shell"),
        },
        Actor::Mcp {
            client: ClientName::parse("Claude Desktop").expect("client"),
        },
        Actor::Acp {
            program: AgentProgram::parse("claude-code").expect("program"),
            label: Some("Claude Code".to_owned()),
        },
        Actor::Cli,
        Actor::App {
            app: app("org.bardo.Mail"),
        },
        Actor::ThirdParty {
            app: app("org.mozilla.firefox"),
            channel: Channel::Atspi,
        },
        Actor::System {
            part: SystemPart::Router,
        },
        Actor::Unknown,
    ]
}

#[test]
fn actors_round_trip_and_pin_their_json() {
    for a in &every_actor() {
        round_trip(a);
    }
    assert_eq!(round_trip(&Actor::Unknown), r#"{"kind":"unknown"}"#);
    assert_eq!(round_trip(&Actor::Cli), r#"{"kind":"cli"}"#);
}

#[test]
fn effects_are_ordered_by_severity_and_keep_their_slugs() {
    let ordered = [
        Effect::Read,
        Effect::UndoableWrite,
        Effect::Outbound,
        Effect::Destructive,
        Effect::Execute,
    ];
    assert!(ordered.windows(2).all(|pair| pair[0] < pair[1]));
    let slugs: Vec<String> = ordered.iter().map(round_trip).collect();
    assert_eq!(
        slugs,
        [
            "\"read\"",
            "\"undoable_write\"",
            "\"outbound\"",
            "\"destructive\"",
            "\"execute\""
        ]
    );
}

#[test]
fn execute_ranks_at_least_as_high_as_outbound_and_destructive() {
    assert!(Effect::Execute >= Effect::Outbound);
    assert!(Effect::Execute >= Effect::Destructive);
    assert_eq!(Effect::Execute.slug(), "execute");
}

/// The four effects and the actors as the build before `Execute` and `Acp` wrote them: frozen
/// literal JSON, read by this build unchanged. An ACP agent's calls were audited as `Mcp` with a
/// client named `acp:<program>`; those records stay `Mcp`.
#[test]
fn records_written_before_execute_and_acp_still_read() {
    const OLD_ACP: &str = r#"{"kind":"mcp","v":{"client":"acp:claude-code"}}"#;

    const EFFECTS: &str = r#"["read","undoable_write","outbound","destructive"]"#;
    let effects: Vec<Effect> = serde_json::from_str(EFFECTS).expect("old effects read");
    assert_eq!(
        effects,
        [
            Effect::Read,
            Effect::UndoableWrite,
            Effect::Outbound,
            Effect::Destructive
        ]
    );
    let old: Actor = serde_json::from_str(OLD_ACP).expect("old agent actor reads");
    assert_eq!(old.kind(), ActorKind::Mcp);
    assert_eq!(round_trip(&old), OLD_ACP);
}

/// An ACP actor as the build before `label` wrote it reads with no label and writes back the same.
#[test]
fn an_acp_actor_written_before_its_label_still_reads() {
    const UNLABELLED: &str = r#"{"kind":"acp","v":{"program":"claude-code"}}"#;
    let actor: Actor = serde_json::from_str(UNLABELLED).expect("unlabelled acp actor reads");
    assert_eq!(
        actor,
        Actor::Acp {
            program: AgentProgram::parse("claude-code").expect("program"),
            label: None,
        }
    );
    assert_eq!(round_trip(&actor), UNLABELLED);
}

#[test]
fn an_acp_actor_pins_its_json_and_is_its_own_kind() {
    let actor = Actor::Acp {
        program: AgentProgram::parse("claude-code").expect("program"),
        label: None,
    };
    assert_eq!(
        round_trip(&actor),
        r#"{"kind":"acp","v":{"program":"claude-code"}}"#
    );
    assert_eq!(actor.kind(), ActorKind::Acp);
    let labelled = Actor::Acp {
        program: AgentProgram::parse("claude-code").expect("program"),
        label: Some("Claude Code".to_owned()),
    };
    assert_eq!(
        round_trip(&labelled),
        r#"{"kind":"acp","v":{"program":"claude-code","label":"Claude Code"}}"#
    );
    assert_eq!(labelled.kind(), ActorKind::Acp);
    assert_eq!(ActorKind::Acp.slug(), "acp");
    assert!(
        serde_json::from_str::<Actor>(r#"{"kind":"acp","v":{"program":"Claude Code"}}"#).is_err(),
        "a program outside account-core's grammar is refused"
    );
}

fn label() -> Label {
    Label {
        integrity: Integrity::Untrusted,
        confidentiality: Confidentiality::Private([space("work"), space("home")].into()),
        classes: [DataClass::Mail, DataClass::Screen].into(),
        sources: [
            Source::Mail,
            Source::Screen {
                app: app("org.bardo.Mail"),
            },
            Source::Mcp(ClientName::parse("cli").expect("client")),
            Source::App(app("org.bardo.Calendar")),
            Source::User,
        ]
        .into(),
    }
}

#[test]
fn labels_round_trip_and_pin_their_json() {
    round_trip(&label());
    for confidentiality in [
        Confidentiality::Public,
        Confidentiality::Secret,
        Confidentiality::Private([].into()),
    ] {
        round_trip(&confidentiality);
    }
    for source in [
        Source::Web,
        Source::File,
        Source::Clipboard,
        Source::Calendar,
        Source::Contacts,
        Source::Notes,
        Source::Cli,
    ] {
        round_trip(&source);
    }
    assert_eq!(round_trip(&Source::Cli), r#"{"kind":"cli"}"#);
    let pinned = Label {
        integrity: Integrity::Trusted,
        confidentiality: Confidentiality::Public,
        classes: [DataClass::Voice].into(),
        sources: [Source::User].into(),
    };
    assert_eq!(
        round_trip(&pinned),
        r#"{"integrity":"trusted","confidentiality":{"kind":"public"},"classes":["voice"],"sources":[{"kind":"user"}]}"#
    );
    assert!(Integrity::Untrusted < Integrity::Trusted);
}

#[test]
fn labelled_map_keeps_the_label() {
    let labelled = Labelled::new("abc".to_owned(), label());
    let mapped = labelled.map(|text| text.len());
    assert_eq!(mapped.value, 3);
    assert_eq!(mapped.label, label());
}

#[test]
fn debug_never_shows_content() {
    let secret = "the lawyer's address is 12 Elm St";
    let labelled = Labelled::new(secret.to_owned(), label());
    assert!(!format!("{labelled:?}").contains("Elm"));
}

#[test]
fn entities_and_receipts_round_trip() {
    let entity = EntityId {
        app: app("org.bardo.Mail"),
        kind: EntityKind::parse("mail.thread").expect("kind"),
        key: EntityKey::parse("INBOX/42").expect("key"),
    };
    assert_eq!(
        round_trip(&entity),
        r#"{"app":"org.bardo.Mail","kind":"mail.thread","key":"INBOX/42"}"#
    );
    round_trip(&ActionName::parse("mail.thread.archive").expect("action"));
    for input in [InputProof::HardwareSeat, InputProof::SheetFallback] {
        let receipt = ConfirmReceipt {
            id: ConfirmId::parse("c-1").expect("confirm id"),
            input,
            at: UnixSeconds(1_790_000_000),
        };
        round_trip(&receipt);
    }
}

#[test]
fn malformed_ids_do_not_deserialize() {
    serde_json::from_str::<EntityKind>("\"Mail\"").unwrap_err();
    serde_json::from_str::<SessionId>("\"Has Space\"").unwrap_err();
    serde_json::from_str::<ConfirmId>("\"\"").unwrap_err();
}

#[test]
fn space_vocabulary_is_re_exported_from_accounts_service_core() {
    let scope = SpaceScope::Only(space("work"));
    assert_eq!(round_trip(&scope), r#"{"kind":"only","v":"work"}"#);
}
