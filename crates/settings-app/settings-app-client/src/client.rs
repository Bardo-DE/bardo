//! The one door the window uses. A [`Client`] holds every service the Settings app reaches (the
//! links of `settings-app-link`); each pane's handle comes from it,
//! and a handle is a live value to draw and the commands to give it. The window never touches a
//! link, a deadline or a follow loop.

use crate::accounts::{Accounts, Listing};
use crate::assistant::Assistant;
use crate::bluetooth::Bluetooth;
use crate::chooser::Chooser;
use crate::displays::Displays;
use crate::hot_corners::Corners;
use crate::privacy::Privacy;
use crate::screen_sharing::ScreenSharing;
use crate::spaces::Spaces;
use crate::updates::Updates;
use crate::wallpaper::Wallpaper;
use crate::whoami::Whoami;
use crate::wifi::Wifi;
use settings_app_link::accounts::AccountsLink;
use settings_app_link::assistant::AssistantLink;
use settings_app_link::bluetooth::BluetoothLink;
use settings_app_link::chooser::PortalLink;
use settings_app_link::displays::DisplaysLink;
use settings_app_link::hot_corners::CornerDesk;
use settings_app_link::modules::ModulesLink;
use settings_app_link::person::PersonLink;
use settings_app_link::privacy::PrivacyLink;
use settings_app_link::screen_sharing::ScreenSharingLink;
use settings_app_link::spaces::SpacesLink;
use settings_app_link::sync::SyncLink;
use settings_app_link::updates::{Departure, UpdatesLink};
use settings_app_link::wallpaper::Pictures;
use settings_app_link::wifi::WifiLink;
use settings_app_model::{Absence, AccountsPane, AddEnd, ModuleId, UnixSeconds, Work};
use std::sync::Arc;

/// Every service the window reaches, behind one value that is cheap to clone.
#[derive(Debug, Clone)]
pub struct Client {
    pub(crate) modules: Arc<dyn ModulesLink>,
    pub(crate) chooser: Arc<dyn PortalLink>,
    pub(crate) accounts: Arc<dyn AccountsLink>,
    pub(crate) sync: Arc<dyn SyncLink>,
    pub(crate) assistant: Arc<dyn AssistantLink>,
    pub(crate) privacy: Arc<dyn PrivacyLink>,
    pub(crate) screen_sharing: Arc<dyn ScreenSharingLink>,
    pub(crate) spaces: Arc<dyn SpacesLink>,
    pub(crate) updates: Arc<dyn UpdatesLink>,
    pub(crate) log_out: Arc<dyn Departure>,
    pub(crate) wifi: Arc<dyn WifiLink>,
    pub(crate) bluetooth: Arc<dyn BluetoothLink>,
    pub(crate) displays: Arc<dyn DisplaysLink>,
    pub(crate) pictures: Arc<dyn Pictures>,
    pub(crate) person: Arc<dyn PersonLink>,
    pub(crate) corners: Arc<dyn CornerDesk>,
}

impl Client {
    /// Asks the bus to start the services `modules` are served by, once, as a page is shown.
    /// Nothing is started for a page that was not opened.
    pub async fn start(&self, modules: &[ModuleId]) {
        self.modules.start(modules).await;
    }

    /// The accounts the modules list now, read once; never starts a daemon.
    pub fn read_accounts(&self) -> Work<'_, Result<AccountsPane, Absence>> {
        self.accounts.read()
    }

    /// Asks accountd for the add sheet and waits for it to end.
    pub async fn add_account(&self) -> AddEnd {
        self.accounts.add_account().await
    }

    /// The time "last checked" and "allowed at" count from.
    #[must_use]
    pub fn now(&self) -> UnixSeconds {
        self.updates.now()
    }

    /// The desktop's file chooser.
    #[must_use]
    pub fn chooser(&self) -> Chooser {
        Chooser::over(Arc::clone(&self.chooser))
    }

    /// The list of the assistants installed.
    #[must_use]
    pub fn assistant(&self) -> Assistant {
        Assistant::over(Arc::clone(&self.assistant))
    }

    /// The Wi-Fi pane.
    #[must_use]
    pub fn wifi(&self) -> Wifi {
        Wifi::over(Arc::clone(&self.wifi))
    }

    /// The Bluetooth pane.
    #[must_use]
    pub fn bluetooth(&self) -> Bluetooth {
        Bluetooth::over(Arc::clone(&self.bluetooth))
    }

    /// The Displays pane.
    #[must_use]
    pub fn displays(&self) -> Displays {
        Displays::over(Arc::clone(&self.displays))
    }

    /// The Software Update pane.
    #[must_use]
    pub fn updates(&self) -> Updates {
        Updates::over(Arc::clone(&self.updates), Arc::clone(&self.log_out))
    }

    /// The Accounts pane, with the held deletions and the datasets of its accounts.
    #[must_use]
    pub fn accounts(&self) -> Accounts {
        Accounts::over(
            Arc::clone(&self.modules),
            Arc::clone(&self.accounts),
            Arc::clone(&self.sync),
        )
    }

    /// The accounts the modules list, for a page outside the Accounts pane.
    #[must_use]
    pub fn listing(&self) -> Listing {
        Listing::over(Arc::clone(&self.modules))
    }

    /// The Privacy pane.
    #[must_use]
    pub fn privacy(&self) -> Privacy {
        Privacy::over(Arc::clone(&self.modules), Arc::clone(&self.privacy))
    }

    /// The apps that may share the screen without asking again.
    #[must_use]
    pub fn screen_sharing(&self) -> ScreenSharing {
        ScreenSharing::over(Arc::clone(&self.screen_sharing))
    }

    /// The link behind [`Client::screen_sharing`], for the intents service that lists, allows and
    /// takes back the same apps from the command line: one way to reach the portal.
    #[must_use]
    pub fn screen_sharing_link(&self) -> Arc<dyn ScreenSharingLink> {
        Arc::clone(&self.screen_sharing)
    }

    /// The desktop-wide Spaces.
    #[must_use]
    pub fn spaces(&self) -> Spaces {
        Spaces::over(Arc::clone(&self.spaces))
    }

    /// The pictures behind the Wallpaper page.
    #[must_use]
    pub fn wallpaper(&self) -> Wallpaper {
        Wallpaper::over(Arc::clone(&self.pictures))
    }

    /// The person at the top of the sidebar.
    #[must_use]
    pub fn whoami(&self) -> Whoami {
        Whoami::over(Arc::clone(&self.person))
    }

    /// The Hot Corners sheet's desk.
    #[must_use]
    pub fn corners(&self) -> Corners {
        Corners::over(Arc::clone(&self.corners))
    }
}
