//! The supervisor of Storage: every `rescan` it asks accountd which grants syncd holds (for each
//! [`StorageKind`]) and keeps one running mirror per granted account and kind.
//!
//! - `AppFolder` (`DataClass::Files`): the account's app folder as a two-way [`FolderDataset`]
//!   at `$XDG_DATA_HOME/bardo/sync/storage/<account>/`, one dataset `<account>/storage_app_folder`
//!   (owner `org.bardo.Files`), over a [`graph_replica`] relay of the grant for a `OneDrive`
//!   account or a [`gdrive_replica`] relay for a Google one. Which one is read from the
//!   endpoint the account's candidate lists ([`app_folder_store`]), never from the provider.
//! - `Drive` (`DataClass::Files`, a grant that reaches the whole store): the whole drive's
//!   listing into `<account>/storage_drive` ([`crate::drive::keep_listing`]), every
//!   [`StorageConfig::drive_every`]. It is no dataset of the hub: nothing syncs, it is listed.
//!
//! A new grant starts its mirror. A grant that is gone (revoked, or the account removed) stops
//! it: its datasets leave the hub (so `Sync1` stops listing them) and its engines end. What the
//! mirror kept is **not** deleted when only the grant goes: the files are the person's own, and
//! may hold edits that were never uploaded, so a new grant picks the folder up again; the
//! account's removal wipes it (`removal`). An accountd that cannot be asked changes nothing.

use super::folder::{FolderDataset, SLUG};
use super::grants::{AppFolderStore, StorageGrants, StorageKind, app_folder_store};
use crate::drive::{
    self, CacheKnob, DriveReplica, DriveSet, Listed, LiveDrive, SIGN_IN_WORDS, UNREADABLE_WORDS,
};
use account_client::GrantsLink;
use account_core::{AppName, Candidate};
use drive_cache::{Drive, DriveConfig, FreeSpace};
use drive_core::{CacheLimit, ReplicaSource};
use drive_fuse::{DriveFs, Mounter};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;
use sync_bus::DriveState;
use sync_core::{DriveWrite, Replica};
use sync_driver::Driver;
use sync_driver::clock::Wall;
use sync_driver::hub::{Access, DatasetName};
use sync_engine::dataset::Dataset;
use sync_engine::engine::Engine;
use sync_engine::scheduler::next_look;
use sync_journal_sqlite::{DriveJournal, Journal};
use sync_pim_mirror::Wiring;
use sync_relay::gdrive::gdrive_replica;
use sync_relay::graph::graph_replica;
use sync_xdg::AccountDir;
use tokio::sync::{Notify, watch};
use tokio::task::JoinHandle;

/// The app that owns the app folder mirror's dataset (it settles its conflicts).
pub const FILES_APP: &str = "org.bardo.Files";

/// How the supervisor behaves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageConfig {
    /// How often grants are read again.
    pub rescan: Duration,
    /// Who owns the app folder dataset.
    pub files_owners: Access,
    /// How often a whole drive's listing reads its changes.
    pub drive_every: Duration,
    /// Whether a drive is shown as a folder at `~/Cloud/<Drive>`.
    pub mount: DriveMount,
    /// The cache limit the drives start with (Settings' `storage.cache_limit` changes it).
    pub cache_limit: CacheLimit,
    /// How each drive finds the free space keeping it downloaded whole is held against.
    pub free_space: FreeSpace,
}

/// How a drive shown in Files is put at its path.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum DriveMount {
    /// Not at all: its files are served on the bus only, and nothing is mounted (what a library
    /// user and the tests get unless they ask).
    #[default]
    Off,
    /// Mounted through FUSE as this mounter says (what the daemon does). A computer that cannot
    /// mount it reads the drive `error` with plain words.
    Fuse(Mounter),
}

fn owned_by(app: &str) -> Access {
    Access {
        owners: AppName::parse(app).into_iter().collect(),
    }
}

impl Default for StorageConfig {
    fn default() -> Self {
        Self {
            rescan: Duration::from_secs(600),
            files_owners: owned_by(FILES_APP),
            drive_every: Duration::from_secs(300),
            mount: DriveMount::Off,
            cache_limit: CacheLimit::Automatic,
            free_space: FreeSpace::Measured,
        }
    }
}

