//! Who holds the keyboard: the lock, else a layer surface of the shell asking for it exclusively,
//! else an on-demand layer surface that has it (a shell panel that mapped above the windows with
//! nothing exclusive holding the keyboard, or any layer surface the person pressed), else the key
//! window. Another client's exclusive request is on-demand: it never outranks the key window by
//! itself (CASC-02).

use super::Model;
use crate::effect::KeyboardTarget;
use crate::layer::{KeyboardInteractivity, LayerLevel};
use crate::lock::{LockState, LockSurfaces};
use key_remap_core::ProfileName;

impl Model {
    /// Where keystrokes go now. While the session is locked that is the lock surface of the
    /// output the person is working on when the locker covers it (the key window's output, else
    /// the first lit one), else of the first output it covers, or nothing before it has
    /// covered one; windows and layers do not hear the keyboard until it is unlocked.
    pub fn keyboard_target(&self) -> KeyboardTarget {
        match &self.lock {
            LockState::Unlocked => self
                .exclusive_layer()
                .or_else(|| self.demanding_layer())
                .or_else(|| self.focus.key.map(KeyboardTarget::Window))
                .unwrap_or(KeyboardTarget::Nothing),
            LockState::Locked {
                surfaces: LockSurfaces::Covering(outputs),
                ..
            } => self
                .working_output()
                .filter(|working| outputs.contains(working))
                .or_else(|| outputs.first().cloned())
                .map_or(KeyboardTarget::Nothing, KeyboardTarget::LockSurface),
            LockState::Locking { .. }
            | LockState::Locked {
                surfaces: LockSurfaces::Pending,
                ..
            }
            | LockState::LockedWithoutSurface { .. } => KeyboardTarget::Nothing,
        }
    }

    /// The key remap profile the keyboard target wants now: the window's app's, from the table the
    /// shell sent; the shell's own for a layer surface of the shell and for the lock surface;
    /// `default` for anything else. Derived from who holds the keyboard each time it is asked, so
    /// the first key into a window just focused already has the profile of that window.
    #[must_use]
    pub fn keyboard_profile(&self) -> ProfileName {
        match self.keyboard_target() {
            KeyboardTarget::Window(window) => self
                .windows
                .get(&window)
                .map_or_else(ProfileName::default_profile, |window| {
                    self.key_profiles.for_app(window.claimed_id.as_str())
                }),
            KeyboardTarget::Layer(layer) => {
                if self.layers.get(&layer).is_some_and(|spec| spec.from_shell) {
                    self.key_profiles.for_shell()
                } else {
                    ProfileName::default_profile()
                }
            }
            KeyboardTarget::LockSurface(_) => self.key_profiles.for_shell(),
            KeyboardTarget::Nothing => ProfileName::default_profile(),
        }
    }

    /// The on-demand layer surface that holds the keyboard, if it is still mapped and still
    /// asks to take it on demand.
    fn demanding_layer(&self) -> Option<KeyboardTarget> {
        self.demand
            .filter(|key| {
                self.layers
                    .get(key)
                    .is_some_and(|spec| spec.granted_keyboard() == KeyboardInteractivity::OnDemand)
            })
            .map(KeyboardTarget::Layer)
    }

    /// The layer surface that holds the keyboard exclusively: among the shell's surfaces above
    /// the windows that ask for it, the highest level, the newest.
    pub(super) fn exclusive_layer(&self) -> Option<KeyboardTarget> {
        self.layers
            .iter()
            .filter(|(_, spec)| spec.granted_keyboard() == KeyboardInteractivity::Exclusive)
            .filter(|(_, spec)| matches!(spec.level, LayerLevel::Top | LayerLevel::Overlay))
            .max_by_key(|(key, spec)| (spec.level, **key))
            .map(|(key, _)| KeyboardTarget::Layer(*key))
    }
}
