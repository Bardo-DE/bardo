//! The rig of syncd's Google bus tests: accountd, hosted in process, with one
//! Google account whose Drive endpoint is the fake Google's, the grant
//! syncd would hold, and a `StorageSupervisor` over them. The relay, not syncd, authenticates:
//! the bearer is the fake provider's, and the credential the service holds appears nowhere.
#![allow(
    dead_code,
    reason = "a shared test helper: each test binary uses only part of it"
)]

use crate::common::hosted::{Link, host};
use crate::common::{Known, client};
use account_capability::StorageScope;
use account_capability::{CapabilityKind, Claim, Offer, Provenance, Subject};
use account_client::Grants;
use account_core::{
    Account, AccountLabel, AccountState, AuthKind, Candidate, Credential, DataClass, EndpointUrl,
    Family, LoginName, Restriction, SecretKey, SecretPurpose, SecretText, ServiceEndpoint,
    SpaceScope, Tls,
};
use account_core::{AccountId, GrantId};
use account_core::{
    GrantKey,
    consent::{Decision, Grant, GrantScope, Usage},
};
use account_fake::FakeProvider;
use account_fake_servers::{FakeGoogle, GoogleHandle, Running};
use account_provider::Provider;
use account_secrets::{MemorySecrets, Secrets};
use account_service_core::registry::Registry;
use base_testkit::PrivateBus;
use base_time::UnixSeconds;
use caller_role_types::CallerRole;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use sync_daemon::keep::sync_app;
use sync_daemon::service::serve;
use sync_driver::hub::{Access, Hub};
use sync_engine::scheduler::{Network, Settings};
use sync_pim_mirror::{AccountdUnavailableError, Wiring};
use sync_storage::storage::{
    ClientStorageGrants, StorageConfig, StorageGrants, StorageKind, StorageSupervisor,
};
use sync_xdg::{AccountDir, Paths};
use tokio::sync::watch;

pub const ACCOUNT: &str = "google-acct";
pub const SEGMENT: &str = "google_acct";
pub const SYNCD: &str = "org.bardo.Sync";
pub const SECRET_ACCESS: &str = "SECRET-ACCESS-TOKEN";
pub const SECRET_REFRESH: &str = "SECRET-REFRESH-TOKEN";
/// What the fake provider mints for each audience: `fake:<account>:<family slug>`.
pub const DRIVE_BEARER: &str = "fake:google-acct:google_drive";
pub const FILES_DATASET: &str = "google_acct/storage_app_folder";

const PROVIDER: &str = r#"
id = "fake-google"
label = "Fake Google"
mark = "generic"

[auth]
kind = "oauth_pkce"
issuer = "google"

[discovery]
kind = "fixed"

[[capability]]
family = "google_drive"
endpoint = "https://www.googleapis.com/drive/v3"
kind = "storage"
v = { access = "read_write", delta = "poll", quota = "reported", scope = "app_folder", hashes = "md5", ranges = "present", chunked_upload = "present" }
"#;

pub fn quick() -> Settings {
    sync_engine_fake::quick_settings()
}

/// The real grants, until the test hides them (a revoked grant, a removed account).
#[derive(Debug)]
pub struct Gate {
    pub real: ClientStorageGrants<Link>,
    pub files: Arc<AtomicBool>,
}

impl StorageGrants for Gate {
    async fn granted(&self, kind: StorageKind) -> Result<Vec<Candidate>, AccountdUnavailableError> {
        if self.files.load(Ordering::SeqCst) {
            self.real.granted(kind).await
        } else {
            Ok(Vec::new())
        }
    }
}

impl Rig {
    /// What the daemon has done so far, as [`crate::common::pulse`] counts it.
    pub fn pulse(&self) -> u64 {
        crate::common::pulse(&self.hub, self.google.hits().len())
    }
}

/// Polls every 20 ms; the limit is idle time (`common::eventually_alive`): the wait ends only
/// when the rig has not begun a cycle or served a request for [`base_testkit::GENEROUS`], so a
/// loaded machine that works slowly is never cut short.
pub async fn eventually(rig: &Rig, what: &str, check: impl FnMut() -> bool) {
    crate::common::eventually_alive(what, || rig.pulse(), check).await;
}

pub struct Rig {
    /// The connection syncd's `Sync1` is served on.
    pub server: zbus::Connection,
    pub bus: PrivateBus,
    pub known: Known,
    pub hub: Hub,
    pub google: Running<GoogleHandle>,
    pub paths: Paths,
    pub account: AccountDir,
    pub files_shown: Arc<AtomicBool>,
    pub supervisor: StorageSupervisor<Link, Gate>,
    pub accounts: Arc<Grants<Link>>,
    pub network: watch::Receiver<Network>,
    pub _keep: Vec<zbus::Connection>,
    pub _network: watch::Sender<Network>,
}

fn grant(id: &str, kind: CapabilityKind, class: DataClass) -> Grant {
    Grant {
        id: GrantId::parse(id).expect("grant"),
        key: GrantKey {
            app: sync_app(),
            account: AccountId::parse(ACCOUNT).expect("id"),
            kind,
            class,
            usage: Usage::Background,
            space: SpaceScope::Any,
            reach: StorageScope::AppFolder,
        },
        decision: Decision::Allow,
        scope: GrantScope::Always,
        at: UnixSeconds(1),
    }
}

