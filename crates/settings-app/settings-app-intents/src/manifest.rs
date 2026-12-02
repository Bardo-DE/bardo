//! The manifest this app ships, read from the file the installer puts under
//! `$XDG_DATA_DIRS/bardo/intents/`: one declaration, so the file and the provider cannot drift.

use action_manifest::{Manifest, ManifestError, ValidManifest, validate};

/// `dist/intents/org.bardo.Settings.toml`.
const TEXT: &str = include_str!("../../dist/intents/org.bardo.Settings.toml");

/// The shipped manifest is not usable. A test holds this from happening.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ManifestLoadError {
    /// The file does not parse as a manifest.
    #[error("the manifest does not parse: {0}")]
    Parse(String),
    /// It parses and breaks a rule of the vocabulary.
    #[error("the manifest is invalid: {0:?}")]
    Invalid(ManifestError),
}

/// The validated manifest of `org.bardo.Settings`.
///
/// # Errors
///
/// [`ManifestLoadError`] when the embedded manifest does not parse or does not validate.
pub fn manifest() -> Result<ValidManifest, ManifestLoadError> {
    let parsed: Manifest =
        toml::from_str(TEXT).map_err(|e| ManifestLoadError::Parse(e.to_string()))?;
    validate(parsed).map_err(ManifestLoadError::Invalid)
}

#[cfg(test)]
mod tests {
    use super::manifest;
    use action_manifest::AgentReach;
    use provenance::Effect;

    #[test]
    fn the_shipped_manifest_validates_and_names_its_actions_with_their_effects() {
        let manifest = manifest().expect("a valid manifest");
        let m = manifest.manifest();
        assert_eq!(m.app.as_str(), "org.bardo.Settings");
        // Nothing offers to change an account or an `ai.*` row: only a key may be set, and it
        // can be taken back. An app is let share the screen only on the person's yes, every time.
        let actions: Vec<(&str, Effect)> = m
            .actions
            .iter()
            .map(|a| (a.name.as_str(), a.effect))
            .collect();
        assert_eq!(
            actions,
            [
                ("settings.page.show", Effect::Read),
                ("settings.page.open", Effect::Read),
                ("settings.key.open", Effect::Read),
                ("settings.key.read", Effect::Read),
                ("settings.key.set", Effect::UndoableWrite),
                ("settings.accounts.list", Effect::Read),
                ("settings.accounts.open", Effect::Read),
                ("settings.intelligence.open", Effect::Read),
                ("settings.screen_sharing.list", Effect::Read),
                ("settings.screen_sharing.allow", Effect::UndoableWrite),
                ("settings.screen_sharing.revoke", Effect::UndoableWrite),
            ]
        );
    }

    #[test]
    fn letting_an_app_share_the_screen_is_asked_every_time_and_the_rest_is_offered() {
        let manifest = manifest().expect("a valid manifest");
        let reach = |name: &str| {
            manifest
                .manifest()
                .actions
                .iter()
                .find(|a| a.name.as_str() == name)
                .map(|a| a.reach)
        };
        assert_eq!(
            reach("settings.screen_sharing.allow"),
            Some(AgentReach::AskAlways)
        );
        assert_eq!(
            reach("settings.screen_sharing.revoke"),
            Some(AgentReach::Offered)
        );
        assert_eq!(
            reach("settings.screen_sharing.list"),
            Some(AgentReach::Offered)
        );
    }
}
