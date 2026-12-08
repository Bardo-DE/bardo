//! Whether the offered protocols can carry a command.

use crate::command::{CommandRoute, DesktopCommand};
use crate::protocol::{Protocol, ProtocolSet};

/// What a window command needs: its model and the ext list that names windows.
const BARDO_WINDOW: &[Protocol] = &[Protocol::BardoDesktop, Protocol::ExtForeignToplevelList];
/// What an app or Space command needs.
const DESKTOP: &[Protocol] = &[Protocol::BardoDesktop];
/// What a shell command needs: bound only by a client that holds the shell role.
const BARDO_SHELL: &[Protocol] = &[Protocol::BardoShell];

/// The protocols `command` needs, all of them.
///
/// The plain window commands (`Activate`, `Close`, `Minimise`, ...) go to
/// `bardo_desktop_window_v1`; the minimise target goes to `bardo_shell_v1`.
///
/// ```
/// use desktop_client::{DesktopCommand, Protocol, ToplevelKey, requires};
///
/// let close = DesktopCommand::Close(ToplevelKey::new(1));
/// assert!(requires(&close).contains(&Protocol::BardoDesktop));
/// ```
#[must_use]
pub fn requires(command: &DesktopCommand) -> &'static [Protocol] {
    use Protocol::{
        BardoShell, ExtImageCopyCapture, ExtOutputImageCaptureSource, ExtWorkspace,
        WlrOutputManagement,
    };
    match command.route() {
        CommandRoute::Toplevel | CommandRoute::BardoWindow => BARDO_WINDOW,
        CommandRoute::MinimiseTarget | CommandRoute::BardoShell => BARDO_SHELL,
        CommandRoute::Workspace => &[ExtWorkspace],
        CommandRoute::Output => &[WlrOutputManagement],
        CommandRoute::Capture => match command {
            DesktopCommand::CaptureOutput(request) if request.space.is_some() => {
                &[ExtImageCopyCapture, BardoShell]
            }
            _ => &[ExtImageCopyCapture, ExtOutputImageCaptureSource],
        },
        CommandRoute::BardoDesktop => DESKTOP,
    }
}

/// The first protocol `command` needs that `offered` lacks.
#[must_use]
pub fn missing(offered: &ProtocolSet, command: &DesktopCommand) -> Option<Protocol> {
    requires(command)
        .iter()
        .copied()
        .find(|p| !offered.contains(*p))
}

/// Whether `offered` carries `command`.
///
/// The compositor may still refuse at run time (a workspace that lacks the ability, a closed
/// toplevel); this answers the protocol question. Whether this client bound `bardo_shell_v1` is the caller's choice, not the offer's; see
/// `admit`.
#[must_use]
pub fn supports(offered: &ProtocolSet, command: &DesktopCommand) -> bool {
    missing(offered, command).is_none()
}
