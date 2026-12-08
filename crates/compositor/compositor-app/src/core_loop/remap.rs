//! The key remap stage in the loop: the person's own keys go through `compositor_core`'s
//! [`KeyRemap`](compositor_core::input::remap::KeyRemap) on their way to the keyboard, with the
//! profile the keyboard target wants at that moment, and the stage hears which keyboards come
//! and go and when the session lets go of the keys.
//!
//! The model and the idle machine have already heard the key the person pressed (`feed`); the
//! keyboard delivers what the mapping makes of it. The layers the mapping runs with are read and
//! followed by [`crate::key_remap`].

use super::deliver::deliver;
use crate::state::State;
use compositor_backend::input::FedDevice;
use compositor_core::DeviceId;
use compositor_core::input::remap::{Keyboard, Note};
use compositor_core::input::{DeviceClass, InputEvent};

/// `event` as the keyboard delivers it: the keys the mapping makes of it.
pub(super) fn keys(state: &mut State, event: &InputEvent) -> Vec<InputEvent> {
    let wanted = state.core.model.keyboard_profile();
    let mapped = state.core.remap.key(event, &wanted);
    say(state);
    mapped
}

/// A device appeared on the seat. A hardware keyboard is one the mapping is for; a stand-in
/// (a fake, a window standing in for a seat) and every other kind of device are not.
pub(super) fn appeared(state: &mut State, device: &FedDevice) {
    if let (DeviceClass::Keyboard, Some(ids)) = (device.class, device.hardware) {
        state.core.remap.plugged(
            device.id,
            Keyboard {
                name: device.name.0.clone(),
                vendor: ids.vendor,
                product: ids.product,
            },
        );
    }
}

/// A device went away: what its keys wrote is released.
pub(super) fn gone(state: &mut State, device: DeviceId) {
    let at = state.clock.now();
    let released = state.core.remap.unplugged(device, at);
    deliver_all(state, &released);
}

/// The session locked, left the seat or is stopping: every key the stage holds is let go.
pub(crate) fn release_all(state: &mut State) {
    let at = state.clock.now();
    let released = state.core.remap.release_all(at);
    deliver_all(state, &released);
}

/// Delivers the keys the stage wrote on its own, not for a key that came in.
fn deliver_all(state: &mut State, events: &[InputEvent]) {
    for event in events {
        deliver(state, event);
    }
    say(state);
}

/// Says what the stage asks to be said: a pause, a profile the config lacks.
fn say(state: &mut State) {
    for note in state.core.remap.take_notes() {
        match note {
            Note::Paused(true) => {
                tracing::warn!("key mapping is paused: both Shift keys and Esc again start it");
            }
            Note::Paused(false) => tracing::info!("key mapping is running again"),
            Note::Undefined(notice) => tracing::warn!(%notice, "key mapping profile"),
        }
    }
}
