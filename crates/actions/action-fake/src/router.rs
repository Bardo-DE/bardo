//! The manifests the fakes ship with, and `fake_router`.

use crate::clock::FixedClock;
use crate::files::FakeFiles;
use crate::mail::FakeMail;
use crate::menu::FakeMenu;
use crate::scripted::ScriptedConfirmer;
use crate::seams::{FakeLink, FakeSeams};
use crate::simple::{MemoryGrants, RecordingSink};
use action_context::registry::Registry;
use action_core::AgentConfig;
use action_manifest::ValidManifest;
use action_manifest::{ManifestFileError, parse};
use action_router::Router;
use permission_policy::{PolicyError, Presets};
use provenance::{SpaceId, UnixSeconds};

/// The fixture manifest of the fake mail app.
pub const MAIL_MANIFEST: &str = include_str!("../fixtures/manifests/org.bardo.Mail.intents.toml");
/// The fixture manifest of the fake files app.
pub const FILES_MANIFEST: &str = include_str!("../fixtures/manifests/org.bardo.Files.intents.toml");
/// The fixture manifest of the fake menu app (`menu.item.activate` classifies per call).
pub const MENU_MANIFEST: &str = include_str!("../fixtures/manifests/org.bardo.Menu.intents.toml");
const ACP_AGENT_MANIFEST: &str = include_str!("../../manifests/org.bardo.AcpAgent.toml");

/// Why a fake router could not be built.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FakeError {
    /// A shipped manifest does not parse or validate.
    #[error("manifest: {0}")]
    Manifest(ManifestFileError),
    /// The shipped policy set does not load.
    #[error("policy: {0}")]
    Policy(PolicyError),
    /// The fixture Space id is malformed.
    #[error("the fixture space id is malformed")]
    Space(#[source] account_core::CoreError),
}

/// The fixture mail manifest, validated.
///
/// # Errors
///
/// Returns [`ManifestFileError`] when the fixture is not a valid manifest.
pub fn mail_manifest() -> Result<ValidManifest, ManifestFileError> {
    parse(MAIL_MANIFEST)
}

/// The fixture files manifest, validated.
///
/// # Errors
///
/// Returns [`ManifestFileError`] when the fixture is not a valid manifest.
pub fn files_manifest() -> Result<ValidManifest, ManifestFileError> {
    parse(FILES_MANIFEST)
}

/// The fixture menu manifest, validated.
///
/// # Errors
///
/// Returns [`ManifestFileError`] when the fixture is not a valid manifest.
pub fn menu_manifest() -> Result<ValidManifest, ManifestFileError> {
    parse(MENU_MANIFEST)
}

/// A registry holding the two fixtures and the shipped built-in manifest.
///
/// # Errors
///
/// Returns [`ManifestFileError`] when a fixture or built-in manifest is not valid.
pub fn registry() -> Result<Registry, ManifestFileError> {
    let mut registry = Registry::new();
    for text in [MAIL_MANIFEST, FILES_MANIFEST, ACP_AGENT_MANIFEST] {
        registry.insert(parse(text)?);
    }
    Ok(registry)
}

/// Installs the fake menu app's manifest in `router` (it is not in `registry()`: the menu is only
/// for the tests of per-call effects, and the default world's tests do not list it).
///
/// # Errors
///
/// Returns [`ManifestFileError`] when the menu fixture is not a valid manifest.
pub fn install_menu(router: &Router<FakeSeams>) -> Result<(), ManifestFileError> {
    let menu = menu_manifest()?;
    match router.state.lock() {
        Ok(mut state) => state.registry.insert(menu),
        Err(poisoned) => poisoned.into_inner().registry.insert(menu),
    }
    Ok(())
}

/// A router over the fakes, in the Space `work`, with the fixture and shipped manifests installed,
/// no confirmer answers, and the clock at the epoch. Tests replace what they need through
/// `router.seams`.
///
/// # Errors
///
/// Returns [`FakeError`] when a fixture manifest or the built-in presets cannot be loaded.
pub fn fake_router(config: AgentConfig) -> Result<Router<FakeSeams>, FakeError> {
    let space = SpaceId::parse("work").map_err(FakeError::Space)?;
    let mail = mail_manifest().map_err(FakeError::Manifest)?;
    let files = files_manifest().map_err(FakeError::Manifest)?;
    let menu = menu_manifest().map_err(FakeError::Manifest)?;
    let seams = FakeSeams {
        link: FakeLink::new(
            FakeMail::new(mail, space.clone()),
            FakeFiles::new(files, space),
            FakeMenu::new(menu),
        ),
        confirmer: ScriptedConfirmer::default(),
        grants: MemoryGrants::new(),
        sink: RecordingSink::new(),
        clock: FixedClock::at(UnixSeconds(0)),
    };
    // The built-in core and both presets: the fake reads no policy files, so tests are the same everywhere.
    let presets = Presets::built_in().map_err(FakeError::Policy)?;
    let router = Router::new(seams, config, presets);
    let installed = registry().map_err(FakeError::Manifest)?;
    match router.state.lock() {
        Ok(mut state) => state.registry = installed,
        Err(poisoned) => poisoned.into_inner().registry = installed,
    }
    Ok(router)
}
