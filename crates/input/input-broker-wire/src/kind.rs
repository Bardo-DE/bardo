//! The three kinds of device the input broker will make, and nothing else. Everything about a kind that is
//! a fact (its code, who may ask) lives here.

use crate::maker::Maker;

/// A kind of device the service will make.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// The mouse gestures daemon's virtual touchpad.
    MouseGesturesTouchpad,
    /// The mouse gestures daemon's virtual scroll wheel.
    MouseGesturesWheel,
    /// The mouse gestures daemon's virtual keyboard, for gesture key combinations only.
    MouseGesturesKeys,
}

impl Kind {
    /// Every kind.
    pub const ALL: [Kind; 3] = [
        Kind::MouseGesturesTouchpad,
        Kind::MouseGesturesWheel,
        Kind::MouseGesturesKeys,
    ];

    /// The byte on the wire.
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::MouseGesturesTouchpad => 1,
            Self::MouseGesturesWheel => 2,
            Self::MouseGesturesKeys => 3,
        }
    }

    /// The kind with wire byte `code`.
    #[must_use]
    pub fn from_code(code: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.code() == code)
    }

    /// The only service that may ask for this kind, and the one every device of it is made for.
    #[must_use]
    pub const fn maker(self) -> Maker {
        match self {
            Self::MouseGesturesTouchpad | Self::MouseGesturesWheel | Self::MouseGesturesKeys => {
                Maker::PadDaemon
            }
        }
    }

    /// A short name for the log.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::MouseGesturesTouchpad => "mouse-gestures-touchpad",
            Self::MouseGesturesWheel => "mouse-gestures-wheel",
            Self::MouseGesturesKeys => "mouse-gestures-keys",
        }
    }
}
