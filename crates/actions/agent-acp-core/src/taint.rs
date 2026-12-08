//! Which thing put an agent session under the rule "after any file is served, a command asks and
//! offers no always".
//!
//! The router holds the taint itself (its labels decide); this is the host's typed record of the
//! first cause, so a later narrowing (taint by path, or only content the agent then uses in a
//! command) is a change to what counts here and to the label the performer gives, not a hunt
//! through string compares.
//!
//! What the agent says it did on its own is a display record, trusted for nothing: a tool call
//! it reports taints the session when it brings content in, and that is all it does.

use crate::names;
use agent_client_protocol::schema::v1::SessionUpdate;
use base_path::AbsPath;
use permission_core::PermissionKind;
use provenance::Source;

/// What caused it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaintSource {
    /// A file served to the agent through `fs/read_text_file`.
    Served(AbsPath),
    /// A tool call the agent reported having run itself that brings content in (a read, a search,
    /// a fetch, a command).
    Reported(PermissionKind),
}

/// Whether a tool call the agent reports brings untrusted content into the session.
#[must_use]
pub fn brings_content(kind: PermissionKind) -> bool {
    matches!(
        kind,
        PermissionKind::Read
            | PermissionKind::Search
            | PermissionKind::Fetch
            | PermissionKind::Execute
            | PermissionKind::Other
    )
}

/// The kind of content a tool call the agent reports brings in, when it brings any: the start of
/// a `tool_call` of a kind that reads, searches, fetches or runs. Nothing else the agent says
/// counts.
#[must_use]
pub fn brought_in(update: &SessionUpdate) -> Option<PermissionKind> {
    match update {
        SessionUpdate::ToolCall(call) => {
            let kind = names::permission(call.kind);
            brings_content(kind).then_some(kind)
        }
        _ => None,
    }
}

/// Where what a tainting kind brings in comes from: the network for a fetch, a file for the rest.
///
/// `None` for a kind that brings nothing in. The one rule behind both the host's record
/// ([`brings_content`]) and the label the performer gives a reported call.
#[must_use]
pub fn source(kind: PermissionKind) -> Option<Source> {
    match (brings_content(kind), kind) {
        (false, _) => None,
        (true, PermissionKind::Fetch) => Some(Source::Web),
        (true, _) => Some(Source::File),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_source_exists_exactly_for_the_kinds_that_taint() {
        for kind in PermissionKind::ALL {
            assert_eq!(source(kind).is_some(), brings_content(kind), "{kind:?}");
        }
        assert_eq!(source(PermissionKind::Fetch), Some(Source::Web));
        assert_eq!(source(PermissionKind::Read), Some(Source::File));
    }

    #[test]
    fn a_reported_tool_call_taints_by_its_kind_and_nothing_else_does() {
        use agent_client_protocol::schema::v1::{ContentBlock, ContentChunk, ToolCall, ToolKind};
        let call = |kind| SessionUpdate::ToolCall(ToolCall::new("t", "x").kind(kind));
        assert_eq!(
            brought_in(&call(ToolKind::Fetch)),
            Some(PermissionKind::Fetch)
        );
        assert_eq!(brought_in(&call(ToolKind::Edit)), None);
        let words = SessionUpdate::AgentMessageChunk(ContentChunk::new(ContentBlock::from("hi")));
        assert_eq!(brought_in(&words), None);
    }

    #[test]
    fn only_the_tools_that_bring_content_in_taint() {
        let tainting: Vec<PermissionKind> = PermissionKind::ALL
            .into_iter()
            .filter(|k| brings_content(*k))
            .collect();
        assert_eq!(
            tainting,
            [
                PermissionKind::Read,
                PermissionKind::Search,
                PermissionKind::Execute,
                PermissionKind::Fetch,
                PermissionKind::Other
            ]
        );
    }
}
