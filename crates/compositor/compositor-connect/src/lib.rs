//! The compositor's privileged edge (C10, C20, B14): the only crate that hands out the shell's and
//! the portal's Wayland connections, and the remote input sockets (EIS) of the portal's
//! `RemoteDesktop` sessions.

mod eis;
mod eis_keymap;
mod remote;
mod socket;

pub use eis::{
    RemoteEisSource, RemoteEvent, RemoteGrant, RemoteInput, RemoteKind, RemoteKinds,
    open as open_remote_eis, portal_may_connect,
};
pub use eis_keymap::{KeymapFile, KeymapText};
pub use remote::{
    MAX_HELD, MAX_REMOTE_SLOTS, RemoteHandle, RemoteSlot, RemoteSlots,
    device_id as remote_device_id,
};

pub use caller_identity_core::{AppKey, RoleName, Standing};
pub use socket::{Handed, RefuseWhy, connection_role, hand_out};
