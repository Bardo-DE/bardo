//! Properties over every origin, target and use (the tables in `tests/input.rs` pin examples),
//! and the chord text.

use super::{
    Binding, BindingAction, Bindings, Chord, DesktopCommand, DeviceClass, InputTarget, InputUse,
    Origin, PortalSessionId, Refusal, reach, resolve,
};
use crate::ids::{ClientKey, LayerKey, WindowId};
use crate::lock::{LockHolder, LockState, LockSurfaces};
use crate::time::Mono;
use desktop_protocols::vocab::HeldMods;
use key_types::Keysym;
use proptest::prelude::*;
use std::time::Duration;

fn device_class() -> impl Strategy<Value = DeviceClass> {
    prop_oneof![
        Just(DeviceClass::Keyboard),
        Just(DeviceClass::Pointer),
        Just(DeviceClass::Touchpad),
        Just(DeviceClass::Tablet),
        Just(DeviceClass::Touch),
        Just(DeviceClass::Switch),
    ]
}

fn origin() -> impl Strategy<Value = Origin> {
    prop_oneof![
        device_class().prop_map(Origin::Physical),
        device_class().prop_map(Origin::Virtual),
        Just(Origin::Feed),
        any::<u64>().prop_map(|n| Origin::Remote(PortalSessionId(n))),
        Just(Origin::Test),
    ]
}

fn target() -> impl Strategy<Value = InputTarget> {
    prop_oneof![
        any::<u64>().prop_map(|n| InputTarget::Window(WindowId(n))),
        any::<u64>().prop_map(|n| InputTarget::Popup(WindowId(n))),
        any::<u64>().prop_map(|n| InputTarget::Layer(LayerKey(n))),
        Just(InputTarget::LockSurface),
        Just(InputTarget::Nothing),
    ]
}

fn use_() -> impl Strategy<Value = InputUse> {
    prop_oneof![
        Just(InputUse::Key),
        Just(InputUse::Press),
        Just(InputUse::Motion),
        Just(InputUse::Scroll),
        Just(InputUse::SystemGesture),
        Just(InputUse::Text),
    ]
}

fn lock() -> impl Strategy<Value = LockState> {
    prop_oneof![
        Just(LockState::Unlocked),
        Just(LockState::Locking {
            since: Mono(Duration::from_secs(1)),
            holder: LockHolder::Client(ClientKey(1)),
        }),
        Just(LockState::Locked {
            holder: LockHolder::Client(ClientKey(1)),
            surfaces: LockSurfaces::Pending,
        }),
        Just(LockState::Locked {
            holder: LockHolder::Client(ClientKey(1)),
            surfaces: LockSurfaces::Covering(Vec::new()),
        }),
        Just(LockState::LockedWithoutSurface {
            holder: LockHolder::Client(ClientKey(1))
        }),
    ]
}

fn is_locked(lock: &LockState) -> bool {
    !matches!(lock, LockState::Unlocked)
}

proptest! {
    #[test]
    fn a_locked_session_lets_only_physical_input_reach_the_lock_surface(
        origin in origin(), target in target(), use_ in use_(), lock in lock(),
    ) {
        let got = reach(&origin, &target, use_, &lock);
        if is_locked(&lock) && got.is_ok() {
            prop_assert!(origin.is_physical());
            prop_assert_eq!(target, InputTarget::LockSurface);
        }
        if is_locked(&lock) && !(origin.is_physical() && target == InputTarget::LockSurface) {
            prop_assert_eq!(got, Err(Refusal::Locked));
        }
    }

    #[test]
    fn a_feed_reaches_only_by_scroll_and_gesture(
        target in target(), use_ in use_(), lock in lock(),
    ) {
        let feed = Origin::Feed;
        let got = reach(&feed, &target, use_, &lock);
        if got.is_ok() {
            prop_assert!(matches!(use_, InputUse::Scroll | InputUse::SystemGesture));
        }
    }

    #[test]
    fn an_unlocked_physical_event_reaches_every_target(
        class in device_class(), target in target(), use_ in use_(),
    ) {
        let got = reach(&Origin::Physical(class), &target, use_, &LockState::Unlocked);
        prop_assert_eq!(got, Ok(()));
    }

    #[test]
    fn only_the_persons_hands_and_virtual_keyboards_fire_bindings(
        origin in origin(), mods in 0u32..64, key in any::<u32>(),
    ) {
        let chord = Chord { mods: HeldMods(mods), key: Keysym(key) };
        let bindings = Bindings(vec![Binding {
            chord,
            action: BindingAction::Desktop(DesktopCommand::QuitActive),
        }]);
        let want = origin.fires_bindings().then_some(BindingAction::Desktop(DesktopCommand::QuitActive));
        prop_assert_eq!(resolve(&bindings, &chord, &origin), want);
    }

    #[test]
    fn only_a_kernel_keyboard_switches_the_vt(origin in origin()) {
        prop_assert_eq!(origin.switches_vt(), matches!(origin, Origin::Physical(_)));
    }

    #[test]
    fn every_chord_reads_back_from_its_text(mods in 0u32..64, key in any::<u32>()) {
        let held = HeldMods(mods & !HeldMods::CAPS_LOCK.0);
        let chord = Chord { mods: held, key: Keysym(key) };
        prop_assert_eq!(Chord::parse(&chord.text()), Ok(chord));
    }
}

#[test]
fn caps_lock_is_not_part_of_a_chord_text() {
    let chord = Chord {
        mods: HeldMods::COMMAND.with(HeldMods::CAPS_LOCK),
        key: Keysym(0x61),
    };
    assert_eq!(chord.text(), "cmd+a");
}