enum Running {
    /// The app folder mirror, over either store.
    Folder {
        name: DatasetName,
        task: JoinHandle<()>,
    },
    /// The whole drive: its listing, its cache limit's follower, and its folder.
    Drive {
        task: JoinHandle<()>,
        limit: JoinHandle<()>,
        id: String,
        path: std::path::PathBuf,
    },
}

impl std::fmt::Debug for Running {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.names()).finish()
    }
}

impl Running {
    fn names(&self) -> Vec<DatasetName> {
        match self {
            Running::Folder { name, .. } => vec![name.clone()],
            Running::Drive { .. } => Vec::new(),
        }
    }
}

/// Keeps the Storage mirrors of every granted account.
#[derive(Debug)]
pub struct StorageSupervisor<T: GrantsLink, G> {
    wiring: Wiring<T>,
    grants: G,
    config: StorageConfig,
    running: BTreeMap<(AccountDir, StorageKind), Running>,
    silent: BTreeSet<StorageKind>,
    drives: DriveSet,
    limit: CacheKnob,
}

fn seed_of(text: &str) -> u64 {
    u64::from_be_bytes(
        Sha256::digest(text.as_bytes())[..8]
            .try_into()
            .unwrap_or([0; 8]),
    )
}

impl<T, G> StorageSupervisor<T, G>
where
    T: GrantsLink + 'static,
    G: StorageGrants + 'static,
{
    /// A supervisor over `wiring` (its `owners` are not used: `config` names the owners of each
    /// kind), asking `grants`.
    pub fn new(wiring: Wiring<T>, grants: G, config: StorageConfig) -> Self {
        let drives = DriveSet::default().with_settings(wiring.paths.settings.clone());
        Self {
            wiring,
            grants,
            running: BTreeMap::new(),
            silent: BTreeSet::new(),
            drives,
            limit: Arc::new(watch::channel(config.cache_limit).0),
            config,
        }
    }

    /// The drives shown in Files, as `org.bardo.Storage1` serves them: kept current by every
    /// `tick`.
    pub fn drive_set(&self) -> DriveSet {
        self.drives.clone()
    }

    /// The cache limit the drives follow, for Settings to set.
    pub fn cache_knob(&self) -> CacheKnob {
        Arc::clone(&self.limit)
    }

    /// The datasets running now.
    pub fn datasets(&self) -> Vec<DatasetName> {
        self.running.values().flat_map(Running::names).collect()
    }

    /// The accounts whose whole drive is being listed now.
    pub fn drives(&self) -> Vec<AccountDir> {
        self.running
            .keys()
            .filter(|(_, kind)| *kind == StorageKind::Drive)
            .map(|(account, _)| account.clone())
            .collect()
    }

    /// One look: grants, what to start and what to stop. `true` when every step went through;
    /// `false` when accountd could not be asked or a mirror could not be started (the next
    /// look is then soon, see [`next_look`]).
    pub async fn tick(&mut self) -> bool {
        let mut whole = true;
        for kind in StorageKind::ALL {
            let Ok(candidates) = self.grants.granted(kind).await else {
                eprintln!("syncd: cannot ask for the {kind:?} grants; asking again soon");
                whole = false;
                continue;
            };
            if candidates.is_empty() && self.silent.insert(kind) {
                eprintln!(
                    "syncd: no {kind:?} grant on an account it mirrors, so no {kind:?} is mirrored"
                );
            }
            let mut granted: Vec<AccountDir> = Vec::new();
            let folders = drive_folders(&candidates);
            for candidate in &candidates {
                let Some(account) =
                    AccountDir::parse(&base_ids::object_segment(candidate.account.as_str()))
                else {
                    continue;
                };
                granted.push(account.clone());
                let key = (account.clone(), kind);
                // Held while its account is removed: neither started nor shown again.
                if !may_run(&self.drives, kind, &account) {
                    continue;
                }
                let folder = folders.get(&candidate.account).cloned().unwrap_or_default();
                // A drive whose folder name changed (a second account of its provider came or
                // went) is put at its new path; one let go for a removal that did not go
                // through is started again.
                if let Some(Running::Drive { path, id, .. }) = self.running.get(&key)
                    && (*path != self.wiring.paths.cloud.join(&folder)
                        || self.drives.get(id).is_some_and(|live| live.released()))
                    && let Some(running) = self.running.remove(&key)
                {
                    self.retire(running).await;
                }
                if self.running.contains_key(&key) {
                    continue;
                }
                match self.start(kind, &account, candidate, &folder).await {
                    Ok(running) => {
                        self.running.insert(key, running);
                    }
                    Err(why) => {
                        eprintln!(
                            "syncd: cannot mirror {kind:?} of {account}: {why}; trying again soon"
                        );
                        whole = false;
                    }
                }
            }
            let stale: Vec<(AccountDir, StorageKind)> = self
                .running
                .keys()
                .filter(|(account, k)| *k == kind && !granted.contains(account))
                .cloned()
                .collect();
            for key in stale {
                if let Some(running) = self.running.remove(&key) {
                    self.retire(running).await;
                }
            }
        }
        whole
    }

    async fn start(
        &self,
        kind: StorageKind,
        account: &AccountDir,
        candidate: &Candidate,
        folder: &str,
    ) -> Result<Running, String> {
        let wiring = &self.wiring;
        let grant = || candidate.grant.clone();
        match kind {
            StorageKind::AppFolder => {
                let replica_of = |store: AppFolderStore<'_>| match store {
                    AppFolderStore::Graph(e) => graph_replica(
                        Arc::clone(&wiring.accounts),
                        grant(),
                        e.url.clone(),
                        "",
                        wiring.clock.clone(),
                    )
                    .map(Either::Left),
                    AppFolderStore::Drive(e) => gdrive_replica(
                        Arc::clone(&wiring.accounts),
                        grant(),
                        e.url.clone(),
                        "",
                        wiring.clock.clone(),
                    )
                    .map(Either::Right),
                };
                let store = app_folder_store(candidate).ok_or("no Graph or Drive endpoint")?;
                match replica_of(store).map_err(|e| e.to_string())? {
                    Either::Left(replica) => self.start_folder(account, replica),
                    Either::Right(replica) => self.start_folder(account, replica),
                }
            }
            StorageKind::Drive => self.start_drive(account, candidate, folder).await,
        }
    }

    /// The whole drive of `account`, over `OneDrive`'s root or My Drive by the endpoint: its
    /// listing from the tree its journal kept, its files on demand over the journal and a
    /// replica of its own for fetching, and its folder `~/Cloud/<folder>`.
    async fn start_drive(
        &self,
        account: &AccountDir,
        candidate: &Candidate,
        folder: &str,
    ) -> Result<Running, String> {
        let wiring = &self.wiring;
        let store = app_folder_store(candidate).ok_or("no Graph or Drive endpoint")?;
        match store {
            AppFolderStore::Graph(e) => {
                let replica = || {
                    graph_replica(
                        Arc::clone(&wiring.accounts),
                        candidate.grant.clone(),
                        e.url.clone(),
                        "",
                        wiring.clock.clone(),
                    )
                    .map(|r| r.with_root(replica_graph::Root::Drive))
                    .map_err(|e| e.to_string())
                };
                self.run_drive(
                    account,
                    candidate,
                    folder,
                    "OneDrive",
                    replica()?,
                    replica()?,
                )
                .await
            }
            AppFolderStore::Drive(e) => {
                let replica = || {
                    gdrive_replica(
                        Arc::clone(&wiring.accounts),
                        candidate.grant.clone(),
                        e.url.clone(),
                        "",
                        wiring.clock.clone(),
                    )
                    .map(|r| r.with_root(replica_gdrive::Root::Drive))
                    .map_err(|e| e.to_string())
                };
                self.run_drive(
                    account,
                    candidate,
                    folder,
                    "Google Drive",
                    replica()?,
                    replica()?,
                )
                .await
            }
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "wires one drive from its journal to its engines, in order"
    )]
    async fn run_drive<L, F>(
        &self,
        account: &AccountDir,
        candidate: &Candidate,
        folder: &str,
        provider: &'static str,
        listing: L,
        fetch: F,
    ) -> Result<Running, String>
    where
        L: DriveReplica + WithFolders + 'static,
        F: Replica + DriveWrite + 'static,
    {
        let wiring = &self.wiring;
        let journal = Arc::new(
            DriveJournal::open(&drive::journal_path(&wiring.paths, account))
                .map_err(|e| e.to_string())?,
        );
        let listing = listing.with_folders(journal.folders().map_err(|e| e.to_string())?);
        let fetch = Arc::new(fetch);
        // What is changed in the folder is kept in the cache first, then sent through the same
        // replica the bytes come from.
        // Read before the open's await: the watch's guard is not held across it.
        let limit = *self.limit.borrow();
        let files = Drive::open_writable(
            DriveConfig {
                limit,
                free_space: self.config.free_space,
                ..DriveConfig::new(wiring.paths.drive_cache_dir(account))
            },
            Arc::clone(&journal) as Arc<dyn drive_core::Listing>,
            Arc::new(ReplicaSource(Arc::clone(&fetch))),
            Arc::new(ReplicaSource(Arc::clone(&fetch))) as Arc<dyn drive_core::Sink>,
        )
        .await
        .map_err(|e| e.to_string())?;
        let path = wiring.paths.cloud.join(folder);
        // Where what was not uploaded is kept if the account is removed while it is not shown.
        if let Err(why) = drive::note_folder(&wiring.paths, account, folder) {
            eprintln!("syncd: the folder of {account}'s drive was not noted: {why}");
        }
        let live = Arc::new(LiveDrive::new(
            account.as_str().to_owned(),
            account_dbus::accounts::account_path(&candidate.account),
            candidate.label.0.clone(),
            provider,
            path.clone(),
            files.clone(),
        ));
        // Paused before a restart: paused still, before anything is read or sent.
        if self.drives.was_paused(&live.id) {
            live.set_paused(true);
        }
        // Kept downloaded whole before: kept so again, before its listing is read or anything
        // is evicted.
        if self.drives.keeps_all(&live.id) {
            files.set_keep_all(true);
        }
        // The folder is mounted off the runtime's one thread: asking bardo-drive-mount, or running
        // fusermount3, waits on another process (bounded, but not for the runtime to sit on).
        let mounting = match &self.config.mount {
            DriveMount::Off => None,
            DriveMount::Fuse(mounter) => {
                let fs = DriveFs::new(
                    files.clone(),
                    tokio::runtime::Handle::current(),
                    Arc::clone(&self.wiring.wall),
                );
                let (mounter, path, live, set) = (
                    mounter.clone(),
                    path.clone(),
                    Arc::clone(&live),
                    self.drives.clone(),
                );
                let account = account.to_string();
                Some(tokio::task::spawn_blocking(move || {
                    match mounter.mount(fs, &path) {
                        Ok(mount) => Some(mount),
                        Err(why) => {
                            eprintln!("syncd: {account} is not shown at {}: {why}", path.display());
                            live.set_unshown(crate::words::unshown(&why));
                            set.tell_drives();
                            None
                        }
                    }
                }))
            }
        };
        if let Some(mounting) = mounting {
            live.set_mounting(mounting);
        }
        self.drives.insert(Arc::clone(&live));
        let mut knob = self.limit.subscribe();
        let follower = files.clone();
        let limit = tokio::spawn(async move {
            while knob.changed().await.is_ok() {
                let limit = *knob.borrow_and_update();
                follower.set_limit(limit);
            }
        });
        let set = self.drives.clone();
        let weak = Arc::downgrade(&live);
        let told = move |pass: &Result<drive::Pass, sync_journal_sqlite::SqliteError>| {
            let Some(live) = weak.upgrade() else { return };
            let (state, words) = match pass {
                Ok(pass) => match pass.outcome {
                    Listed::Done => (DriveState::Ready, None),
                    Listed::Retry(_) => (DriveState::Offline, None),
                    Listed::NeedsConsent | Listed::Unauthorized => {
                        (DriveState::NeedsSignIn, Some(SIGN_IN_WORDS))
                    }
                    Listed::Gone => (DriveState::Error, Some(UNREADABLE_WORDS)),
                },
                Err(_) => (DriveState::Error, Some(UNREADABLE_WORDS)),
            };
            live.drive.set_offline(state == DriveState::Offline);
            live.drive.set_signed_out(state == DriveState::NeedsSignIn);
            if live.set_listed(state, words) {
                set.tell_drives();
            }
            if reconciles(pass) {
                live.drive.listing_changed();
            }
            let (fetch, set, live) = (Arc::clone(&fetch), set.clone(), Arc::clone(&live));
            tokio::spawn(async move {
                if let Ok(quota) = fetch.quota().await {
                    live.drive.set_quota(quota.used.0, quota.total.map(|t| t.0));
                    set.tell_drives();
                }
            });
        };
        let task = tokio::spawn(drive::keep_listing_told(
            journal,
            listing,
            self.config.drive_every,
            live.paused(),
            files.listing_wanted(),
            told,
        ));
        Ok(Running::Drive {
            task,
            limit,
            id: live.id.clone(),
            path,
        })
    }

    /// The app folder mirror of `account` over `replica`.
    fn start_folder<R: Replica + 'static>(
        &self,
        account: &AccountDir,
        replica: R,
    ) -> Result<Running, String> {
        let wiring = &self.wiring;
        let journal =
            Journal::open(&wiring.paths.journal(account, SLUG)).map_err(|e| e.to_string())?;
        let folder = wiring.paths.storage_dir(account);
        // The person drops files here; making it now lets them see where.
        let _ = std::fs::create_dir_all(&folder);
        let dataset = FolderDataset::new(folder);
        let name = DatasetName {
            account: account.clone(),
            dataset: dataset.id(),
        };
        let engine = Engine::new(
            replica,
            dataset,
            journal,
            Wall::scaled(wiring.settings.time_scale),
        );
        let handle = wiring
            .hub
            .register(name.clone(), self.config.files_owners.clone());
        let driver = Driver::new(
            engine,
            handle,
            wiring.settings,
            wiring.network.clone(),
            Arc::new(Notify::new()),
            seed_of(&format!("{account}/{SLUG}")),
        );
        Ok(Running::Folder {
            name,
            task: tokio::spawn(driver.run()),
        })
    }

    /// Stops a mirror: its datasets leave the hub, waiting for a cycle in flight, then its
    /// engines end. Its files and journals stay.
    async fn retire(&self, running: Running) {
        for name in running.names() {
            self.wiring.hub.stop(&name).await;
        }
        match running {
            Running::Folder { task, .. } => task.abort(),
            Running::Drive {
                task, limit, id, ..
            } => {
                task.abort();
                limit.abort();
                if let Some(live) = self.drives.remove(&id)
                    && let Err(why) = live.take_away().await
                {
                    eprintln!("syncd: a drive's folder was not taken away: {why}");
                }
            }
        }
    }

    /// Runs `tick` every `rescan`, for as long as the task lives; after a look that could not
    /// do all it meant to, again soon and then less often (a passing error is never a stop
    /// until the next rescan).
    pub fn spawn(mut self) -> JoinHandle<()> {
        tokio::spawn(async move {
            let mut failures = 0u32;
            loop {
                failures = if self.tick().await {
                    0
                } else {
                    failures.saturating_add(1)
                };
                tokio::time::sleep(next_look(self.config.rescan, failures)).await;
            }
        })
    }
}

