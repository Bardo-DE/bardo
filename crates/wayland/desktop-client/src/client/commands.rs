//! Sending a command.

use super::bardo_commands;
use super::capture;
use super::error::WireError;
use super::output;
use super::wire::Wire;
use crate::admit::admit;
use crate::command::{DesktopCommand, Ticket};
use crate::error::CommandError;
use crate::keys::{GroupKey, WorkspaceKey};
use crate::output::ConfigPurpose;

/// Checks `command` with `admit` (offered, and bound), resolves its keys against the handles
/// and sends it: to the Bardo objects, the workspace, output or capture request.
/// A key with no handle is `CommandError::Unknown…`; workspace requests are staged by the
/// compositor until `CommitWorkspaces`; a configuration is validated against the state first
/// and completed with every unmentioned enabled head.
pub(super) fn send(wire: &mut Wire, command: DesktopCommand) -> Result<Ticket, WireError> {
    admit(&wire.state.protocols, &wire.config, &command)?;
    match command {
        DesktopCommand::ApplyOutputs(config) => Ok(Ticket::Config(output::submit(
            wire,
            &config,
            ConfigPurpose::Apply,
        )?)),
        DesktopCommand::TestOutputs(config) => Ok(Ticket::Config(output::submit(
            wire,
            &config,
            ConfigPurpose::Test,
        )?)),
        DesktopCommand::CaptureOutput(request) => {
            Ok(Ticket::Capture(capture::start(wire, &request)?))
        }
        DesktopCommand::ActivateWorkspace(_)
        | DesktopCommand::DeactivateWorkspace(_)
        | DesktopCommand::AssignWorkspace { .. }
        | DesktopCommand::RemoveWorkspace(_)
        | DesktopCommand::CreateWorkspace { .. }
        | DesktopCommand::CommitWorkspaces => {
            workspace(wire, command)?;
            Ok(Ticket::Sent)
        }
        other => {
            bardo_commands::send(wire, other)?;
            Ok(Ticket::Sent)
        }
    }
}

fn workspace_handle(
    wire: &Wire,
    key: WorkspaceKey,
) -> Result<
    &wayland_protocols::ext::workspace::v1::client::ext_workspace_handle_v1::ExtWorkspaceHandleV1,
    CommandError,
> {
    wire.handles
        .workspaces
        .get(&key)
        .ok_or(CommandError::UnknownWorkspace(key))
}

fn group_handle(
    wire: &Wire,
    key: GroupKey,
) -> Result<
    &wayland_protocols::ext::workspace::v1::client::ext_workspace_group_handle_v1::ExtWorkspaceGroupHandleV1,
    CommandError,
>{
    wire.handles
        .groups
        .get(&key)
        .ok_or(CommandError::UnknownGroup(key))
}

/// The workspace commands (`ext-workspace-v1`); the compositor stages them until `commit`.
fn workspace(wire: &Wire, command: DesktopCommand) -> Result<(), CommandError> {
    match command {
        DesktopCommand::ActivateWorkspace(key) => workspace_handle(wire, key)?.activate(),
        DesktopCommand::DeactivateWorkspace(key) => workspace_handle(wire, key)?.deactivate(),
        DesktopCommand::RemoveWorkspace(key) => workspace_handle(wire, key)?.remove(),
        DesktopCommand::AssignWorkspace { workspace, group } => {
            workspace_handle(wire, workspace)?.assign(group_handle(wire, group)?);
        }
        DesktopCommand::CreateWorkspace { group, name } => {
            group_handle(wire, group)?.create_workspace(name);
        }
        DesktopCommand::CommitWorkspaces => {
            if let Some(manager) = &wire.handles.workspace_manager {
                manager.commit();
            }
        }
        _ => {}
    }
    Ok(())
}
