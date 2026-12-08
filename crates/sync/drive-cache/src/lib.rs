//! A drive's files on demand, kept on the local disk under a tokio runtime: the cache under one
//! directory, with no file system in it. The data and rules it keeps (the listing, names, link
//! files, the index, the tree as shown, states) are drive-core's; what a FUSE adapter
//! (drive-fuse) or a bus interface asks of a drive is asked of a [`Drive`].
//!
//! - [`Drive`]: the content cache under one directory, one file per item keyed by its id and
//!   version and an index of what is there (the whole file or the ranges fetched), whether it is
//!   kept, its size and when it was last opened. A read waits for the chunk it needs while the
//!   rest is fetched in chunks through a [`Source`](drive_core::Source) (`ReplicaSource` over
//!   sync-core's `Replica::fetch`), never the whole file in memory. Keep Downloaded, Remove
//!   Download, Download Now, eviction oldest-opened first past a
//!   [`CacheLimit`](drive_core::CacheLimit) (kept and open files are never evicted), and each
//!   item's [`Status`](drive_core::Status) as Files shows it.
//! - **Changes made here** ([`Drive::open_writable`]): new files and folders, bytes written,
//!   renames and moves (saving by rename over a file among them) and removals are kept in the
//!   cache first, in a queue in its index, and sent through a [`Sink`](drive_core::Sink)
//!   (sync-core's `DriveWrite`) once a file is closed and quiet for [`QUIET`]. Lock files and the
//!   desktop's trash stay here (`drive_core::local_only`).

mod drive;
mod hash;
mod index_file;

pub use drive::{
    Drive, DriveConfig, DriveError, FreeSpace, QUIET, ReadError, WriteError, WriteHandle,
};
