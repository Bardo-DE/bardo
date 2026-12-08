//! What an external agent's calls are called, and how ACP's words map to ours.
//!
//! The calls the host makes for the agent are the actions of the `org.bardo.AcpAgent` pseudo-app
//! (`permission_core::acp_agent_action`).

use agent_client_protocol::schema::v1::ToolKind;
use permission_core::PermissionKind;

/// The permission kind an ACP tool kind is. Anything the protocol adds later is `other`.
#[must_use]
pub fn permission(kind: ToolKind) -> PermissionKind {
    match kind {
        ToolKind::Read => PermissionKind::Read,
        ToolKind::Edit => PermissionKind::Edit,
        ToolKind::Delete => PermissionKind::Delete,
        ToolKind::Move => PermissionKind::Move,
        ToolKind::Search => PermissionKind::Search,
        ToolKind::Execute => PermissionKind::Execute,
        ToolKind::Think => PermissionKind::Think,
        ToolKind::Fetch => PermissionKind::Fetch,
        ToolKind::SwitchMode => PermissionKind::SwitchMode,
        _ => PermissionKind::Other,
    }
}
