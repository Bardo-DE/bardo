//! The key remap stage: the Mac keyboard mapping, as a step every physical key edge takes
//! before the keys are delivered.
//!
//! One physical key edge goes in; none, one or several logical key edges come out (Command
//! becomes Control, Command+Left becomes Home, Command+Tab holds Alt while Command is held).
//! The stage wraps `key-remap-core`'s sans-IO `Remapper` the way a host does: it feeds it keys,
//! the profile the keyboard target wants, device unplugs and resets, and turns what it writes
//! back into [`InputEvent`]s. It reads no file and no clock; the layers it maps with arrive
//! as values ([`KeyRemap::vendor_changed`], [`KeyRemap::system_changed`] and
//! [`KeyRemap::user_changed`]) and time arrives in the events.
//!
//! - Only the keys of a keyboard the host named ([`KeyRemap::plugged`]: hardware the seat opened)
//!   are mapped, and only when their origin is the person's own hand ([`Origin::Physical`] of a
//!   [`DeviceClass::Keyboard`]); every other origin, a virtual or remote keyboard among them,
//!   passes untouched.
//! - Every mapped key is written on the one device [`REMAPPED_DEVICE`], with the origin and the
//!   instant of the key that caused it, so the held-key bookkeeping downstream sees one keyboard
//!   (two Command keys both become Control without clashing).
//! - While the escape chord (both Shifts, then Esc) has paused the mapping, keys pass unmapped.
//!   The release of a key that passed goes the same way after the mapping resumes, so no key
//!   is left held.

mod profiles;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};

use desktop_protocols::vocab::PressEdge;
use key_remap_core as remap;
use key_remap_core::{
    ConfigLayer, Edge, Layers, Layout, LayoutOverrides, OutEvent, Physical, ProfileName, Profiles,
    RemapInput, RemapOut, Remapper, UnknownNotice, Unknowns, Warning,
};

use super::{DeviceClass, InputEvent, InputKind, KeyCode, Origin};
use crate::ids::DeviceId;
use crate::time::Mono;

pub use profiles::KeyProfiles;

/// The device every mapped key is written on: below the ids of the protocol's virtual keyboards
/// (`0x8000_0000` up) and above any the backends count up to.
pub const REMAPPED_DEVICE: DeviceId = DeviceId(0x7fff_ffff);

/// What a keyboard says it is, for the layout it gets: the layout config picks a keyboard by its
/// ids or its exact name, and a vendor id says Apple for Apple keyboards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keyboard {
    /// The name the device reports.
    pub name: String,
    /// The USB or Bluetooth vendor id.
    pub vendor: u16,
    /// The USB or Bluetooth product id.
    pub product: u16,
}

/// Something about the mapping the host says once, in plain words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Note {
    /// The escape chord paused the mapping (`true`), or the mapping runs again (`false`).
    Paused(bool),
    /// The desktop asked for a profile the config does not define; `default` is used.
    Undefined(UnknownNotice),
}

/// The key remap stage and what it knows: the config layers in force, the profiles they
/// resolve to, the keyboards and the remapper's state.
#[derive(Debug, Clone)]
pub struct KeyRemap {
    layers: Layers,
    profiles: Profiles,
    overrides: LayoutOverrides,
    remapper: Remapper,
    keyboards: BTreeMap<DeviceId, Keyboard>,
    /// The profile the remapper was last told.
    focus: ProfileName,
    unknown: Unknowns,
    /// The keys that passed unmapped while the mapping was paused, whose releases pass too.
    passed: BTreeSet<(DeviceId, KeyCode)>,
    notes: Vec<Note>,
}

impl Default for KeyRemap {
    /// The built-in mapping alone.
    fn default() -> Self {
        Self::new(Layers::builtin_only()).0
    }
}

impl KeyRemap {
    /// A stage mapping with `layers`, and what resolving them found wrong.
    #[must_use]
    pub fn new(layers: Layers) -> (KeyRemap, Vec<Warning>) {
        let (profiles, warnings) = layers.resolve();
        let stage = KeyRemap {
            overrides: layers.overrides(),
            layers,
            profiles,
            remapper: Remapper::new(),
            keyboards: BTreeMap::new(),
            focus: ProfileName::default_profile(),
            unknown: Unknowns::default(),
            passed: BTreeSet::new(),
            notes: Vec::new(),
        };
        (stage, warnings)
    }

