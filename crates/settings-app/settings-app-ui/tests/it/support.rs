//! The window on scratch directories: real schemas seeded into a scratch `$XDG_DATA_HOME`, an
//! empty scratch `$XDG_CONFIG_HOME`, fixed desktop preferences. Nothing here reaches the real
//! config, the session bus or the portal.

pub mod accountd;
pub mod compositor;
pub mod corners;
pub mod drive;
pub mod handover;
pub mod pictures;
pub mod portal;
pub mod syncd;
pub mod wifi;

use settings_app_client::{ClientBuilder, CornerDesk, NoCorners, NoPictures, PersonLink, Pictures};
use settings_app_files::{CacheHome, ConfigHome, DataHome};
use settings_app_link::assistant::AssistantLink;
use settings_app_link::bus::{BusSource, Vouch};
use settings_app_link::spaces::SpacesLink;
use settings_app_model::{Absence, OriginRule, Outbox, inbox};
use settings_app_system::bluetooth::FakeBluetooth;
use settings_app_system::displays::FakeDisplays;
use settings_app_system::modules::FakeModules;
use settings_app_system::services;
use settings_app_system::updates::{FakeLeaves, FakeUpdates};
use settings_app_testkit::{Scratch, seed_schemas};
use settings_app_ui::{App, Env, Homes, Opening};
use settings_dbus::AnyOwner;
use settings_types::schema::Schema;
use std::sync::Arc;
use ui_components::prelude::{Scheme, SystemSettings};
use ui_harness::{Clock, Harness, HarnessConfig, Viewport};
use ui_settings::SystemSettingsSource;
use wifi::Wifi;

pub const TMP: &str = env!("CARGO_TARGET_TMPDIR");

/// The window's size in the app and in the pictures.
pub const VIEW: Viewport = Viewport {
    width: 900,
    height: 640,
    scale_percent: 100,
};

/// One test's scratch world.
pub struct Sandbox {
    scratch: Scratch,
    bus: BusSource,
    updates: FakeUpdates,
    leaves: FakeLeaves,
    pictures: Arc<dyn Pictures>,
    corners: Arc<dyn CornerDesk>,
    wifi: Wifi,
    bluetooth: FakeBluetooth,
    displays: FakeDisplays,
    spaces: Option<Arc<dyn SpacesLink>>,
    assistant: Option<Arc<dyn AssistantLink>>,
    modules: Option<FakeModules>,
    person: Option<Arc<dyn PersonLink>>,
}

impl Sandbox {
    /// A world named `name` (unique per test) with the real schemas installed.
    pub fn new(name: &str) -> Sandbox {
        let scratch = Scratch::under(TMP, name);
        seed_schemas(&scratch.join("data"));
        Sandbox {
            scratch,
            bus: BusSource::Absent,
            updates: FakeUpdates::absent(),
            leaves: FakeLeaves::default(),
            // No folder is read and no chooser is opened, whatever this computer has.
            pictures: Arc::new(NoPictures),
            // No manifest is read and no chooser is opened, whatever this computer has.
            corners: Arc::new(NoCorners),
            // No network, no Bluetooth and no display, whatever this computer has.
            wifi: Wifi::missing(Absence::NotRunning),
            bluetooth: FakeBluetooth::missing(Absence::NotRunning),
            displays: FakeDisplays::missing(Absence::NotRunning),
            // The Spaces registry is looked for on the bus, which is absent unless a test names one.
            spaces: None,
            // The assistant host is looked for on the bus, which is absent unless a test names one.
            assistant: None,
            // The daemons' live settings modules are looked for on the bus, which is absent
            // unless a test names one or hosts the modules in memory.
            modules: None,
            // Nobody is known, whoever uses this computer.
            person: None,
        }
    }

    /// This world with its services looked for on the bus at `address`, whose stand-ins are every one
    /// taken for the service they play.
    pub fn on_bus(self, address: &str) -> Sandbox {
        self.on_bus_vouched(address, Vouch::of(AnyOwner))
    }

