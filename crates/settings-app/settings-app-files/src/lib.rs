//! Reading and writing the settings files the schemas describe (design/22 section 2): a lenient
//! read in which a value no control can hold is kept as written and reported, unknown keys are
//! reported and left alone, and a write that sets one key in place through an atomic
//! temp-and-rename. The programs' own directory watches apply what is written.

mod desktop_paths;
mod error;
mod extensions;
mod intents;
mod keymap;
mod load;
mod packages;
mod pictures;
mod programs;
mod read;
mod save;
mod schemas;
mod styles;
mod unknown;
mod values;

pub use error::FilesError;
pub use extensions::ExtensionHome;
pub use intents::read_manifests;
pub use keymap::KeymapFiles;
pub use load::load;
pub use pictures::PictureDirs;
pub use programs::scan_programs;
pub use save::save;
pub use schemas::{discover, discover_under, judge, origin_of_dir};
pub use styles::{StyleSheet, published_classes, read_style_sheets};
pub use values::{CacheHome, ConfigHome, DataHome, FileValues};
