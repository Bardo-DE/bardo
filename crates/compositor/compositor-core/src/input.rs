//! Input: where each event came from (its [`Origin`], set once at entry, I8), what it is, which
//! targets it may reach, the key remap stage a person's own keys take first, and the bindings
//! they may fire.

mod binding;
mod chord;
mod event;
pub mod gesture_route;
mod key;
pub mod lift;
mod maker;
mod origin;
mod reach;
pub mod remap;

pub use binding::{
    Argv, Binding, BindingAction, Bindings, DbusCall, DesktopCommand, SpaceStep, resolve,
};
pub use chord::Chord;
pub use event::{
    AxisFrame, AxisSource, GestureStep, InputEvent, InputKind, PinchDelta, SwipeDelta, SwitchStep,
    TouchStep,
};
pub use key::{ButtonCode, KeyCode};
pub use maker::Maker;
pub use origin::{BUS_VIRTUAL, DeviceClass, KernelIds, Origin, PortalSessionId};
pub use reach::{InputTarget, InputUse, Refusal, reach};

#[cfg(test)]
mod tests;
