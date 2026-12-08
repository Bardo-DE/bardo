//! A permission request, checked before the person is asked.
//!
//! The agent's `toolCall` says a kind, a title, the paths it touches and its raw input; none of it
//! is trusted. A path it names outside the session's directory, or one that holds secrets, makes
//! the whole request refused without asking anyone. The words the person is shown are the
//! agent's own, so the sheet that shows them says whose they are.

use crate::confine::{confine, named};
use agent_client_protocol::schema::v1::ToolCallUpdate;
use base_path::AbsPath;

/// Whether `update` names a place the agent may not reach: a path outside `scope` (whose links
/// resolve to `real_scope`) or one that holds secrets. Such a request is refused, nobody asked.
pub fn forbidden(
    scope: &AbsPath,
    real_scope: &AbsPath,
    real: &dyn Fn(&AbsPath) -> Option<AbsPath>,
    update: &ToolCallUpdate,
) -> bool {
    update.fields.locations.iter().flatten().any(|location| {
        location
            .path
            .to_str()
            .and_then(|text| named(scope, text).ok())
            .and_then(|path| {
                let at = real(&path)?;
                confine(real_scope, path, at).ok()
            })
            .is_none()
    })
}
