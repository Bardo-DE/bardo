//! `Remapper::step`: one input in, the next state and what to write out.

use super::batch::Batch;
use super::model::{RemapInput, RemapOut, Remapper};
use crate::escape::Escape;
use crate::event::{Edge, OutEvent};
use crate::held::Held;
use crate::profile::Profiles;

impl Remapper {
    /// Feed one input. Keys are tracked by the escape chord first; while `Paused` they yield
    /// nothing, and the chord again resumes. Repeats are dropped, since the compositor repeats
    /// a held key itself.
    pub fn step(self, input: RemapInput, profiles: &Profiles) -> (Self, Vec<RemapOut>) {
        match input {
            RemapInput::Key {
                device,
                layout,
                key,
                edge,
                ..
            } => {
                let (escape, fired) = self.escape.step(device, key, edge);
                let this = Remapper { escape, ..self };
                let at = (device, key);
                match (this.paused, fired, edge) {
                    (true, true, Edge::Press) => this.resume(),
                    (true, _, _) | (_, _, Edge::Repeat) => (this, Vec::new()),
                    (false, true, _) => this.fire_escape(),
                    (false, false, Edge::Release) => this.settle(|held| held.release(at)),
                    (false, false, Edge::Press) => {
                        let profile = profiles.resolve(&this.focus);
                        this.press(profile, layout, at)
                    }
                }
            }
            RemapInput::Focus(name) => (
                Remapper {
                    focus: name,
                    ..self
                },
                Vec::new(),
            ),
            RemapInput::DeviceGone(device) => {
                let escape = self.escape.device_gone(device);
                Remapper { escape, ..self }.settle(|held| held.device_gone(device))
            }
            RemapInput::ReleaseAll => {
                let escape = Escape::new();
                Remapper { escape, ..self }.settle(Held::drain)
            }
            RemapInput::Resume => self.resume(),
        }
    }

    /// Map keys again, with the escape chord starting over.
    fn resume(self) -> (Self, Vec<RemapOut>) {
        (
            Remapper {
                paused: false,
                escape: Escape::new(),
                ..self
            },
            vec![RemapOut::Status { paused: false }],
        )
    }

    /// Run one `Held` transition and turn what it wrote into `RemapOut`s.
    pub(super) fn settle(
        mut self,
        step: impl FnOnce(Held) -> (Held, Vec<OutEvent>),
    ) -> (Self, Vec<RemapOut>) {
        let (held, outs) = Batch::new(std::mem::take(&mut self.held))
            .then(step)
            .finish();
        (self.with_held(held), outs)
    }

    /// Release everything and stop mapping. The Esc press itself is never written.
    fn fire_escape(self) -> (Self, Vec<RemapOut>) {
        let (this, mut outs) = self.settle(Held::drain);
        outs.push(RemapOut::Status { paused: true });
        (
            Remapper {
                paused: true,
                ..this
            },
            outs,
        )
    }

    /// Replace the held keys, dropping role entries for keys no longer held.
    pub(super) fn with_held(mut self, held: Held) -> Self {
        self.roles.retain(|at, _| held.is_held(*at));
        self.held = held;
        self
    }
}
