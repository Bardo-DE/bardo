//! A key whose page is not one of the app's own belongs to no page and to no file.

use settings_app_model::{Catalogue, ConfigFile, PageSlug, ProgramSchema};
use settings_types::schema::{
    AgentSetting, AppId, Exposure, FilePath, ForeignTables, Help, KeyKind, KeyPath, KeySpec, Label,
    Page, Section, WordLabels,
};

fn key(path: &str, page: Page) -> KeySpec {
    KeySpec {
        ends: None,
        control: None,
        path: KeyPath(path.to_owned()),
        kind: KeyKind::Toggle,
        default: toml::Value::Boolean(false),
        label: Label(path.to_owned()),
        help: Help(String::new()),
        page,
        section: Section("General".to_owned()),
        exposure: Exposure::Basic,
        labels: WordLabels::default(),
        agent: AgentSetting::default(),
        note: None,
    }
}

fn program(app: &str, keys: Vec<KeySpec>) -> ProgramSchema {
    let file = ConfigFile::parse(&FilePath(format!("{app}/settings.toml"))).expect("a plain path");
    ProgramSchema {
        app: AppId(app.to_owned()),
        file,
        keys,
        foreign: ForeignTables::default(),
        footnotes: Vec::new(),
    }
}

#[test]
fn a_key_of_a_page_nobody_declares_makes_no_page_and_no_file() {
    let catalogue = Catalogue::build(&[
        program(
            "shell",
            vec![
                key("dock.size", Page::Dock),
                key("zed.speed", Page::App("zed".to_owned())),
            ],
        ),
        program("zed", vec![key("zed.speed", Page::App("zed".to_owned()))]),
    ]);
    assert_eq!(catalogue.entries().count(), 1);
    assert!(catalogue.page(&PageSlug("dock".to_owned())).is_some());
    assert!(
        catalogue
            .pages
            .iter()
            .all(|page| page.page != Page::App("zed".to_owned()))
    );
    assert_eq!(catalogue.files.len(), 1);
    assert_eq!(catalogue.files[0].keys.len(), 1);
}
