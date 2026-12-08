//! The allow-list: for each kind, the device the service makes and the ceiling every event of the
//! device passes.
//!
//! The mouse gestures daemon's three kinds are proxied event by event.

mod filter;
mod keys;
mod touchpad;
mod wheel;

pub use filter::{Denial, Filter, Filtered};

use input_broker_wire::Create;
use input_broker_wire::DeviceSpec;

/// What the service does for one `Create`.
#[derive(Debug)]
pub struct Plan {
    /// The device to make.
    pub spec: DeviceSpec,
    /// The ceiling the service passes each event of the device through before it writes it.
    pub filter: Filter,
}

/// Why a request is outside the ceiling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BadCapsError {
    /// A keyboard with more keys than a request may list.
    #[error("the key list is longer than a request may make it")]
    TooManyKeys,
    /// A keyboard with no keys.
    #[error("the key list is empty")]
    NoKeys,
    /// A key that mouse gestures daemon's keyboard may not have.
    #[error("key {0} is not one the keyboard may have")]
    UnknownKey(u16),
}

/// Cuts `create` to the ceiling of its kind.
///
/// # Errors
/// `BadCapsError` when the capabilities asked for are outside the ceiling of the kind.
pub fn plan(create: &Create) -> Result<Plan, BadCapsError> {
    let maker = create.kind().maker();
    match create {
        Create::Touchpad => Ok(touchpad::plan(maker)),
        Create::Wheel => Ok(wheel::plan(maker)),
        Create::Keys(codes) => keys::plan(maker, codes),
    }
}
