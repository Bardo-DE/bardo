//! The stage over the shipped mapping: what the keyboard delivers for what the person typed.

use super::*;
use crate::input::PortalSessionId;
use key_remap_core::ConfigSource;
use std::time::Duration;

const APPLE: DeviceId = DeviceId(1);
const PC: DeviceId = DeviceId(2);
const AT: Mono = Mono(Duration::from_millis(7));

fn name(text: &str) -> ProfileName {
    ProfileName::parse(text).expect("a profile name")
}

fn code(key: &str) -> KeyCode {
    KeyCode(u32::from(
        key_types::KeyCode::named(key)
            .unwrap_or_else(|| panic!("no key named {key:?}"))
            .code(),
    ))
}

fn on(device: DeviceId, origin: Origin, key: &str, edge: PressEdge) -> InputEvent {
    key_event(origin, device, AT, code(key), edge)
}

/// What came out, as `+key` and `-key`, each checked to be on the one device with the origin
/// and the instant of the key that caused it.
fn render(events: &[InputEvent]) -> String {
    events
        .iter()
        .map(|event| {
            let InputKind::Key { code, edge } = &event.kind else {
                panic!("not a key: {event:?}");
            };
            let sign = if *edge == PressEdge::Press { '+' } else { '-' };
            let key = key_types::KeyCode::from_code(u16::try_from(code.0).expect("a key code"));
            format!("{sign}{}", key.name())
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A stage with an Apple keyboard (1) and a PC keyboard (2), and what the person types on it.
struct Rig {
    stage: KeyRemap,
    profile: ProfileName,
}

impl Rig {
    fn new() -> Rig {
        let mut stage = KeyRemap::default();
        stage.plugged(
            APPLE,
            Keyboard {
                name: "Apple Internal Keyboard".to_owned(),
                vendor: 0x05ac,
                product: 0x0343,
            },
        );
        stage.plugged(
            PC,
            Keyboard {
                name: "Generic Keyboard".to_owned(),
                vendor: 0x046d,
                product: 0xc31c,
            },
        );
        Rig {
            stage,
            profile: ProfileName::default_profile(),
        }
    }

    fn wanting(&mut self, profile: &str) {
        self.profile = name(profile);
    }

    fn send(&mut self, event: &InputEvent) -> Vec<InputEvent> {
        let events = self.stage.key(event, &self.profile);
        for out in &events {
            if out.device == REMAPPED_DEVICE {
                assert_eq!(out.origin, event.origin, "{out:?}");
                assert_eq!(out.at, event.at, "{out:?}");
            }
        }
        events
    }

    fn type_on(&mut self, device: DeviceId, steps: &str) -> Vec<String> {
        steps
            .split_whitespace()
            .map(|step| {
                let (edge, key) = step.split_at(1);
                let edge = if edge == "+" {
                    PressEdge::Press
                } else {
                    PressEdge::Release
                };
                let event = on(device, Origin::Physical(DeviceClass::Keyboard), key, edge);
                render(&self.send(&event))
            })
            .collect()
    }

    fn press(&mut self, device: DeviceId, key: &str) -> Vec<InputEvent> {
        let event = on(device, hand(), key, PressEdge::Press);
        self.send(&event)
    }

    fn release(&mut self, device: DeviceId, key: &str) -> Vec<InputEvent> {
        let event = on(device, hand(), key, PressEdge::Release);
        self.send(&event)
    }
}

#[test]
fn command_c_is_control_c_and_every_key_is_written_on_the_one_device() {
    let mut rig = Rig::new();
    let steps = rig.type_on(APPLE, "+leftmeta +c -c -leftmeta");
    assert_eq!(steps, ["+leftctrl", "+c", "-c", "-leftctrl"]);
    let out = rig.press(APPLE, "leftmeta");
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].device, REMAPPED_DEVICE);
    assert_eq!(out[0].origin, hand());
}

#[test]
fn the_profile_wanted_when_a_key_arrives_is_the_one_it_is_mapped_with() {
    let mut rig = Rig::new();
    rig.wanting("terminal");
    assert_eq!(
        rig.type_on(APPLE, "+leftmeta +c -c -leftmeta"),
        ["+leftctrl", "+leftshift +c", "-c -leftshift", "-leftctrl"]
    );
    // The focus moves to a normal app with Command still held: the next key follows at once.
    let mut rig = Rig::new();
    rig.wanting("terminal");
    assert_eq!(rig.type_on(APPLE, "+leftmeta"), ["+leftctrl"]);
    rig.wanting("default");
    assert_eq!(
        rig.type_on(APPLE, "+c -c -leftmeta"),
        ["+c", "-c", "-leftctrl"]
    );
}

#[test]
fn two_keyboards_have_their_own_layouts_and_the_config_can_name_one() {
    let mut rig = Rig::new();
    // On a PC keyboard the key beside the space bar is Alt, and it is Command.
    assert_eq!(
        rig.type_on(PC, "+leftalt -leftalt"),
        ["+leftctrl", "-leftctrl"]
    );
    assert_eq!(
        rig.type_on(APPLE, "+leftalt -leftalt"),
        ["+leftalt", "-leftalt"]
    );
    let (layer, warnings) = ConfigLayer::parse(
        "[[device]]\nmatch = \"Generic Keyboard\"\nlayout = \"apple\"\n",
        ConfigSource::System,
    );
    assert_eq!(warnings, []);
    assert_eq!(rig.stage.system_changed(layer), []);
    assert_eq!(
        rig.type_on(PC, "+leftalt -leftalt"),
        ["+leftalt", "-leftalt"]
    );
}

#[test]
fn only_a_physical_keyboards_keys_are_mapped() {
    let mut rig = Rig::new();
    let unmapped = [
        Origin::Virtual(DeviceClass::Keyboard),
        Origin::Remote(PortalSessionId(3)),
        Origin::Feed,
        Origin::Test,
        Origin::Physical(DeviceClass::Pointer),
    ];
    for origin in unmapped {
        let event = on(APPLE, origin, "leftmeta", PressEdge::Press);
        assert_eq!(rig.stage.key(&event, &rig.profile), [event], "{origin:?}");
    }
    let button = InputEvent {
        origin: hand(),
        device: APPLE,
        at: AT,
        kind: InputKind::Button {
            button: crate::input::ButtonCode(0x110),
            edge: PressEdge::Press,
        },
    };
    assert_eq!(rig.stage.key(&button, &rig.profile), [button]);
    let own = on(REMAPPED_DEVICE, hand(), "leftctrl", PressEdge::Press);
    assert_eq!(rig.stage.key(&own, &rig.profile), [own], "its own output");
    let stranger = on(DeviceId(9), hand(), "leftmeta", PressEdge::Press);
    assert_eq!(
        rig.stage.key(&stranger, &rig.profile),
        [stranger],
        "a keyboard nobody named is not mapped"
    );
}

#[test]
fn an_unplugged_keyboard_releases_what_it_wrote_and_nothing_more() {
    let mut rig = Rig::new();
    assert_eq!(
        rig.type_on(APPLE, "+leftmeta +left"),
        ["+leftctrl", "-leftctrl +home"]
    );
    assert_eq!(render(&rig.stage.unplugged(APPLE, AT)), "-home");
    // The keyboard is gone from the stage: whatever else arrives from it is not mapped.
    assert_eq!(
        rig.type_on(APPLE, "-left -leftmeta"),
        ["-left", "-leftmeta"]
    );
}

#[test]
fn release_all_writes_the_releases_once() {
    let mut rig = Rig::new();
    rig.type_on(APPLE, "+leftmeta +left");
    assert_eq!(render(&rig.stage.release_all(AT)), "-home");
    assert_eq!(render(&rig.stage.release_all(AT)), "");
    assert_eq!(rig.type_on(APPLE, "-left -leftmeta"), ["", ""]);
}

#[test]
fn the_escape_chord_pauses_the_mapping_and_keys_pass_through_until_it_resumes() {
    let mut rig = Rig::new();
    assert_eq!(rig.type_on(APPLE, "+leftshift"), ["+leftshift"]);
    assert_eq!(rig.type_on(APPLE, "+rightshift"), [""]);
    // Esc completes the chord: the Shift written is released, Esc itself is not written.
    assert_eq!(rig.type_on(APPLE, "+esc"), ["-leftshift"]);
    assert!(rig.stage.paused());
    assert_eq!(rig.stage.take_notes(), [Note::Paused(true)]);
    // Paused, a key is the keyboard's own, on its own device.
    let out = rig.press(APPLE, "leftmeta");
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].device, APPLE);
    assert_eq!(
        out[0].kind,
        InputKind::Key {
            code: code("leftmeta"),
            edge: PressEdge::Press,
        }
    );
    // The chord again resumes, and the Esc that did it is not delivered.
    assert_eq!(rig.type_on(APPLE, "-esc +esc"), ["-esc", ""]);
    assert!(!rig.stage.paused());
    assert_eq!(rig.stage.take_notes(), [Note::Paused(false)]);
}

