//! Storage as syncd runs it.
//!
//! The supervisor that turns a grant on a Microsoft or Google account into a running mirror.
//!
//! - `folder`: [`FolderDataset`], a plain directory as a two-way dataset.
//! - `grants`: which accounts syncd holds a Storage grant for ([`StorageGrants`]).
//! - `supervisor`: [`StorageSupervisor`], one mirror per granted account and kind
//!   ([`StorageKind`]): the app folder at `$XDG_DATA_HOME/bardo/sync/storage/<account>/` (`OneDrive`'s
//!   or Drive's, by the endpoint the account has), and the whole drive's listing
//!   ([`crate::drive`]) of an account the person turned on "Show in Files" for.
//!
//! A person needs: a Microsoft or Google account in accountd, and a grant for `org.bardo.Sync`
//! made in Settings (class Files).

mod folder;
mod grants;
mod supervisor;

pub use folder::{FolderDataset, SLUG as APP_FOLDER_SLUG};
pub use grants::{
    AppFolderStore, ClientStorageGrants, StorageGrants, StorageKind, app_folder_store, drive_need,
    storage_need,
};
pub use supervisor::{DriveMount, FILES_APP, StorageConfig, StorageSupervisor};