    /// The vendor file (what the desktop ships) was read again. A layer that folds past the
    /// size limits is refused, and the layers in force stay; the warnings say why.
    pub fn vendor_changed(&mut self, layer: ConfigLayer) -> Vec<Warning> {
        self.take_up(self.layers.with_vendor(layer))
    }

    /// The system file (the administrator's) was read again; see [`KeyRemap::vendor_changed`].
    pub fn system_changed(&mut self, layer: ConfigLayer) -> Vec<Warning> {
        self.take_up(self.layers.with_system(layer))
    }

    /// The person's own file was read again: its text, or `None` when there is no such file.
    /// The text is cut down to what a person's own shortcuts may say (`confined`) and refused
    /// whole when it holds too many rules; the layers in force stay then.
    pub fn user_changed(&mut self, text: Option<&str>) -> Vec<Warning> {
        let Some(text) = text else {
            self.layers = self.layers.without_user();
            return self.reload();
        };
        let (layer, mut warnings) = match self.layers.offered(text) {
            Ok(offered) => offered,
            Err(over) => return vec![over.warning()],
        };
        match self.layers.with_user(layer).accepted() {
            Ok(layers) => {
                self.layers = layers;
                warnings.extend(self.reload());
            }
            Err(over) => warnings.push(over.warning()),
        }
        warnings
    }

    /// Puts `changed` in force when it folds within the limits.
    fn take_up(&mut self, changed: Layers) -> Vec<Warning> {
        match changed.accepted() {
            Ok(layers) => {
                self.layers = layers;
                self.reload()
            }
            Err(over) => vec![over.warning()],
        }
    }

    /// Resolves the layers again; every undefined name may be reported again.
    fn reload(&mut self) -> Vec<Warning> {
        let (profiles, warnings) = self.layers.resolve();
        self.profiles = profiles;
        self.overrides = self.layers.overrides();
        self.unknown = Unknowns::default();
        warnings
    }

    /// A hardware keyboard appeared; its keys are mapped from now on.
    pub fn plugged(&mut self, device: DeviceId, keyboard: Keyboard) {
        self.keyboards.insert(device, keyboard);
    }

    /// A keyboard went away: what its keys wrote is released, and nothing more.
    pub fn unplugged(&mut self, device: DeviceId, at: Mono) -> Vec<InputEvent> {
        self.keyboards.remove(&device);
        self.passed.retain(|(on, _)| *on != device);
        let outs = self.feed(RemapInput::DeviceGone(remap::DeviceId(device.0)));
        self.written(&outs, hand(), at)
    }

    /// Everything held is released: the session locked or left the seat, or the compositor is
    /// stopping. A key that passed unmapped while paused is released on its own device.
    pub fn release_all(&mut self, at: Mono) -> Vec<InputEvent> {
        let mut events: Vec<InputEvent> = std::mem::take(&mut self.passed)
            .into_iter()
            .map(|(device, code)| key_event(hand(), device, at, code, PressEdge::Release))
            .collect();
        let outs = self.feed(RemapInput::ReleaseAll);
        events.extend(self.written(&outs, hand(), at));
        events
    }

    /// Maps keys again after the escape chord paused the mapping (the chord pressed again does
    /// the same).
    pub fn resume(&mut self) {
        let outs = self.feed(RemapInput::Resume);
        self.written(&outs, hand(), Mono(std::time::Duration::ZERO));
    }

    /// Whether the escape chord has paused the mapping.
    #[must_use]
    pub fn paused(&self) -> bool {
        self.remapper.paused()
    }

    /// What to say since the last call, oldest first.
    pub fn take_notes(&mut self) -> Vec<Note> {
        std::mem::take(&mut self.notes)
    }