#[test]
fn a_key_that_passed_while_paused_is_released_the_way_it_went_after_the_mapping_resumes() {
    let mut rig = Rig::new();
    rig.type_on(APPLE, "+leftshift +rightshift +esc");
    let down = rig.press(APPLE, "a");
    assert_eq!(down[0].device, APPLE);
    rig.stage.resume();
    assert!(!rig.stage.paused());
    let up = rig.release(APPLE, "a");
    assert_eq!(up.len(), 1);
    assert_eq!(up[0].device, APPLE, "the release goes where the press went");
    // A key pressed after the resume is mapped again.
    assert_eq!(rig.type_on(APPLE, "+leftmeta"), ["+leftctrl"]);
}

#[test]
fn release_all_lets_go_of_the_keys_that_passed_while_paused() {
    let mut rig = Rig::new();
    rig.type_on(APPLE, "+leftshift +rightshift +esc");
    rig.press(APPLE, "a");
    let released = rig.stage.release_all(AT);
    assert_eq!(released.len(), 1);
    assert_eq!(released[0].device, APPLE);
    assert_eq!(
        released[0].kind,
        InputKind::Key {
            code: code("a"),
            edge: PressEdge::Release
        }
    );
}

#[test]
fn a_profile_the_config_does_not_define_is_said_once_and_maps_as_default() {
    let mut rig = Rig::new();
    rig.wanting("mystery");
    assert_eq!(
        rig.type_on(APPLE, "+leftmeta -leftmeta +leftmeta"),
        ["+leftctrl", "-leftctrl", "+leftctrl"]
    );
    assert_eq!(
        rig.stage.take_notes(),
        [Note::Undefined(UnknownNotice::Undefined(name("mystery")))]
    );
    assert_eq!(rig.stage.take_notes(), []);
}

