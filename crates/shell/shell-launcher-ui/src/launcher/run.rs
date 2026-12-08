//! Carrying out a [`LauncherEffect`]: the effects end of choosing a row. A settings launch
//! asks the compositor for an activation token first, from the panel while it is still mapped,
//! so the app can take focus (the same two steps as the daemon's `shell_app::launch`, which a
//! surface cannot reach). The insertion into the field is the panel's own (`events.rs`).

use layer_shell_hooks::SurfaceHandle;
use layer_shell_types::OutputId;
use shell_launcher::AssistantAct;
use shell_model::assistant::AssistantCommand;
use shell_model::clipboard::ClipboardCommand;
use shell_model::launch::{LaunchCommand, OpenRequest};
use shell_model::service::ServiceGoneError;
use shell_ui_kit::services::Services;

use crate::launcher::activate::LauncherEffect;
use shell_ui_kit::links::{ActionLink, Origin};

/// Where an effect is carried out from: the panel's surface (a launch's token), its output
/// and the link an action of the shell is asked on (the daemon asks first, picks the output and
/// fetches the token).
#[derive(Clone)]
pub struct EffectFrom {
    pub surface: Option<SurfaceHandle>,
    pub output: OutputId,
    pub actions: Option<ActionLink>,
}

/// What an open is launched through: the token names it, as a launch names its app.
const OPENER: &str = "xdg-open";

/// Do `effect` with `services`, from `from`.
pub async fn run_effect(
    effect: LauncherEffect,
    from: &EffectFrom,
    services: &Services,
) -> Result<(), ServiceGoneError> {
    match effect {
        LauncherEffect::Launch { app, action } => {
            shell_ui_kit::surface::launch_with_token(
                from.surface.as_ref(),
                &services.launch.control,
                app,
                action,
                Vec::new(),
            )
            .await
        }
        LauncherEffect::Open(target) => {
            // A token named for a launch lives long enough for a slow app's first window (the
            // compositor's launch reach); the handler is xdg-open's pick, so the opener is named.
            let token =
                shell_ui_kit::surface::token_from(from.surface.as_ref(), Some(OPENER.to_owned()))
                    .await;
            services
                .launch
                .control
                .send(LaunchCommand::Open(OpenRequest { target, token }))
        }
        LauncherEffect::OpenSettings(link) => {
            shell_ui_kit::surface::open_settings_with_token(
                from.surface.as_ref(),
                &services.launch.control,
                link,
            )
            .await
        }
        LauncherEffect::SetClipboard(entry) => services
            .clipboard
            .control
            .send(ClipboardCommand::Offer(entry)),
        LauncherEffect::ForgetClipboard(entry) => services
            .clipboard
            .control
            .send(ClipboardCommand::Forget(entry)),
        LauncherEffect::Copy(text) => {
            if let Some(surface) = &from.surface {
                surface.copy_text(text);
            }
            Ok(())
        }
        LauncherEffect::Do(action) => {
            match &from.actions {
                Some(actions) => {
                    actions.do_it(action, Origin::of(from.surface.as_ref(), from.output));
                }
                None => eprintln!("bardo-shell: launcher: no daemon here to do {action:?}"),
            }
            Ok(())
        }
        LauncherEffect::Intent(call) => services
            .assistant
            .control
            .send(AssistantCommand::Perform(call)),
        LauncherEffect::Assistant(act) => services.assistant.control.send(match act {
            AssistantAct::Send { prompt } => AssistantCommand::Prompt(prompt),
            AssistantAct::Stop => AssistantCommand::Stop,
            AssistantAct::Answer { request, option } => {
                AssistantCommand::Answer { request, option }
            }
        }),
        LauncherEffect::ByRunner | LauncherEffect::Insert(_) | LauncherEffect::Nothing => Ok(()),
    }
}
