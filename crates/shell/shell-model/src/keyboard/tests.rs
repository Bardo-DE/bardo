use std::collections::BTreeMap;
use std::path::PathBuf;

use key_remap_core::ProfileName;
use shell_launcher::AppId;

use super::{
    CategoryTable, DeclaredProfile, FocusedWindow, KeyProfileTable, OwnProfiles, ProfileSource,
    UserOverrides, choose, keymap_aware_profile,
};
use crate::apps::{App, AppIcon, AppIndex, AppsEvent, DbusActivation, Listing, Terminal, step};

fn name(s: &str) -> ProfileName {
    ProfileName::parse(s).unwrap_or_else(|e| panic!("{s}: {e}"))
}

fn app(id: &str, categories: &[&str], declared: Option<&str>) -> App {
    App {
        id: AppId(id.to_owned()),
        name: id.to_owned(),
        generic_name: String::new(),
        comment: String::new(),
        exec: id.to_owned(),
        icon: AppIcon::None,
        startup_wm_class: None,
        flatpak: None,
        bus_names: Vec::new(),
        intents_app: None,
        renamed_from: Vec::new(),
        terminal: Terminal::No,
        activation: DbusActivation::Exec,
        actions: Vec::new(),
        mime_types: Vec::new(),
        categories: categories.iter().map(|c| (*c).to_owned()).collect(),
        keyboard_profile: declared.map(name),
        keywords: Vec::new(),
        listing: Listing::Shown,
        path: PathBuf::from(format!("/usr/share/applications/{id}.desktop")),
    }
}

fn index() -> AppIndex {
    step(
        AppIndex::default(),
        AppsEvent::Scanned(vec![
            app(
                "com.mitchellh.ghostty",
                &["System", "TerminalEmulator"],
                None,
            ),
            app("foot", &["System", "TerminalEmulator"], None),
            app("game", &["Game"], Some("gaming")),
            app("kitty", &["TerminalEmulator"], Some("kitty-keys")),
            app("plain", &["Utility"], None),
        ]),
    )
}

fn overrides() -> UserOverrides {
    UserOverrides(BTreeMap::from([
        (AppId("foot".to_owned()), name("mine")),
        (AppId("plain".to_owned()), name("plain-mine")),
    ]))
}

/// What one source says for the window of the app with `id`, or for an app the index lacks.
fn alone(source: &dyn ProfileSource, id: &str) -> Option<ProfileName> {
    let index = index();
    source.profile_for(&FocusedWindow {
        app_id: id,
        app: index.get(&AppId(id.to_owned())),
    })
}

#[test]
fn each_source_answers_alone() {
    let standard = CategoryTable::standard();
    let own = OwnProfiles::standard();
    let overrides = overrides();
    let cases: &[(&str, &dyn ProfileSource, &str, Option<&str>)] = &[
        ("override names the app", &overrides, "foot", Some("mine")),
        ("override has no row", &overrides, "game", None),
        ("override for an unknown app", &overrides, "ghost", None),
        (
            "declared by the entry",
            &DeclaredProfile,
            "game",
            Some("gaming"),
        ),
        ("nothing declared", &DeclaredProfile, "foot", None),
        (
            "declared for an unknown app",
            &DeclaredProfile,
            "ghost",
            None,
        ),
        (
            "a terminal by category",
            &standard,
            "foot",
            Some("terminal"),
        ),
        ("a category outside the table", &standard, "game", None),
        ("a category for an unknown app", &standard, "ghost", None),
        (
            "ghostty has a profile of its own",
            &own,
            "com.mitchellh.ghostty",
            Some("ghostty"),
        ),
        (
            "temor resolves Command itself",
            &own,
            "org.bardo.Temor",
            Some("keymap-aware"),
        ),
        ("another terminal has none", &own, "foot", None),
    ];
    for &(case, source, id, want) in cases {
        assert_eq!(alone(source, id), want.map(name), "{case}");
    }
}

#[test]
fn the_first_matching_category_row_wins() {
    let table = CategoryTable(vec![
        ("Game".to_owned(), name("gaming")),
        ("TerminalEmulator".to_owned(), name("terminal")),
        ("System".to_owned(), name("system")),
    ]);
    assert_eq!(alone(&table, "foot"), Some(name("terminal")));
}

