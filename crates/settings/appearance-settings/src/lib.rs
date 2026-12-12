//! The settings side of the appearance: the keys of `bardo/appearance.toml` that hold what a
//! person picked, that file's schema, and the conversion to the library's
//! [`Appearance`](ui_style::appearance::appearance::Appearance) value.
//!
//! The words themselves (theme, accent, motion, transparency, icon style) are defined once, in
//! `ui-style`'s data-only part, which a program that only needs them links without Dioxus. This
//! crate reads the file and hands the library a value; the library never names a settings crate.
//!
//! Every struct is read leniently through the settings store, so a bad value costs only its own
//! key, and the stored words are the ones the enums write.

mod file;
mod schema;
mod settings;

pub use schema::bardo_schema;
pub use settings::{AppearanceFile, AppearanceSettings, IconsSettings};
