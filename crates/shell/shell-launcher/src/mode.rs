//! What the panel is for.

use serde::{Deserialize, Serialize};

/// What the panel is for: finding things, or talking to the assistant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LauncherMode {
    /// The search palette.
    #[default]
    Search,
    /// The field is a prompt, and the panel shows the conversation.
    Assistant,
}
