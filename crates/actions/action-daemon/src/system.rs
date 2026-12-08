//! All the system seams behind `action_router::Seams`.

use crate::audit::JournalSink;
use crate::grants::FileGrants;
use crate::link::DbusLink;
use crate::sheet::SheetConfirmer;
use action_router::Seams;
use base_clock::SystemClock;

/// The seams of the running daemon.
///
/// Apps and the sheet are over the session bus, the consent store is a file, the event log is the
/// journal.
#[derive(Debug)]
pub struct SystemSeams {
    /// The apps.
    pub link: DbusLink,
    /// The sheet.
    pub confirmer: SheetConfirmer,
    /// The consent store.
    pub grants: FileGrants,
    /// The event log.
    pub sink: JournalSink,
    /// The clock.
    pub clock: SystemClock,
}

impl Seams for SystemSeams {
    type Link = DbusLink;
    type Confirm = SheetConfirmer;
    type Grants = FileGrants;
    type Sink = JournalSink;
    type Time = SystemClock;

    fn link(&self) -> &DbusLink {
        &self.link
    }
    fn confirmer(&self) -> &SheetConfirmer {
        &self.confirmer
    }
    fn grants(&self) -> &FileGrants {
        &self.grants
    }
    fn sink(&self) -> &JournalSink {
        &self.sink
    }
    fn clock(&self) -> &SystemClock {
        &self.clock
    }
}