/// Whether the files on demand are reconciled with the listing after `pass`: only once it
/// ended caught up. What a pass cut short (offline, refused, failed) lacks is not gone from the
/// drive, so nothing cached or kept is dropped against it.
fn reconciles(pass: &Result<drive::Pass, sync_journal_sqlite::SqliteError>) -> bool {
    matches!(pass, Ok(pass) if pass.outcome == Listed::Done)
}

/// A drive replica that starts from a tree a journal kept.
trait WithFolders: Sized {
    fn with_folders(self, folders: sync_core::Folders) -> Self;
}

impl<H: http_core::Http> WithFolders for replica_graph::GraphReplica<H> {
    fn with_folders(self, folders: sync_core::Folders) -> Self {
        replica_graph::GraphReplica::with_folders(self, folders)
    }
}

impl<H: http_core::Http> WithFolders for replica_gdrive::GdriveReplica<H> {
    fn with_folders(self, folders: sync_core::Folders) -> Self {
        replica_gdrive::GdriveReplica::with_folders(self, folders)
    }
}

/// Whether the dataset `kind` of `account` may be started or shown again now: not a drive held
/// while its account is removed.
fn may_run(drives: &DriveSet, kind: StorageKind, account: &AccountDir) -> bool {
    kind != StorageKind::Drive || !drives.is_held(account.as_str())
}

