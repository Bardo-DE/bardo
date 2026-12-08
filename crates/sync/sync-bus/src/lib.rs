//! The sync service's bus interfaces and vocabulary: syncd's datasets (`Sync`), the drives shown in Files
//! (`Storage`), with the bus names, object paths and keys that go with them. Each interface is written once under account-dbus's
//! `#[bus_interface]`, which makes its proxy, the trait the daemon implements and the object that
//! serves it; the checked-in `dbus/*.xml` must equal the introspection (`tests/it/introspection.rs`).
#![expect(
    missing_docs,
    reason = "lints baseline: this crate documents its public items when its domain is refactored (plan phases 3-7)"
)]

mod interface;
mod names;
pub mod roles;
mod storage;

use dbus_kit::{Document, Unserved};

pub use interface::{SyncProxy, SyncServed, SyncServer};
pub use names::*;
pub use storage::{
    DRIVE_KEY_ACCOUNT, DRIVE_KEY_LABEL, DRIVE_KEY_LOCAL, DRIVE_KEY_PATH, DRIVE_KEY_PROVIDER,
    DRIVE_KEY_STATE, DRIVE_KEY_TOTAL, DRIVE_KEY_USED, DRIVE_KEY_WORDS, DriveState, DrivesChanged,
    DrivesChangedStream, ITEM_KEY_FRACTION, ITEM_KEY_KEPT, ITEM_KEY_KIND, ITEM_KEY_OTHER,
    ITEM_KEY_STATE, ITEM_KEY_URL, ITEM_KEY_WORDS, ItemDetails, ItemKind, ItemState, ItemsChanged,
    ItemsChangedStream, Refused, Saved, StorageProxy, StorageServed, StorageServer,
};

/// `org.bardo.Sync1`.
pub const SYNC: Document = Document {
    file_name: "org.bardo.Sync1.xml",
    interfaces: &[SyncServed::<Unserved>::introspect],
};
/// `org.bardo.Storage1`, on syncd's bus name.
pub const STORAGE: Document = Document {
    file_name: "org.bardo.Storage1.xml",
    interfaces: &[StorageServed::<Unserved>::introspect],
};
