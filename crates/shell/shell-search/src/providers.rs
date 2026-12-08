//! The launcher providers.
//!
//! Apps, calculator, settings, windows, system, files, clipboard, emoji, the web fallback, things and the assistant.
//!
//! Each implements
//! `shell_launcher::Provider`; they live here, not in the pure `shell-launcher`, because each reads
//! a service or the system.

pub mod apps;
pub mod assistant;
pub mod calculator;
pub mod clipboard;
pub mod emoji;
pub mod files;
mod locked;
mod lookup;
pub mod settings;
pub mod system;
pub mod things;
pub mod web;
pub mod windows;

pub use apps::{AppsProvider, row_app_id};
pub use assistant::AssistantProvider;
pub use calculator::{CALCULATOR_BUDGET, CalculatorProvider};
pub use clipboard::ClipboardProvider;
pub use emoji::EmojiProvider;
pub use files::FilesProvider;
pub use settings::SettingsProvider;
pub use system::SystemProvider;
pub use things::ThingsProvider;
pub use web::WebProvider;
pub use windows::WindowsProvider;
