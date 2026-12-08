//! The assistant service on the settings' side: `assistant.*` as the typed [`AssistantParams`] its
//! machines run on, sent now and whenever the answer changes.

use shell_model::assistant::{AssistantCommand, AssistantParams};
use shell_settings::{ShellFile, assistant_params};

use super::Policy;

/// The assistant service's timing and chosen agent from the settings.
#[derive(Debug, Clone, Copy)]
pub struct AssistantBridge;

impl Policy for AssistantBridge {
    type Command = AssistantCommand;
    type Out = AssistantParams;

    fn of(&self, file: &ShellFile) -> AssistantParams {
        assistant_params(&file.assistant)
    }

    fn command(out: AssistantParams) -> AssistantCommand {
        AssistantCommand::Params(out)
    }
}

#[cfg(test)]
mod tests {
    use shell_model::assistant::{AssistantCommand, AssistantParams};
    use shell_settings::ShellFile;

    use super::AssistantBridge;
    use crate::policy::Policy;

    #[test]
    fn the_params_follow_the_keys_and_travel_as_the_services_command() {
        let defaults = AssistantBridge.of(&ShellFile::default());
        assert_eq!(defaults, AssistantParams::default());
        let mut file = ShellFile::default();
        file.assistant.agent = "claude".to_owned();
        let out = AssistantBridge.of(&file);
        assert_eq!(out.agent, "claude");
        assert_eq!(
            AssistantBridge::command(out.clone()),
            AssistantCommand::Params(out)
        );
    }
}