/// Each drive's folder name in `~/Cloud`, by account: its provider's ("`OneDrive`", "Google
/// Drive"), with the account's label when one provider has two.
fn drive_folders(candidates: &[Candidate]) -> BTreeMap<account_core::AccountId, String> {
    let provider = |c: &Candidate| match app_folder_store(c) {
        Some(AppFolderStore::Graph(_)) => "OneDrive",
        _ => "Google Drive",
    };
    folder_names(
        candidates
            .iter()
            .map(|c| (c.account.clone(), provider(c), c.label.0.as_str())),
    )
}

/// The folder name of each `(account, provider, label)`: the provider's name, with the label
/// after it when a provider has two, a `/` shown as drive-core's `naming` shows it, and two
/// that would still be one name told apart as drive-core's `naming` tells a folder's items apart ("`OneDrive` (Work)",
/// "`OneDrive` (Work) 2"), the account first by id keeping it, so a folder is never shared and
/// keeps its name across restarts.
fn folder_names<'a>(
    drives: impl IntoIterator<Item = (account_core::AccountId, &'a str, &'a str)>,
) -> BTreeMap<account_core::AccountId, String> {
    let mut drives: Vec<_> = drives.into_iter().collect();
    drives.sort_by(|a, b| a.0.cmp(&b.0));
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    for (_, provider, _) in &drives {
        *count.entry(provider).or_default() += 1;
    }
    let bases: Vec<String> = drives
        .iter()
        .map(
            |(_, provider, label)| match count.get(provider).copied().unwrap_or(0) {
                0 | 1 => (*provider).to_owned(),
                _ => drive_core::naming::shown_base(&format!("{provider} ({label})")),
            },
        )
        .collect();
    drives
        .into_iter()
        .zip(drive_core::naming::assign(&bases))
        .map(|((account, _, _), folder)| (account, folder))
        .collect()
}

