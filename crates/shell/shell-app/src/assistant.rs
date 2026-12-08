//! The assistant from the daemon's side: what a summon finds focused, the three verbs of
//! `bardo-shell assistant`, and the launcher effects the summon's machine asks for.
//!
//! The machines themselves run in the assistant service (`shell_services::assistant`); this is the
//! host thread's part, which owns the outputs and the launcher link.
//!
//! A summon's launcher effects come off the service on a channel and are handed to the host
//! thread as [`ShellMsg::Summon`], which [`apply`] carries out on the launcher link: open the
//! panel in assistant mode over the focused output, switch the open panel's mode in place, or
//! close it. The launcher closing, by whatever means, is told back to the service so the summon
//! returns to rest.

use layer_shell_host::HostHandle;
use shell_ipc::response::Response;
use shell_ipc::show::AssistantRequest;
use shell_launcher_ui::Launcher;
use shell_model::assistant::{AssistantCommand, FocusFacts, SummonOut};
use shell_model::service::Control;
use shell_ui_kit::links::{LauncherLink, Reveal};
use shell_ui_kit::services::Services;
use tokio::runtime::Handle;
use tokio::sync::mpsc::UnboundedReceiver;

use crate::daemon::msg::ShellMsg;
use crate::ipc::dispatch::{Reach, sent};
use crate::outputs::Outputs;

/// What is focused now: the active window and the panel.
#[must_use]
pub fn focus_of(services: &Services, launcher: &LauncherLink) -> FocusFacts {
    let toplevels = services.windows.state.borrow();
    FocusFacts {
        window: toplevels.toplevels.active().map(|window| window.key),
        launcher: match launcher.now() {
            Reveal::Revealed(opening) => Some(opening.mode),
            Reveal::Hidden { .. } => None,
        },
    }
}

/// Answer `bardo-shell assistant ...`: tell the service, which decides.
#[must_use]
pub fn dispatch(reach: &Reach, request: AssistantRequest) -> Response {
    let focus = || focus_of(reach.services, &reach.links.launcher);
    let command = match request {
        AssistantRequest::Tap => AssistantCommand::Tap(focus()),
        AssistantRequest::Summon => AssistantCommand::Summon(focus()),
        AssistantRequest::Dismiss => AssistantCommand::Dismiss,
    };
    sent(reach.services.assistant.control.send(command), "assistant")
}

/// Carry out one launcher effect of a summon on the host thread.
pub fn apply(outputs: &Outputs, services: &Services, launcher: &LauncherLink, out: &SummonOut) {
    match *out {
        SummonOut::OpenLauncher { mode, .. } => {
            if let Some(output) = outputs.open_on::<Launcher>(services) {
                launcher.open_in(output, String::new(), mode);
            }
        }
        SummonOut::SwitchLauncher(mode) => launcher.switch_mode(mode),
        SummonOut::CloseLauncher => launcher.close(),
    }
}

/// Hand each launcher effect the service asks for to the host thread, and tell the service when
/// the panel closes (however it was closed).
pub fn spawn_follower(
    rt: &Handle,
    host: HostHandle<ShellMsg>,
    mut summons: UnboundedReceiver<SummonOut>,
    launcher: &LauncherLink,
    assistant: Control<AssistantCommand>,
) {
    rt.spawn(async move {
        while let Some(out) = summons.recv().await {
            if host.send(ShellMsg::Summon(out)).is_err() {
                return;
            }
        }
    });
    let mut shown = launcher.subscribe();
    rt.spawn(async move {
        let mut was_open = shown.borrow().opening().is_some();
        while shown.changed().await.is_ok() {
            let is_open = shown.borrow().opening().is_some();
            if was_open && !is_open && assistant.send(AssistantCommand::LauncherClosed).is_err() {
                return;
            }
            was_open = is_open;
        }
    });
}