fn endpoint(family: Family, url: &str) -> ServiceEndpoint {
    ServiceEndpoint {
        family,
        url: EndpointUrl::parse(url).expect("url"),
        tls: Tls::Plain,
        login: LoginName("ada@gmail.test".into()),
    }
}

impl Rig {
    /// A supervisor over this rig's accountd and gates (a daemon restarting).
    pub fn new_supervisor(&self) -> StorageSupervisor<Link, Gate> {
        let wiring = Wiring {
            accounts: Arc::clone(&self.accounts),
            hub: self.hub.clone(),
            paths: self.paths.clone(),
            settings: quick(),
            network: self.network.clone(),
            owners: Access::default(),
            clock: sync_core::Clock::new(base_clock::SystemClock),
            nonce: "t1".to_owned(),
            wall: Arc::new(base_time::ManualClock::at_ms(1_700_000_000_000)),
        };
        StorageSupervisor::new(
            wiring,
            Gate {
                real: ClientStorageGrants::new(Arc::clone(&self.accounts)),
                files: Arc::clone(&self.files_shown),
            },
            StorageConfig::default(),
        )
    }
}

/// The rig, its account holding the Files grant.
pub async fn rig() -> Rig {
    let google = FakeGoogle::start_fixed(DRIVE_BEARER).await.expect("google");
    google.drive_set_limit(1_000_000_000);
    let base = google.base_url().to_owned();
    let provider = FakeProvider::from_file(PROVIDER);
    let spec = provider.spec();
    let account = Account {
        id: AccountId::parse(ACCOUNT).expect("id"),
        provider: spec.id.clone(),
        label: AccountLabel("ada@gmail.test".into()),
        state: AccountState::Ok,
        auth: AuthKind::OAuthPkce,
        capabilities: spec
            .capabilities
            .iter()
            .map(|row| Claim {
                subject: Subject::Account,
                offer: Offer::Present(row.capability.clone()),
                provenance: Provenance::Declared,
            })
            .collect(),
        restriction: Restriction::none(),
        endpoints: vec![
            endpoint(Family::GoogleDrive, &format!("{base}/drive/v3")),
        ],
    };
    let secrets = MemorySecrets::default();
    secrets
        .put(
            &SecretKey {
                account: account.id.clone(),
                purpose: SecretPurpose::OAuthRefresh,
            },
            &Credential::OAuth {
                access: SecretText::new(SECRET_ACCESS),
                refresh: SecretText::new(SECRET_REFRESH),
                expires_at: UnixSeconds(1),
                granted: account_core::GrantedScopes::default(),
            },
        )
        .await
        .expect("secret");

    let bus = PrivateBus::start();
    let hosted = host(
        provider,
        Registry {
            grants: vec![grant(
                "files-grant",
                CapabilityKind::Storage,
                DataClass::Files,
            )],
            accounts: vec![account],
            toggles: vec![],
        },
        secrets,
    );
    let accounts = hosted.accounts;

    let known = Known::default();
    let hub = Hub::default();
    let server = bus.connect().await;
    serve(&server, hub.clone(), known.clone())
        .await
        .expect("sync1");

    let home = bus.scratch().join("syncd-home");
    let paths = Paths::resolve(|name| match name {
        "HOME" => Some(home.display().to_string()),
        _ => None,
    })
    .expect("paths");
    let (network_keeps, network) = watch::channel(Network::Unmetered);
    let mut rig = Rig {
        server: server.clone(),
        bus,
        known,
        hub,
        google,
        paths,
        account: AccountDir::parse(SEGMENT).expect("segment"),
        files_shown: Arc::new(AtomicBool::new(true)),
        // Replaced just below, once the rig it is made from exists.
        supervisor: placeholder(&accounts, &network),
        accounts,
        network,
        _keep: vec![server],
        _network: network_keeps,
    };
    rig.supervisor = rig.new_supervisor();
    rig
}

/// A supervisor that is never ticked, to fill the field until the real one can be made.
fn placeholder(
    accounts: &Arc<Grants<Link>>,
    network: &watch::Receiver<Network>,
) -> StorageSupervisor<Link, Gate> {
    let hub = Hub::default();
    let paths = Paths::resolve(|_| Some("/nonexistent".into())).expect("paths");
    StorageSupervisor::new(
        Wiring {
            accounts: Arc::clone(accounts),
            hub,
            paths,
            settings: quick(),
            network: network.clone(),
            owners: Access::default(),
            clock: sync_core::Clock::new(base_clock::SystemClock),
            nonce: "t1".to_owned(),
            wall: Arc::new(base_time::ManualClock::at_ms(1_700_000_000_000)),
        },
        Gate {
            real: ClientStorageGrants::new(Arc::clone(accounts)),
            files: Arc::new(AtomicBool::new(false)),
        },
        StorageConfig::default(),
    )
}

/// A client of the bus named `name`, as the app it is.
pub async fn client_of(rig: &Rig, name: &str) -> zbus::Connection {
    client(&rig.bus, &rig.known, name, CallerRole::App).await
}

pub fn local(rig: &Rig, rel: &str) -> std::path::PathBuf {
    rig.paths.storage_dir(&rig.account).join(rel)
}