/// Two replica types, so one `match` can build either.
enum Either<A, B> {
    Left(A),
    Right(B),
}

impl<T: GrantsLink, G> Drop for StorageSupervisor<T, G> {
    fn drop(&mut self) {
        for running in self.running.values() {
            match running {
                Running::Folder { task, .. } => task.abort(),
                Running::Drive { task, limit, .. } => {
                    task.abort();
                    limit.abort();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sync_core::RetryAfter;

    #[test]
    fn only_a_pass_that_ended_caught_up_reconciles_the_cache() {
        let ended = |outcome| -> Result<drive::Pass, sync_journal_sqlite::SqliteError> {
            Ok(drive::Pass {
                outcome,
                ..drive::Pass::default()
            })
        };
        assert!(reconciles(&ended(Listed::Done)));
        for cut in [
            Listed::Retry(RetryAfter(30)),
            Listed::NeedsConsent,
            Listed::Unauthorized,
            Listed::Gone,
        ] {
            assert!(!reconciles(&ended(cut)), "{cut:?}");
        }
        assert!(!reconciles(&Err(
            sync_journal_sqlite::SqliteError::Corrupt("a test".into())
        )));
    }

    #[tokio::test]
    async fn a_drive_held_while_its_account_is_removed_is_not_started() {
        let root_guard = crate::testing::scratch("held-drive");
        let root = root_guard.path().to_owned();
        let paths = sync_xdg::Paths {
            journals: root.join("state/bardo/sync"),
            mirrors: root.join("data/bardo/sync/vdir"),
            callers_system: root.join("none"),
            callers_user: root.join("none"),
            cloud: root.join("Cloud"),
            drive_cache: root.join("cache/bardo/sync/drives"),
            settings: root.join("none"),
        };
        let account = AccountDir::parse("one").expect("account");
        let drives = DriveSet::default();
        assert!(may_run(&drives, StorageKind::Drive, &account));
        drives.retire(&paths, &account).await.expect("held");
        assert!(!may_run(&drives, StorageKind::Drive, &account), "held");
        assert!(may_run(&drives, StorageKind::AppFolder, &account));
        drives.release("one");
        assert!(
            may_run(&drives, StorageKind::Drive, &account),
            "the account stays"
        );
        drives.retire(&paths, &account).await.expect("held");
        drives.forget("one");
        assert!(may_run(&drives, StorageKind::Drive, &account), "gone");
    }

    #[test]
    fn two_drives_never_share_a_folder() {
        let id = |n: &str| account_core::AccountId::parse(n).expect("id");
        let names = folder_names([
            (id("acct-b"), "OneDrive", "Work"),
            (id("acct-a"), "OneDrive", "Work"),
            (id("acct-c"), "OneDrive", "a/b"),
            (id("acct-d"), "Google Drive", "Home"),
        ]);
        assert_eq!(names[&id("acct-a")], "OneDrive (Work)");
        assert_eq!(names[&id("acct-b")], "OneDrive (Work) 2");
        assert_eq!(names[&id("acct-c")], "OneDrive (a\u{FF0F}b)");
        assert_eq!(names[&id("acct-d")], "Google Drive");
    }
}
