//! `assistant.*`: the summon and the agent chosen (design/22 §3.30).
//!
//! The double tap's window is the machine's own constant; the service reads [`params`] once per
//! load.

use std::time::Duration;

use base_words::Word;
use serde::{Deserialize, Serialize};
use settings_types::schema::Page;
use shell_model::assistant::AssistantParams;

/// `assistant.summon`: what summons the assistant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, Word)]
#[serde(rename_all = "snake_case")]
#[word(case = snake)]
pub enum SummonKey {
    /// Pressing the command key twice.
    #[default]
    DoubleTapCommand,
    /// No key summons it.
    Off,
}

/// The assistant's summon and which agent it talks to.
#[derive(
    Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, settings_types::SettingsSchema,
)]
#[serde(default)]
#[settings(
    file = "shell/settings.toml", domain = "assistant", page = Page::declared("assistant"),
    footnote(section = "Opening", text = "Press the command key twice to ask."),
)]
pub struct AssistantSettings {
    #[settings(
        label = "Press ⌘ twice to ask",
        help = "Opens the assistant when you press ⌘ twice.",
        section = "Opening",
        note = "Press the command key twice in a row."
    )]
    pub summon: SummonKey,
    /// The id of the agent the person chose; empty = the first installed (written by the
    /// Settings app's Assistant choice, which is drawn in place of this row).
    #[settings(
        label = "Assistant",
        help = "The id of the assistant you talk to; empty is the first one installed.",
        section = "Assistant",
        advanced
    )]
    pub agent: String,
}

/// What the assistant service runs on for `settings`: the double tap's window is the machine's
/// own constant, the agent is the person's choice.
#[must_use]
pub fn params(settings: &AssistantSettings) -> AssistantParams {
    AssistantParams {
        agent: settings.agent.clone(),
        ..AssistantParams::default()
    }
}

/// How long a question's buttons answer nothing after it is drawn. The compositor refuses an
/// answer that comes sooner than 500 ms after its question; 600 leaves a margin.
pub const CONFIRM_ARM: Duration = Duration::from_millis(600);

/// [`CONFIRM_ARM`], for the surfaces that arm their buttons.
#[must_use]
pub fn confirm_arm() -> Duration {
    CONFIRM_ARM
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chosen_agent_reaches_the_service() {
        let settings = AssistantSettings {
            agent: "claude".to_owned(),
            ..AssistantSettings::default()
        };
        assert_eq!(params(&settings).agent, "claude");
        assert!(params(&AssistantSettings::default()).agent.is_empty());
    }
}
