//! The manifest actiond declares itself: `org.bardo.AcpAgent`, the pseudo-app of an outside coding
//! agent's calls. The host that launched the agent serves its actions on that bus name, like an
//! installed app, but the declarations are actiond's own: no installed file may declare them.

use account_core::AppName;
use action_manifest::{ManifestFileError, ValidManifest, parse};
use permission_core::ACP_AGENT_APP;

const ACP_AGENT: &str = include_str!("../../manifests/org.bardo.AcpAgent.toml");

/// The built-in manifests, validated.
///
/// # Errors
///
/// Returns a [`ManifestFileError`] when a built-in manifest does not parse or validate.
pub fn builtin_manifests() -> Result<Vec<ValidManifest>, ManifestFileError> {
    [ACP_AGENT].into_iter().map(parse).collect()
}

/// Whether `app` is a name whose declarations are the built-in ones: no installed file may
/// declare it.
#[must_use]
pub fn is_builtin(app: &AppName) -> bool {
    app.as_str() == ACP_AGENT_APP
}
