//! `KeyProfileTable`: every app's profile, the whole table the compositor is sent.

use std::collections::{BTreeMap, BTreeSet};

use key_remap_core::ProfileName;

use super::choose::choose;
use super::model::{CategoryTable, DeclaredProfile, FocusedWindow, OwnProfiles, UserOverrides};
use super::source::{ProfileSource, keymap_aware_profile};
use crate::apps::{App, AppIndex};

/// Which key mapping profile each app's windows get, as the compositor takes it.
///
/// The compositor knows a window by the app id it declares and looks the profile up when the
/// keyboard moves to it, so the table answers for every app id an installed app's windows may
/// declare: the id of its desktop entry, its window class, its Flatpak id and the trailing parts
/// of its id (`firefox` for `org.mozilla.firefox`), each in the case the compositor looks them up
/// in (lower), through the same matching a window gets ([`AppIndex::matching`]). An app whose
/// profile is `default` has no row, and an app id nothing installed answers for is mapped with
/// `default`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyProfileTable {
    /// By app id, lowercased.
    pub rows: BTreeMap<String, ProfileName>,
    /// The profile while one of the shell's own surfaces holds the keyboard: `keymap-aware`, since
    /// the shell resolves Command itself.
    pub shell: ProfileName,
}

impl KeyProfileTable {
    /// The table for the installed `apps` under the person's `overrides`, the profiles the key
    /// mapping has `own` for some apps and the profiles `categories` give.
    ///
    /// Most specific first: the person's override, what the app declares, the app's own profile,
    /// its category.
    #[must_use]
    pub fn of(
        overrides: &UserOverrides,
        own: &OwnProfiles,
        categories: &CategoryTable,
        apps: &AppIndex,
    ) -> KeyProfileTable {
        let sources: [&dyn ProfileSource; 4] = [overrides, &DeclaredProfile, own, categories];
        let ids: BTreeSet<String> = apps.apps.iter().flat_map(ids_of).collect();
        let rows = ids
            .into_iter()
            .filter_map(|id| {
                let window = FocusedWindow {
                    app_id: &id,
                    app: apps.matching(&id, None),
                };
                let profile = choose(&sources, Some(window));
                (profile != ProfileName::default_profile()).then_some((id, profile))
            })
            .collect();
        KeyProfileTable {
            rows,
            shell: keymap_aware_profile(),
        }
    }
}

/// The app ids a window of `app` may declare, lowercased.
fn ids_of(app: &App) -> Vec<String> {
    let id = app.id.0.as_str();
    let suffixes = id.match_indices('.').map(|(at, _)| &id[at + 1..]);
    std::iter::once(id)
        .chain(suffixes)
        .chain(app.startup_wm_class.as_deref())
        .chain(app.flatpak.as_deref())
        .map(str::to_lowercase)
        .collect()
}
