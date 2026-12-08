//! Building a [`Client`]: over the services it is handed (the real ones of the person's session
//! from `settings-app-system`, or what a test hands in), with any of them replaced.

use crate::client::Client;
use settings_app_link::accounts::AccountsLink;
use settings_app_link::assistant::AssistantLink;
use settings_app_link::bluetooth::BluetoothLink;
use settings_app_link::displays::DisplaysLink;
use settings_app_link::hot_corners::CornerDesk;
use settings_app_link::modules::ModulesLink;
use settings_app_link::person::PersonLink;
use settings_app_link::privacy::PrivacyLink;
use settings_app_link::screen_sharing::ScreenSharingLink;
use settings_app_link::services::Services;
use settings_app_link::spaces::SpacesLink;
use settings_app_link::sync::SyncLink;
use settings_app_link::updates::{Departure, UpdatesLink};
use settings_app_link::wallpaper::Pictures;
use settings_app_link::wifi::WifiLink;
use std::sync::Arc;

/// A client being built: every service is the one it was handed until a setter says otherwise.
#[derive(Debug, Clone)]
pub struct ClientBuilder(Client);

impl ClientBuilder {
    /// A client over `services`.
    #[must_use]
    pub fn over(services: Services) -> ClientBuilder {
        let Services {
            chooser,
            modules,
            accounts,
            sync,
            assistant,
            privacy,
            screen_sharing,
            spaces,
            updates,
            log_out,
            wifi,
            bluetooth,
            displays,
            pictures,
            person,
            corners,
        } = services;
        ClientBuilder(Client {
            modules,
            chooser,
            accounts,
            sync,
            assistant,
            privacy,
            screen_sharing,
            spaces,
            updates,
            log_out,
            wifi,
            bluetooth,
            displays,
            pictures,
            person,
            corners,
        })
    }

    /// The client built.
    #[must_use]
    pub fn build(self) -> Client {
        self.0
    }

    /// With the Software Update pane following `updates`.
    #[must_use]
    pub fn with_updates(self, updates: Arc<dyn UpdatesLink>) -> ClientBuilder {
        ClientBuilder(Client { updates, ..self.0 })
    }

    /// With the Software Update pane logging out through `log_out`.
    #[must_use]
    pub fn with_log_out(self, log_out: Arc<dyn Departure>) -> ClientBuilder {
        ClientBuilder(Client { log_out, ..self.0 })
    }

    /// With the Wi-Fi pane following `wifi`.
    #[must_use]
    pub fn with_wifi(self, wifi: Arc<dyn WifiLink>) -> ClientBuilder {
        ClientBuilder(Client { wifi, ..self.0 })
    }

    /// With the Bluetooth pane following `bluetooth`.
    #[must_use]
    pub fn with_bluetooth(self, bluetooth: Arc<dyn BluetoothLink>) -> ClientBuilder {
        ClientBuilder(Client {
            bluetooth,
            ..self.0
        })
    }

    /// With the Displays pane following `displays`.
    #[must_use]
    pub fn with_displays(self, displays: Arc<dyn DisplaysLink>) -> ClientBuilder {
        ClientBuilder(Client { displays, ..self.0 })
    }

    /// With the Wallpaper page working through `pictures`.
    #[must_use]
    pub fn with_pictures(self, pictures: Arc<dyn Pictures>) -> ClientBuilder {
        ClientBuilder(Client { pictures, ..self.0 })
    }

    /// With the sidebar's card showing the person `person` names.
    #[must_use]
    pub fn with_person(self, person: Arc<dyn PersonLink>) -> ClientBuilder {
        ClientBuilder(Client { person, ..self.0 })
    }

    /// With the Hot Corners sheet working through `corners`.
    #[must_use]
    pub fn with_corners(self, corners: Arc<dyn CornerDesk>) -> ClientBuilder {
        ClientBuilder(Client { corners, ..self.0 })
    }

    /// With the panes that follow a daemon's live settings module looking for it in `modules`.
    #[must_use]
    pub fn with_modules(self, modules: Arc<dyn ModulesLink>) -> ClientBuilder {
        ClientBuilder(Client { modules, ..self.0 })
    }

    /// With the Accounts pane over `accounts`.
    #[must_use]
    pub fn with_accounts(self, accounts: Arc<dyn AccountsLink>) -> ClientBuilder {
        ClientBuilder(Client { accounts, ..self.0 })
    }

    /// With the Accounts pane asking the sync service through `sync`.
    #[must_use]
    pub fn with_sync(self, sync: Arc<dyn SyncLink>) -> ClientBuilder {
        ClientBuilder(Client { sync, ..self.0 })
    }

    /// With the Assistant page listing the assistants through `assistant`.
    #[must_use]
    pub fn with_assistant(self, assistant: Arc<dyn AssistantLink>) -> ClientBuilder {
        ClientBuilder(Client {
            assistant,
            ..self.0
        })
    }

    /// With the Privacy page setting its rows through `privacy`.
    #[must_use]
    pub fn with_privacy(self, privacy: Arc<dyn PrivacyLink>) -> ClientBuilder {
        ClientBuilder(Client { privacy, ..self.0 })
    }

    /// With the Spaces page over `spaces`.
    #[must_use]
    pub fn with_spaces(self, spaces: Arc<dyn SpacesLink>) -> ClientBuilder {
        ClientBuilder(Client { spaces, ..self.0 })
    }

    /// With the Privacy page's portal list over `screen_sharing`.
    #[must_use]
    pub fn with_screen_sharing(self, screen_sharing: Arc<dyn ScreenSharingLink>) -> ClientBuilder {
        ClientBuilder(Client {
            screen_sharing,
            ..self.0
        })
    }
}
