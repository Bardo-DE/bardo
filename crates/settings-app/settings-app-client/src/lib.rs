//! The one door the Settings window uses to reach the computer. A [`Client`] holds every service
//! (the links of `settings-app-link`) and the bus they are looked for on; the window asks it for a
//! pane and gets a live value to draw and the commands to give it. Every follow loop, deadline and
//! error mapping lives here, so a view holds none: it reads a [`Live`] state, draws it, and sends
//! the pane an input.
//!
//! The state of a pane is its model's (`settings_app_model::<pane>::State`); the client applies the
//! model's `step` and tells the window the new state through the pane's [`Events`]. What the person
//! is told comes the same way, as a [`Notice`] that names a fact, never a sentence. Nothing here
//! draws, and nothing here names a UI crate.

mod accounts;
mod assistant;
mod bluetooth;
mod builder;
mod chooser;
mod client;
mod displays;
mod files;
mod follow;
mod hot_corners;
mod live;
#[cfg(test)]
mod live_tests;
mod marks;
mod notice;
mod pane;
#[cfg(test)]
mod pane_tests;
mod privacy;
mod screen_sharing;
mod spaces;
mod updates;
mod wait;
mod wallpaper;
mod whoami;
mod wifi;

pub use accounts::{Accounts, Datasets, HeldDeletions, Listed, Listing};
pub use assistant::Assistant;
pub use bluetooth::Bluetooth;
pub use builder::ClientBuilder;
pub use chooser::{Asked, Chooser, Want};
pub use client::Client;
pub use displays::Displays;
pub use files::{
    ConfigHome, DataHome, ExtensionHome, FileValues, FilesError, KeymapFiles, StyleInputs, load,
    save,
};
pub use hot_corners::Corners;
pub use live::{Events, Heard, Live};
pub use marks::{MarkFacts, ProviderMarkFacts, shipped_marks};
pub use notice::Notice;
pub use pane::{Pane, Pending};
pub use privacy::Privacy;
pub use screen_sharing::ScreenSharing;
pub use spaces::Spaces;
pub use updates::Updates;
pub use wait::{Deadline, Gone, Ticker, Ticks, answered, peer};
pub use wallpaper::Wallpaper;
pub use whoami::Whoami;
pub use wifi::Wifi;

// The services the tests and the binary hand to a builder, and the types their signatures name.
pub use settings_app_link::bluetooth::{BluetoothLink, BtSession, PairingReply, PairingRequest};
pub use settings_app_link::displays::DisplaysLink;
pub use settings_app_link::hot_corners::{CornerDesk, NoCorners};
pub use settings_app_link::person::{NoPerson, PersonLink};
pub use settings_app_link::updates::{Departure, InstallRefusal, UpdateTicks, UpdatesLink};
pub use settings_app_link::wallpaper::{NoPictures, Pictures};
pub use settings_app_link::wifi::WifiLink;
