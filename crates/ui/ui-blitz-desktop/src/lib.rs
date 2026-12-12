//! Bardo's desktop integration for the renderer in `ui-blitz`, which reads no desktop itself.
//! [`Desktop`] is the [`DesktopHost`] an app of ours installs, and [`install`] is the one call that
//! does it:
//!
//! - activation: a window is raised with an xdg-activation token on the app's own Wayland
//!   connection (`activation`), the only way to raise a Wayland window that exists;
//! - the window frame: on a compositor that offers our `bardo_window_v1`, the compositor draws the
//!   shadow and clips the corners at the radius of the window's own edge (`frame`);
//! - the keymap: the shortcut settings of the running desktop, kdeglobals on Plasma and the dconf
//!   database on GNOME, both watched ([`system_key_source`]).
//!
//! The Wayland parts exist on Linux only; elsewhere the host raises nothing and tells the
//! compositor nothing, and the keymap is as the platform's settings give it.

#[cfg(target_os = "linux")]
mod activation;
#[cfg(target_os = "linux")]
mod frame;
mod keymap_detect;

use keymap::Platform;
use std::sync::Arc;
use ui_blitz::AppConfig;
use ui_blitz::desktop::{DesktopHost, HostError, WindowFrame};
use ui_components::keys::KeySource;
use winit_core::window::Window;

pub use keymap_detect::system_key_source;

/// Bardo's desktop, as a [`DesktopHost`].
#[derive(Debug, Clone, Copy, Default)]
pub struct Desktop;

/// `config` with [`Desktop`] installed: the call an app of ours makes before it launches.
#[must_use]
pub fn install(config: AppConfig) -> AppConfig {
    config.with_desktop(Arc::new(Desktop))
}

impl DesktopHost for Desktop {
    #[cfg(target_os = "linux")]
    fn activate(&self, window: &dyn Window, token: &str) -> Result<(), HostError> {
        use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
        let adopted = wayland_raw_handle::adopt(window.display_handle()?, window.window_handle()?)?;
        Ok(activation::activate(&adopted, token)?)
    }

    #[cfg(not(target_os = "linux"))]
    fn activate(&self, _window: &dyn Window, _token: &str) -> Result<(), HostError> {
        Err("xdg-activation needs Linux".into())
    }

    #[cfg(target_os = "linux")]
    fn window_frame(&self, window: &dyn Window) -> Result<Option<Box<dyn WindowFrame>>, HostError> {
        use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
        let adopted = wayland_raw_handle::adopt(window.display_handle()?, window.window_handle()?)?;
        Ok(frame::attach(&adopted, window)?.map(|told| Box::new(told) as Box<dyn WindowFrame>))
    }

    #[cfg(not(target_os = "linux"))]
    fn window_frame(
        &self,
        _window: &dyn Window,
    ) -> Result<Option<Box<dyn WindowFrame>>, HostError> {
        Ok(None)
    }

    fn key_source(&self, platform: Platform, var: &dyn Fn(&str) -> Option<String>) -> KeySource {
        system_key_source(platform, &var)
    }
}