    /// `event` as the keyboard delivers it: the events it maps to, under `wanted`, the profile
    /// the keyboard target wants now. An event that is not the key of a keyboard named to
    /// [`KeyRemap::plugged`] under its own origin (what this stage wrote itself among them) is
    /// returned as it is.
    pub fn key(&mut self, event: &InputEvent, wanted: &ProfileName) -> Vec<InputEvent> {
        let InputKind::Key { code, edge } = &event.kind else {
            return vec![event.clone()];
        };
        let (code, edge) = (*code, *edge);
        let Some(raw) = u16::try_from(code.0)
            .ok()
            .filter(|_| event.origin == hand() && self.keyboards.contains_key(&event.device))
        else {
            return vec![event.clone()];
        };
        self.follow(wanted);
        let was_paused = self.remapper.paused();
        let outs = self.feed(RemapInput::Key {
            device: remap::DeviceId(event.device.0),
            layout: self.layout_of(event.device),
            key: Physical(key_types::KeyCode::from_code(raw)),
            edge: match edge {
                PressEdge::Press => Edge::Press,
                PressEdge::Release => Edge::Release,
            },
            at: remap::Mono(event.at.0),
        });
        let mapped = self.written(&outs, event.origin, event.at);
        let held = (event.device, code);
        let unmapped = was_paused && self.remapper.paused();
        let released_after_passing = edge == PressEdge::Release && self.passed.remove(&held);
        if unmapped && edge == PressEdge::Press {
            self.passed.insert(held);
        }
        if unmapped || released_after_passing {
            vec![event.clone()]
        } else {
            mapped
        }
    }

    /// Tells the remapper the profile the keyboard target wants, when it is not the one it has.
    fn follow(&mut self, wanted: &ProfileName) {
        if *wanted == self.focus {
            return;
        }
        let (unknown, notice) = std::mem::take(&mut self.unknown).note(wanted, &self.profiles);
        self.unknown = unknown;
        self.notes.extend(notice.map(Note::Undefined));
        self.focus = wanted.clone();
        self.feed(RemapInput::Focus(wanted.clone()));
    }

    /// The layout of `device`: what the config assigns it, else what its vendor says.
    fn layout_of(&self, device: DeviceId) -> Layout {
        let Some(keyboard) = self.keyboards.get(&device) else {
            return Layout::Pc;
        };
        self.overrides
            .layout_of(&keyboard.name, keyboard.vendor, keyboard.product)
            .unwrap_or_else(|| Layout::of_vendor(keyboard.vendor))
    }

    /// One input through the remapper.
    fn feed(&mut self, input: RemapInput) -> Vec<RemapOut> {
        let (remapper, outs) = std::mem::take(&mut self.remapper).step(input, &self.profiles);
        self.remapper = remapper;
        outs
    }

    /// What the remapper wrote, as events on [`REMAPPED_DEVICE`] with `origin` and `at`; a
    /// change of state becomes a note.
    fn written(&mut self, outs: &[RemapOut], origin: Origin, at: Mono) -> Vec<InputEvent> {
        let mut events = Vec::new();
        for out in outs {
            match out {
                RemapOut::Write(batch) => events.extend(batch.iter().filter_map(|written| {
                    let OutEvent::Key { key, edge } = written else {
                        return None;
                    };
                    let edge = match edge {
                        Edge::Press => PressEdge::Press,
                        Edge::Release => PressEdge::Release,
                        Edge::Repeat => return None,
                    };
                    Some(key_event(
                        origin,
                        REMAPPED_DEVICE,
                        at,
                        KeyCode(u32::from(key.0.code())),
                        edge,
                    ))
                })),
                RemapOut::Status { paused } => self.notes.push(Note::Paused(*paused)),
            }
        }
        events
    }
}

/// The origin of a person's own keyboard.
const fn hand() -> Origin {
    Origin::Physical(DeviceClass::Keyboard)
}

/// A key event.
fn key_event(
    origin: Origin,
    device: DeviceId,
    at: Mono,
    code: KeyCode,
    edge: PressEdge,
) -> InputEvent {
    InputEvent {
        origin,
        device,
        at,
        kind: InputKind::Key { code, edge },
    }
}