#[test]
fn an_own_profile_matches_a_part_of_the_app_id_in_any_case() {
    let own = OwnProfiles(vec![("ghostty".to_owned(), name("ghostty"))]);
    for (id, want) in [
        ("com.mitchellh.ghostty", Some("ghostty")),
        ("Ghostty", Some("ghostty")),
        ("ghostty-nightly", Some("ghostty")),
        ("foot", None),
    ] {
        let focus = FocusedWindow {
            app_id: id,
            app: None,
        };
        assert_eq!(own.profile_for(&focus), want.map(name), "{id}");
    }
}

#[test]
fn a_category_is_a_whole_name() {
    let table = CategoryTable(vec![("Terminal".to_owned(), name("terminal"))]);
    assert_eq!(alone(&table, "foot"), None);
}

#[test]
fn override_beats_declared_beats_category() {
    let overrides = overrides();
    let standard = CategoryTable::standard();
    let all: [&dyn ProfileSource; 3] = [&overrides, &DeclaredProfile, &standard];
    let index = index();
    let cases = [
        ("override beats a terminal category", "foot", "mine"),
        ("declared beats the category", "kitty", "kitty-keys"),
        (
            "override beats a declaration-less entry",
            "plain",
            "plain-mine",
        ),
        ("a declaration alone", "game", "gaming"),
        ("no source: the default", "ghost", "default"),
    ];
    for (case, id, want) in cases {
        let focus = FocusedWindow {
            app_id: id,
            app: index.get(&AppId(id.to_owned())),
        };
        assert_eq!(choose(&all, Some(focus)), name(want), "{case}");
    }
}

#[test]
fn source_order_is_the_precedence() {
    let overrides = overrides();
    let standard = CategoryTable::standard();
    let reversed: [&dyn ProfileSource; 3] = [&standard, &DeclaredProfile, &overrides];
    let index = index();
    let focus = FocusedWindow {
        app_id: "foot",
        app: index.get(&AppId("foot".to_owned())),
    };
    assert_eq!(choose(&reversed, Some(focus)), name("terminal"));
}

#[test]
fn no_focused_window_is_the_default_profile() {
    let overrides = overrides();
    let sources: [&dyn ProfileSource; 1] = [&overrides];
    assert_eq!(choose(&sources, None), ProfileName::default_profile());
    assert_eq!(choose(&[], None), ProfileName::default_profile());
}

/// The table answers for the ids a window of an installed app may declare, and only for apps
/// whose profile is not the default.
#[test]
fn the_table_has_a_row_for_each_id_an_app_may_declare_that_has_a_profile_of_its_own() {
    let mut ghost = app("org.example.Edit", &[], None);
    ghost.startup_wm_class = Some("EditWindow".to_owned());
    ghost.keyboard_profile = Some(name("editing"));
    let index = step(
        AppIndex::default(),
        AppsEvent::Scanned(vec![
            app("com.mitchellh.ghostty", &["TerminalEmulator"], None),
            app("foot", &["TerminalEmulator"], None),
            app("game", &["Game"], Some("gaming")),
            ghost,
            app("plain", &["Utility"], None),
        ]),
    );
    let table = KeyProfileTable::of(
        &UserOverrides::default(),
        &OwnProfiles::standard(),
        &CategoryTable::standard(),
        &index,
    );
    let rows: Vec<(&str, &str)> = table
        .rows
        .iter()
        .map(|(app, profile)| (app.as_str(), profile.as_str()))
        .collect();
    assert_eq!(
        rows,
        [
            ("com.mitchellh.ghostty", "ghostty"),
            ("edit", "editing"),
            ("editwindow", "editing"),
            ("example.edit", "editing"),
            ("foot", "terminal"),
            ("game", "gaming"),
            ("ghostty", "ghostty"),
            ("mitchellh.ghostty", "ghostty"),
            ("org.example.edit", "editing"),
        ],
        "no row for plain: its profile is the default"
    );
    assert_eq!(table.shell, keymap_aware_profile());
}

#[test]
fn the_persons_override_wins_in_the_table_and_an_app_with_nothing_has_no_row() {
    let table = KeyProfileTable::of(
        &overrides(),
        &OwnProfiles::standard(),
        &CategoryTable::standard(),
        &index(),
    );
    assert_eq!(table.rows.get("foot"), Some(&name("mine")));
    assert_eq!(table.rows.get("plain"), Some(&name("plain-mine")));
    assert_eq!(table.rows.get("kitty"), Some(&name("kitty-keys")));
}
