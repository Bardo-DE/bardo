//! The fake mouse gestures daemon feed: a SEQPACKET socket at `$XDG_RUNTIME_DIR/bardo/mouse-gestures/events.sock`
//! replaying scripted `ToHost` lines. Bodies at P3-Z (the mouse gestures daemon protocol v2).

/// The fake the mouse gestures daemon.
#[derive(Debug, Default)]
pub struct FakeMouseGestures;