#[test]
fn the_persons_file_is_confined_and_a_missing_file_clears_it() {
    let mut rig = Rig::new();
    // A rule on a key pressed alone is cut from a person's own file: only a machine file may type for them.
    let cut = rig.stage.user_changed(Some(
        "[profile.default]\nrules = [{ when = \"capslock\", then = \"ctrl+space\" }]\n",
    ));
    assert_eq!(cut.len(), 1, "{cut:?}");
    assert_eq!(
        rig.type_on(APPLE, "+capslock -capslock"),
        ["+capslock", "-capslock"]
    );
    // A rule that needs Command stands.
    let kept = rig.stage.user_changed(Some(
        "[profile.default]\nrules = [{ when = \"command+j\", then = \"alt+z\" }]\n",
    ));
    assert_eq!(kept, []);
    assert_eq!(
        rig.type_on(APPLE, "+leftmeta +j"),
        ["+leftctrl", "-leftctrl +leftalt +z"]
    );
    rig.type_on(APPLE, "-j -leftmeta");
    assert_eq!(rig.stage.user_changed(None), []);
    assert_eq!(rig.type_on(APPLE, "+leftmeta +j"), ["+leftctrl", "+j"]);
}

#[test]
fn a_vendor_file_may_map_a_key_pressed_alone() {
    let mut rig = Rig::new();
    let (layer, warnings) = ConfigLayer::parse(
        "[profile.default]\nrules = [{ when = \"capslock\", then = \"ctrl+space\" }]\n",
        ConfigSource::Vendor,
    );
    assert_eq!(warnings, []);
    assert_eq!(rig.stage.vendor_changed(layer), []);
    let steps = rig.type_on(APPLE, "+capslock -capslock");
    assert!(steps[0].contains("+space"), "{steps:?}");
    assert!(!steps[0].contains("capslock"), "{steps:?}");
}
