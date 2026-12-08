//! The types of other crates that the model's facts are made of.
//!
//! They are named once here so the window names only `settings-app-model` and
//! `settings-app-client`, never the chord keymap, the accounts service or toml directly. Each is
//! an id or a fact the model carries as it is; the window words it or hands it back, and holds no
//! rule of its own about it.

pub use account_core::SignInWay;
pub use account_sheet::ProviderGroup;
pub use base_ids::word::word;
pub use keymap::{Action, StandardAction};
/// The value of a settings key as the files hold it.
pub use toml;
