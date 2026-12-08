//! key-remap-core: the pure remap core.
//!
//! The core is vocabulary (`Physical`, `Logical`, `Role`, `Edge`, `Mono`, over `key_types`' `KeyCode` and `Modifier`) and
//! the layout tables that say which physical key plays which role. Input and output speak
//! different vocabularies and the types keep them apart; see ARCHITECTURE.md section 8.
//!
//! The core is sans-IO, like a protocol state machine: a host feeds it events (`RemapInput`) and
//! carries out what it returns (`RemapOut`). Nothing here opens a file or a device and nothing
//! reads a clock: time arrives as a `Mono` argument, config arrives as strings. The compositor
//! is the host (`compositor_core::input::KeyRemap` runs it); no type of any host is named here,
//! so another host can link this crate alone. `cargo xtask check layers` holds that.
#![expect(
    missing_docs,
    reason = "lints baseline: this crate documents its public items when its domain is refactored (plan phases 3-7)"
)]

#[macro_use]
mod names;

mod config;
mod escape;
mod event;
mod held;
mod layout;
mod profile;
mod remap;
mod role;
mod time;

pub use config::{
    ConfigLayer, ConfigSource, DEFAULTS_TOML, Layers, LayoutOverrides, MAX_INHERIT_STEPS,
    MAX_PROFILES, MAX_RULES_PER_PROFILE, MAX_USER_RULES, Oversize, Warning, builtin,
    layout_overrides, resolve, within_limits,
};
pub use escape::Escape;
pub use event::{DeviceId, Edge, Logical, OutEvent, Physical};
pub use held::{Held, Record};
pub use layout::{Layout, role};
pub use profile::{
    ChordError, Hold, ModMap, NameError, Profile, ProfileName, Profiles, RuleAction, Stroke,
    Trigger, UnknownNotice, Unknowns,
};
pub use remap::{RemapInput, RemapOut, Remapper};
pub use role::{Role, Roles};
pub use time::Mono;
