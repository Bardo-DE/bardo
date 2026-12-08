//! A drive's files on demand, as data and rules: no disk, no runtime and no file system in it.
//! What drive-cache (the cache on the disk), drive-fuse (the mount) and a bus interface build
//! over, and what the listing's owner implements.
//!
//! - [`Listing`]: the drive's entries by id, parent and name, as the listing keeps them (syncd
//!   implements it on its drive journal).
//! - [`naming`]: the names items are shown by. A `/` in a name is shown as `／` (U+FF0F); of two
//!   items with one name in one folder the oldest by id keeps it and the others are "Name 2.ext",
//!   "Name 3.ext". One place, and the same every time the same listing is read.
//! - [`online`]: an online document (a Google Doc, Sheet, Slides, a shortcut) is a small link file
//!   `<name>.gdoc` (`.gsheet`, `.gslides`, `.glink`) whose content is made here,
//!   `{"url": "...", "doc_id": "..."}`; read-only and never cached.
//! - [`local_only`]: lock files and the desktop's trash stay on this computer.
//! - [`index`]: what the cache holds and what was changed here and not sent yet, as data, with the
//!   rules that keep it consistent; [`ranges`] are the parts of a file that are there.
//! - [`view`]: the tree as shown, the listing with those changes laid over it; [`state`]: where
//!   each item stands, and how a folder's state follows from its files'.
//! - [`hash`]: the hashes a drive reports, as lowercase hex, computed over bytes.
//! - [`Source`] and [`Sink`]: where a drive's bytes come from and its changes go
//!   ([`ReplicaSource`] over sync-core's `Replica` and `DriveWrite`).
//!
//! ```
//! use drive_core::naming;
//!
//! assert_eq!(naming::shown_base("A/B report.pdf"), "A／B report.pdf");
//! assert_eq!(naming::numbered("Plan.docx", 2), "Plan 2.docx");
//! ```

pub mod hash;
pub mod index;
mod limit;
mod listing;
pub mod local_only;
pub mod naming;
mod node;
pub mod online;
pub mod ranges;
mod reason;
mod sink;
mod source;
pub mod state;
pub mod view;

pub use limit::{AUTOMATIC_FLOOR, CacheLimit};
pub use listing::{Entry, Listing, ListingError};
pub use node::{Attrs, Changed, DEPTH, Node, NodeId, NodeKind, ROOT_INO, ino_for, key_text};
pub use reason::SkipError;
pub use sink::{Sending, Sink};
pub use source::{CopyError, Exporting, Fetching, ReplicaSource, Source, SourceError};
pub use state::{ItemState, Status};
pub use sync_core::{ContentHash, RemoteId};
