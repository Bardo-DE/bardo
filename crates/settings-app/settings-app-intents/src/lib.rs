//! What an agent, a command line or the launcher may do in Settings, declared once: the intents
//! manifest `org.bardo.Settings` (`dist/intents/org.bardo.Settings.toml`) and the
//! `IntentProvider1` that answers it. Eight actions: open a page, read a key, set a key the
//! schema marks agent-settable (undoable, the undo restores the old value), list the accounts
//! and open the Accounts page (read only: an agent never changes an account), and list, allow
//! and take back the apps that may share the screen without asking (letting one in is always
//! asked about). Reading and writing
//! the settings files is `settings-app-files`; which keys exist and which are settable is
//! `settings-app-model`; telling the window is a [`Notice`](settings_app_model::Notice) sent through the
//! [`Outbox`](settings_app_model::Outbox) the binary hands in. The same bus name
//! also serves `org.freedesktop.Application` at `/org/bardo/Settings` (the Desktop Entry
//! spec's D-Bus activation), so a launcher can start Settings, raise it, or open an account. The launcher finds the pages and
//! keys in actiond's index, from `search_entries`' file; the provider answers no search.

mod accounts;
mod answer;
mod application;
mod ask;
mod callers;
mod context;
mod journal;
mod limits;
mod manifest;
mod provider;
mod screen_sharing;
mod search_file;
mod serve;

pub use accounts::{AccountsRead, AccountsSource};
pub use application::{
    APPLICATION_INTERFACE, APPLICATION_PATH, HandOverError, hand_over, hand_over_session,
};
pub use manifest::{ManifestLoadError, manifest};
pub use provider::SettingsProvider;
pub use screen_sharing::ScreenSharing;
pub use search_file::search_entries;
pub use serve::{IntentServeError, serve, serve_session, serve_with};
