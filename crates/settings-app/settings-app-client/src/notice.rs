//! What a pane has to tell the person, as facts. The window turns each into a sentence; the client
//! never words a line that is not the service's own.

use settings_app_model::{AccountsNotice, SyncNowEnd};

/// Something that ended, or went wrong, that the person is told.
#[derive(Debug, Clone, PartialEq)]
pub enum Notice {
    /// A service's own words.
    Words(String),
    /// A join of a network ended without the network.
    CouldNotJoin,
    /// The files of a held deletion could not be removed.
    HoldNotRemoved,
    /// The Accounts pane has something to say.
    Account(AccountsNotice),
    /// The sync service answered "Sync now".
    SyncNow(SyncNowEnd),
}
