//! `KeyProfiles`: which profile each app wants, as the shell last said.

use std::collections::BTreeMap;

use key_remap_core::ProfileName;

/// The profile each app's windows are mapped with, and the one the shell's own surfaces get.
///
/// The shell chooses (the person's overrides, what an app declares, its category) and sends the
/// whole table when it starts and whenever it changes; the compositor looks a window up the
/// moment the keyboard moves to it, so the first key into a window already has its profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyProfiles {
    /// By the app id a window declares, lowercased.
    rows: BTreeMap<String, ProfileName>,
    shell: ProfileName,
}

impl Default for KeyProfiles {
    /// No app has a profile of its own: every window gets `default`.
    fn default() -> Self {
        KeyProfiles {
            rows: BTreeMap::new(),
            shell: ProfileName::default_profile(),
        }
    }
}

impl KeyProfiles {
    /// The most apps the table keeps; the rest of a longer table is left out.
    pub const MAX_ROWS: usize = 4096;

    /// The table of `rows`, each an app id and the name of its profile, and the profile of the
    /// shell's own surfaces. A row whose profile is not a valid name, one with no app id and
    /// every row past the limit are left out, as is a `shell` that is not a valid name (the
    /// window of such an app is mapped with `default` anyway).
    #[must_use]
    pub fn from_rows<'a>(
        rows: impl IntoIterator<Item = (&'a str, &'a str)>,
        shell: &str,
    ) -> KeyProfiles {
        let rows = rows
            .into_iter()
            .filter_map(|(app, profile)| {
                let app = app.trim().to_lowercase();
                let profile = ProfileName::parse(profile).ok()?;
                (!app.is_empty()).then_some((app, profile))
            })
            .take(Self::MAX_ROWS)
            .collect();
        KeyProfiles {
            rows,
            shell: ProfileName::parse(shell).unwrap_or_else(|_| ProfileName::default_profile()),
        }
    }

    /// The profile for a window that declared `app_id`; `default` when the table has none.
    #[must_use]
    pub fn for_app(&self, app_id: &str) -> ProfileName {
        self.rows
            .get(&app_id.trim().to_lowercase())
            .cloned()
            .unwrap_or_else(ProfileName::default_profile)
    }

    /// The profile while a surface of the shell holds the keyboard.
    #[must_use]
    pub fn for_shell(&self) -> ProfileName {
        self.shell.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(text: &str) -> ProfileName {
        ProfileName::parse(text).expect("a profile name")
    }

    #[test]
    fn an_app_is_looked_up_by_its_id_in_any_case_and_an_unknown_one_gets_default() {
        let table = KeyProfiles::from_rows(
            [
                ("com.mitchellh.Ghostty", "ghostty"),
                ("org.gnome.Terminal", "terminal"),
            ],
            "keymap-aware",
        );
        assert_eq!(table.for_app("com.mitchellh.ghostty"), name("ghostty"));
        assert_eq!(table.for_app(" ORG.GNOME.TERMINAL "), name("terminal"));
        assert_eq!(table.for_app("firefox"), ProfileName::default_profile());
        assert_eq!(table.for_app(""), ProfileName::default_profile());
        assert_eq!(table.for_shell(), name("keymap-aware"));
    }

    #[test]
    fn a_row_that_cannot_be_read_is_left_out_and_the_rest_stand() {
        let table = KeyProfiles::from_rows(
            [("a", "Not Valid"), ("", "terminal"), ("b", "terminal")],
            "also not valid",
        );
        assert_eq!(table.for_app("a"), ProfileName::default_profile());
        assert_eq!(table.for_app("b"), name("terminal"));
        assert_eq!(table.for_shell(), ProfileName::default_profile());
    }

    #[test]
    fn a_table_is_cut_at_the_limit() {
        let ids: Vec<String> = (0..KeyProfiles::MAX_ROWS + 10)
            .map(|n| format!("app{n}"))
            .collect();
        let table =
            KeyProfiles::from_rows(ids.iter().map(|id| (id.as_str(), "terminal")), "default");
        assert_eq!(table.rows.len(), KeyProfiles::MAX_ROWS);
    }
}
