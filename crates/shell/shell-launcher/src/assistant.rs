//! What a row of the assistant's conversation asks the daemon to do.

use serde::{Deserialize, Serialize};

/// What choosing a row of the assistant's conversation does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "v", rename_all = "snake_case")]
pub enum AssistantAct {
    /// Send the prompt.
    Send {
        /// What was typed.
        prompt: String,
    },
    /// Stop what the agent is doing.
    Stop,
    /// Answer the agent's question with one of its options.
    Answer {
        /// The question, by the agent's id for it.
        request: String,
        /// The option, by the agent's id for it.
        option: String,
    },
}

#[cfg(test)]
mod tests {
    use super::AssistantAct;

    /// Every form's wire text, pinned: the daemon and the panel agree on these.
    #[test]
    fn every_act_has_a_pinned_wire_form_and_round_trips() {
        let cases: Vec<(AssistantAct, &str)> = vec![
            (
                AssistantAct::Send {
                    prompt: "tidy the desktop".to_owned(),
                },
                r#"{"kind":"send","v":{"prompt":"tidy the desktop"}}"#,
            ),
            (AssistantAct::Stop, r#"{"kind":"stop"}"#),
            (
                AssistantAct::Answer {
                    request: "r1".to_owned(),
                    option: "allow".to_owned(),
                },
                r#"{"kind":"answer","v":{"request":"r1","option":"allow"}}"#,
            ),
        ];
        for (act, wire) in cases {
            let written = serde_json::to_string(&act).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(written, wire, "{act:?}");
            let read: AssistantAct = serde_json::from_str(wire).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(read, act, "{wire}");
        }
    }
}