    /// This world with its services looked for on the bus at `address`, the owner of each service's name
    /// judged by `vouch`.
    pub fn on_bus_vouched(self, address: &str, vouch: Vouch) -> Sandbox {
        Sandbox {
            bus: BusSource::Address(address.to_owned(), vouch),
            ..self
        }
    }

    /// This world with the Wallpaper page working through `pictures`.
    pub fn with_pictures(self, pictures: Arc<dyn Pictures>) -> Sandbox {
        Sandbox { pictures, ..self }
    }

    /// This world with the Hot Corners sheet working through `corners`.
    pub fn with_corners(self, corners: Arc<dyn CornerDesk>) -> Sandbox {
        Sandbox { corners, ..self }
    }

    /// This world with the Spaces page working through `spaces`.
    pub fn with_spaces(self, spaces: Arc<dyn SpacesLink>) -> Sandbox {
        Sandbox {
            spaces: Some(spaces),
            ..self
        }
    }

    /// This world with the Assistant page listing the assistants `assistant` names.
    pub fn with_assistant(self, assistant: Arc<dyn AssistantLink>) -> Sandbox {
        Sandbox {
            assistant: Some(assistant),
            ..self
        }
    }

    /// This world with the daemons' live settings modules hosted in memory by `modules`.
    pub fn with_modules(self, modules: FakeModules) -> Sandbox {
        Sandbox {
            modules: Some(modules),
            ..self
        }
    }

    /// This world with the sidebar's card showing the person `person` names.
    pub fn with_person(self, person: Arc<dyn PersonLink>) -> Sandbox {
        Sandbox {
            person: Some(person),
            ..self
        }
    }

    /// This world with the update service in this standing.
    pub fn with_service(self, updates: FakeUpdates) -> Sandbox {
        Sandbox { updates, ..self }
    }

    /// This world with the network service in this standing.
    pub fn with_wifi(self, wifi: Wifi) -> Sandbox {
        Sandbox { wifi, ..self }
    }

    /// This world with BlueZ in this standing.
    pub fn with_bluetooth(self, bluetooth: FakeBluetooth) -> Sandbox {
        Sandbox { bluetooth, ..self }
    }

    /// This world with the compositor's displays in this standing.
    pub fn with_displays(self, displays: FakeDisplays) -> Sandbox {
        Sandbox { displays, ..self }
    }

    /// The log-out the Software Update page starts, to read how often it was asked.
    pub fn leaves(&self) -> FakeLeaves {
        self.leaves.clone()
    }

    /// Installs a desktop entry `name.desktop` in this world's `applications` folder, as a package
    /// would.
    pub fn write_application(&self, name: &str, text: &str) {
        let path = self
            .scratch
            .join("applications")
            .join(format!("{name}.desktop"));
        std::fs::create_dir_all(path.parent().expect("a file has a parent")).expect("mkdir");
        std::fs::write(path, text).expect("write");
    }

    /// The scratch `$XDG_CONFIG_HOME`.
    pub fn config_home(&self) -> ConfigHome {
        ConfigHome(self.scratch.join("config"))
    }

    /// The scratch `$XDG_DATA_HOME`.
    pub fn data_home(&self) -> DataHome {
        DataHome(self.scratch.join("data"))
    }

    /// The text of a settings file under the config home, if it was written.
    pub fn read(&self, relative: &str) -> Option<String> {
        std::fs::read_to_string(self.config_home().path_of_relative(relative.as_ref())).ok()
    }

    /// Puts `text` at `relative` under the config home.
    pub fn write(&self, relative: &str, text: &str) {
        let path = self.config_home().path_of_relative(relative.as_ref());
        std::fs::create_dir_all(path.parent().expect("a file has a parent")).expect("mkdir");
        std::fs::write(path, text).expect("write");
    }

