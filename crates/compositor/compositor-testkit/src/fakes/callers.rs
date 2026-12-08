//! Callers of `org.bardo.Compositor1` as the bus thread proved them.
//!
//! The app and the role of the caller-table row they matched.
//!
//! A test says who is calling instead of building a process
//! table; the proof itself (the process, its image, its unit) is `compositor-ipc`'s tests.

use caller_roles::{PORTAL, SHELL};
use compositor_ipc::dbus::Proven;
use compositor_ipc::dbus::peer::{AppKey, RoleName};

/// The caller `app` holding `role`.
///
/// # Panics
///
/// If `app` is not an app key or `role` is not a role name.
#[must_use]
pub fn proven(app: &str, role: &str) -> Proven {
    Proven::new(
        AppKey::new(app).expect("an app key"),
        RoleName::new(role).expect("a role name"),
    )
}

/// The shell (the shell).
///
/// # Panics
///
/// Never in practice: the app key and role it builds are fixed valid literals.
#[must_use]
pub fn shell() -> Proven {
    Proven::new(AppKey::new("org.bardo.Shell").expect("an app key"), SHELL)
}

/// The portal backend (the portal).
///
/// # Panics
///
/// Never in practice: the app key and role it builds are fixed valid literals.
#[must_use]
pub fn portal() -> Proven {
    Proven::new(AppKey::new("org.bardo.Portal").expect("an app key"), PORTAL)
}

/// Some other desktop program (a role that is no connection's).
///
/// # Panics
///
/// Never in practice: the app key and role it builds are fixed valid literals.
#[must_use]
pub fn other() -> Proven {
    proven("org.bardo.Other", "other")
}
