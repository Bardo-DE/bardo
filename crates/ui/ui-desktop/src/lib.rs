//! Which extras of our desktop are here (design/36-PORTABLE-CORE.md).
//!
//! An app's core never asks which OS it runs on; it asks whether a capability answers. A
//! [`Capability`] names one extra and the D-Bus service that means it; [`Desktop::probe`] reports
//! each as here or absent.
//! Feature `dbus` does the asking (zbus, session bus, plus the system bus for `PackageKit`); without
//! it everything is `Absent` and no D-Bus crate is linked.
#![expect(
    missing_docs,
    reason = "lints baseline: this crate documents its public items when its domain is refactored (plan phases 3-7)"
)]

mod capability;
mod desktop;
mod probe;

pub use capability::{Bus, Capability, Service};
pub use desktop::Desktop;