    /// Puts `text` at `relative` under the data home.
    pub fn write_data(&self, relative: &str, text: &str) {
        let path = self.data_home().0.join(relative);
        std::fs::create_dir_all(path.parent().expect("a file has a parent")).expect("mkdir");
        std::fs::write(path, text).expect("write");
    }

    /// The app's environment, the desktop reporting `scheme`.
    pub fn env(&self, opening: Opening, scheme: Scheme) -> Env {
        let real = services::over(
            &self.bus,
            &self.data_home(),
            &CacheHome(self.scratch.join("cache")),
            Vec::new(),
        );
        let client = ClientBuilder::over(real)
            .with_updates(Arc::new(self.updates.clone()))
            .with_log_out(Arc::new(self.leaves.clone()))
            .with_wifi(Arc::new(self.wifi.clone()))
            .with_bluetooth(Arc::new(self.bluetooth.clone()))
            .with_displays(Arc::new(self.displays.clone()))
            .with_pictures(Arc::clone(&self.pictures))
            .with_corners(Arc::clone(&self.corners));
        let client = match &self.spaces {
            Some(spaces) => client.with_spaces(Arc::clone(spaces)),
            None => client,
        };
        let client = match &self.assistant {
            Some(assistant) => client.with_assistant(Arc::clone(assistant)),
            None => client,
        };
        let client = match &self.person {
            Some(person) => client.with_person(Arc::clone(person)),
            None => client,
        };
        let client = match &self.modules {
            Some(modules) => client.with_modules(Arc::new(modules.clone())),
            None => client,
        }
        .build();
        Env::from_schemas(
            settings_app_files::discover(&[self.scratch.join("data/bardo/settings")]),
            Homes {
                config: self.config_home(),
                data: self.data_home(),
            },
            SystemSettingsSource::Fixed(SystemSettings::default().with_scheme(scheme)),
            opening,
            client,
        )
        .with_application_dirs(vec![self.scratch.join("applications")])
        .with_entry_rule(self.entry_rule())
    }

    /// The scratch `applications` folder is a system one in this world, as a package's would be.
    fn entry_rule(&self) -> OriginRule {
        let folder = self.scratch.join("applications");
        let real = folder.canonicalize().unwrap_or(folder);
        OriginRule::declared(&[real])
    }

    /// A harness running the app in this world, light.
    pub fn harness(&self, opening: Opening) -> Harness {
        self.harness_in(opening, Scheme::Light)
    }

    /// A harness running the app in this world.
    pub fn harness_in(&self, opening: Opening, scheme: Scheme) -> Harness {
        Harness::new(App, self.config(opening, scheme))
    }

    /// Takes a program's installed schema away, as if its package were not installed.
    pub fn remove_schema(&self, name: &str) {
        let path = self
            .scratch
            .join("data/bardo/settings")
            .join(format!("{name}.settings.toml"));
        std::fs::remove_file(path).expect("an installed schema");
    }

    /// Installs `schema` beside the real ones, as a program's package would.
    pub fn install_schema(&self, schema: &Schema) {
        settings_store_fs::write_schema(schema, &self.scratch.join("data/bardo/settings"))
            .expect("write the schema");
    }

    /// A harness running the app in this world, and the way to tell its window things.
    pub fn harness_told(&self, opening: Opening) -> (Harness, Outbox) {
        let (outbox, inbox) = inbox();
        let env = Env {
            inbox,
            ..self.env(opening, Scheme::Light)
        };
        let config = HarnessConfig::new(VIEW)
            .with_clock(Clock::Virtual)
            .with_context(env);
        (Harness::new(App, config), outbox)
    }

    /// The harness configuration that provides the app's environment. Timers run on the
    /// harness's virtual clock, so what a test sees depends on what it did and never on how
    /// loaded the host is.
    pub fn config(&self, opening: Opening, scheme: Scheme) -> HarnessConfig {
        HarnessConfig::new(VIEW)
            .with_clock(Clock::Virtual)
            .with_context(self.env(opening, scheme))
    }
}
