//! What the agent says, as the screen keeps it: the JSON of one `SessionUpdate` or one
//! `RequestPermissionRequest` of the agent client protocol, read with the protocol's own schema
//! types and cut down to the model's `Change` and `Permission`.

use agent_client_protocol::schema::v1::{
    ContentBlock, ContentChunk, PermissionOptionKind, PlanEntryStatus, RequestPermissionRequest,
    SessionUpdate, ToolCall, ToolCallStatus,
};
use shell_model::assistant::{
    Change, Permission, PermissionOption, PlanItem, PlanStatus, ToolCall as Call, ToolStatus,
};

use crate::call_error::CallError;

/// The change one update makes, `None` for an update the panel does not show (the person's own
/// words coming back, the agent's command list, its usage).
pub(super) fn change_of(json: &str) -> Result<Option<Change>, CallError> {
    let update: SessionUpdate = serde_json::from_str(json)?;
    Ok(match update {
        SessionUpdate::AgentMessageChunk(chunk) => text_of(&chunk).map(Change::Said),
        SessionUpdate::AgentThoughtChunk(chunk) => text_of(&chunk).map(Change::Thought),
        SessionUpdate::ToolCall(call) => Some(Change::Tool(call_of(&call))),
        SessionUpdate::ToolCallUpdate(update) => Some(Change::ToolMoved {
            id: update.tool_call_id.0.to_string(),
            title: update.fields.title,
            status: update.fields.status.map(status_of),
        }),
        SessionUpdate::Plan(plan) => Some(Change::Plan(
            plan.entries
                .into_iter()
                .map(|entry| PlanItem {
                    text: entry.content,
                    status: match entry.status {
                        PlanEntryStatus::InProgress => PlanStatus::Running,
                        PlanEntryStatus::Completed => PlanStatus::Done,
                        _ => PlanStatus::Pending,
                    },
                })
                .collect(),
        )),
        _ => None,
    })
}

/// The question a request asks, named by `request`, the id the answer goes back under.
pub(super) fn permission_of(request: &str, json: &str) -> Result<Permission, CallError> {
    let asked: RequestPermissionRequest = serde_json::from_str(json)?;
    Ok(Permission {
        request: request.to_owned(),
        title: asked.tool_call.fields.title.unwrap_or_default(),
        options: asked
            .options
            .into_iter()
            .map(|option| PermissionOption {
                id: option.option_id.0.to_string(),
                label: option.name,
                allows: matches!(
                    option.kind,
                    PermissionOptionKind::AllowOnce | PermissionOptionKind::AllowAlways
                ),
            })
            .collect(),
    })
}

fn text_of(chunk: &ContentChunk) -> Option<String> {
    match &chunk.content {
        ContentBlock::Text(text) => Some(text.text.clone()),
        _ => None,
    }
}

fn call_of(call: &ToolCall) -> Call {
    Call {
        id: call.tool_call_id.0.to_string(),
        title: call.title.clone(),
        status: status_of(call.status),
    }
}

fn status_of(status: ToolCallStatus) -> ToolStatus {
    match status {
        ToolCallStatus::InProgress => ToolStatus::Running,
        ToolCallStatus::Completed => ToolStatus::Done,
        ToolCallStatus::Failed => ToolStatus::Failed,
        _ => ToolStatus::Pending,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(json: &str) -> Option<Change> {
        change_of(json).unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn the_agents_words_and_thoughts_are_text() {
        let said =
            r#"{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"Hi"}}"#;
        let thought =
            r#"{"sessionUpdate":"agent_thought_chunk","content":{"type":"text","text":"hm"}}"#;
        assert_eq!(change(said), Some(Change::Said("Hi".to_owned())));
        assert_eq!(change(thought), Some(Change::Thought("hm".to_owned())));
    }

    #[test]
    fn what_the_person_said_and_other_updates_are_not_shown() {
        let echoed =
            r#"{"sessionUpdate":"user_message_chunk","content":{"type":"text","text":"x"}}"#;
        let image = r#"{"sessionUpdate":"agent_message_chunk","content":{"type":"image","data":"","mimeType":"image/png"}}"#;
        assert_eq!(change(echoed), None);
        assert_eq!(change(image), None);
    }

    #[test]
    fn a_tool_call_starts_and_moves() {
        let began = r#"{"sessionUpdate":"tool_call","toolCallId":"t1","title":"Read a file","status":"in_progress"}"#;
        let moved =
            r#"{"sessionUpdate":"tool_call_update","toolCallId":"t1","status":"completed"}"#;
        assert_eq!(
            change(began),
            Some(Change::Tool(Call {
                id: "t1".to_owned(),
                title: "Read a file".to_owned(),
                status: ToolStatus::Running,
            }))
        );
        assert_eq!(
            change(moved),
            Some(Change::ToolMoved {
                id: "t1".to_owned(),
                title: None,
                status: Some(ToolStatus::Done),
            })
        );
    }

    #[test]
    fn a_plan_is_a_checklist() {
        let plan = r#"{"sessionUpdate":"plan","entries":[
            {"content":"one","priority":"high","status":"completed"},
            {"content":"two","priority":"low","status":"pending"}]}"#;
        assert_eq!(
            change(plan),
            Some(Change::Plan(vec![
                PlanItem {
                    text: "one".to_owned(),
                    status: PlanStatus::Done,
                },
                PlanItem {
                    text: "two".to_owned(),
                    status: PlanStatus::Pending,
                },
            ]))
        );
    }

    #[test]
    fn a_question_offers_the_options_the_agent_gave() {
        let ask = r#"{"sessionId":"s1","toolCall":{"toolCallId":"t1","title":"Delete a file"},
            "options":[{"optionId":"yes","name":"Allow","kind":"allow_once"},
                       {"optionId":"no","name":"Reject","kind":"reject_once"}]}"#;
        let asked = permission_of("r1", ask).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(asked.request, "r1");
        assert_eq!(asked.title, "Delete a file");
        assert_eq!(
            asked
                .options
                .iter()
                .map(|o| (o.id.as_str(), o.allows))
                .collect::<Vec<_>>(),
            vec![("yes", true), ("no", false)]
        );
    }

    #[test]
    fn text_that_is_not_an_update_is_an_error() {
        assert!(change_of("not json").is_err());
    }
}
