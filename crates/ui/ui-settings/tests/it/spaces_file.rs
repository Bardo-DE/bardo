//! `bardo/spaces.json` through a `Store` on a scratch directory: a Space saved with the retired
//! `card_accent`, whatever its word, keeps every other key, and so does every other Space.

use crate::support;

use ui_style::appearance::theme::Theme;
use serde::{Deserialize, Serialize};
use settings_store::{FileName, Format, SettingsDoc};
use support::Scratch;
use ui_style::space::look::Grain;
use ui_style::space::store::{SpaceStore, WorkspaceId};

/// `spaces.json` as a settings document, as a test's own newtype: `by_id` is read key by key, so a
/// stale value costs only its own key; `by_index` is salvaged entry by entry by `SpaceStore`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(transparent)]
struct SpacesDoc(SpaceStore);

impl SettingsDoc for SpacesDoc {
    const FILE: FileName = FileName("spaces.json");
    const FORMAT: Format = Format::Json;
}

const TEXT: &str = r#"{
  "version": 1,
  "by_id": {
    "old": {"grain": 20, "theme": "dark", "card_accent": "postmark"},
    "new": {"grain": 60, "card_accent": "space_hue"}
  },
  "by_index": [
    {"grain": 25, "card_accent": "postmark"},
    {"grain": 65, "card_accent": "space_hue"}
  ]
}"#;

#[test]
fn a_retired_card_accent_costs_only_its_own_key() {
    let scratch = Scratch::new();
    std::fs::create_dir_all(scratch.app_dir()).unwrap_or_else(|e| panic!("{e}"));
    std::fs::write(scratch.app_dir().join("spaces.json"), TEXT).unwrap_or_else(|e| panic!("{e}"));
    let loaded = scratch.store().load::<SpacesDoc>();
    let loaded_value = &loaded.value.0;
    let id = |name: &str| WorkspaceId(name.to_owned());
    let old = &loaded_value.by_id[&id("old")];
    assert_eq!((old.grain, old.theme), (Grain(20), Theme::Dark));
    let new = &loaded_value.by_id[&id("new")];
    assert_eq!(new.grain, Grain(60));
    let indexed = |at: usize| loaded_value.by_index[at].as_ref().map(|l| l.grain);
    assert_eq!(indexed(0), Some(Grain(25)));
    assert_eq!(indexed(1), Some(Grain(65)));
    assert!(loaded.invalid.is_empty(), "{:?}", loaded.invalid);
    let unknown: Vec<&str> = loaded.unknown.iter().map(|key| key.0.as_str()).collect();
    assert_eq!(unknown, ["by_id.new.card_accent", "by_id.old.card_accent"]);
}
