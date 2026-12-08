//! accountd's registry file (the accounts service PLAN §2.3): [`FileStore`] keeps `registry.json` in
//! a directory the host chooses, saved atomically with the previous file kept as
//! `registry.json.bak`, behind account-core's [`RegistryStore`](account_core::store::RegistryStore)
//! seam. accountd resolves its directory once (the binary reads `$XDG_STATE_HOME/bardo/accounts`;
//! the store reads no environment). A file that cannot be read is refused and never written over,
//! and [`registry_words`] is how the refusal is told to the person.
//!
//! The file calls run on tokio's blocking pool, which is why this is not in account-core: it
//! depends on no executor (`cargo xtask check layers` holds it to that).

mod file;
mod words;

pub use file::{FileStore, RegistryError};
pub use words::registry_words;

/// The exit status of a daemon that refused the registry file (`EX_CONFIG`). `bardo-accountd.service`
/// names it in `RestartPreventExitStatus=`, so the unit stops instead of restarting.
pub const EXIT_REGISTRY_REFUSED: u8 = 78;
