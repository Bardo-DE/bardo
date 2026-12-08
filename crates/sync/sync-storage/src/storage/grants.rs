//! Which accounts syncd may mirror Storage from: the ones it holds a grant for, by what the grant
//! is for ([`StorageKind`]). Like the PIM grants, the answer comes from `Accounts::find`, which
//! lists only grants syncd already holds: a grant exists when the person makes one in Settings (or
//! a test seeds one), since a daemon cannot draw a consent sheet.
//!
//! Which service an account is reached through is read from the endpoints its candidate lists,
//! never from the provider's name: a `graph` endpoint is `OneDrive`'s app folder, a `google_drive`
//! endpoint is Drive's app data folder.

use account_capability::{Access, Delta, StorageScope};
use account_client::{Found, Grants, GrantsLink};
use account_core::consent::Usage;
use account_core::{Candidate, DataClass, Family, ServiceEndpoint};
use account_match::Need;
use account_match::StorageNeed;
use std::sync::Arc;
use sync_pim_mirror::AccountdUnavailableError;

/// What a Storage grant of syncd's is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum StorageKind {
    /// The account's app folder, mirrored two ways into a local folder.
    AppFolder,
    /// The whole drive, listed for Files (a grant that reaches the whole store, made by "Show
    /// in Files"): `OneDrive`'s or My Drive, by the endpoint.
    Drive,
}

impl StorageKind {
    /// Every kind.
    pub const ALL: [StorageKind; 2] = [StorageKind::AppFolder, StorageKind::Drive];
}

/// The need syncd asks accounts to meet: read and write the app folder and poll it.
#[must_use]
pub fn storage_need() -> Need {
    Need::Storage(StorageNeed::new(
        Access::ReadWrite,
        Delta::Poll,
        StorageScope::AppFolder,
        false,
    ))
}

/// The need of the whole drive ("Show in Files"): read and write all of it and poll it. An
/// account fits it only once it was given that access (the account service's `extend_access`).
#[must_use]
pub fn drive_need() -> Need {
    Need::Storage(StorageNeed::new(
        Access::ReadWrite,
        Delta::Poll,
        StorageScope::Full,
        false,
    ))
}

/// The store an app folder mirror runs over, by the endpoint the candidate lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppFolderStore<'a> {
    /// `OneDrive`'s app folder, over Graph.
    Graph(&'a ServiceEndpoint),
    /// Drive's app data folder.
    Drive(&'a ServiceEndpoint),
}

/// The app folder store a candidate is reached through: Graph, else Drive.
pub fn app_folder_store(candidate: &Candidate) -> Option<AppFolderStore<'_>> {
    let by = |family: Family| candidate.endpoints.iter().find(|e| e.family == family);
    by(Family::Graph)
        .map(AppFolderStore::Graph)
        .or_else(|| by(Family::GoogleDrive).map(AppFolderStore::Drive))
}

/// Whether a candidate is one `kind` can run over.
fn runs_over(kind: StorageKind, candidate: &Candidate) -> bool {
    match kind {
        StorageKind::AppFolder | StorageKind::Drive => app_folder_store(candidate).is_some(),
    }
}

/// The granted accounts of a kind.
pub trait StorageGrants: Send + Sync {
    /// Every account syncd holds a grant of this kind for that is reached over a service it
    /// mirrors to (Graph, Drive's app data folder), one candidate each; none is
    /// an empty list. `Err` is that accountd could not be asked:
    /// nothing is known, so nothing is stopped, and the next look asks again.
    fn granted(
        &self,
        kind: StorageKind,
    ) -> impl Future<Output = Result<Vec<Candidate>, AccountdUnavailableError>> + Send;
}

/// [`StorageGrants`] over an accountd connection.
#[derive(Debug)]
pub struct ClientStorageGrants<T> {
    accounts: Arc<Grants<T>>,
}

impl<T> ClientStorageGrants<T> {
    /// Grants as `accounts` finds them.
    #[must_use]
    pub fn new(accounts: Arc<Grants<T>>) -> Self {
        Self { accounts }
    }
}

impl<T: GrantsLink> StorageGrants for ClientStorageGrants<T> {
    async fn granted(&self, kind: StorageKind) -> Result<Vec<Candidate>, AccountdUnavailableError> {
        let need = match kind {
            StorageKind::AppFolder => storage_need(),
            StorageKind::Drive => drive_need(),
        };
        let found = self
            .accounts
            .find(&need, DataClass::Files, Usage::Background)
            .await
            .map_err(AccountdUnavailableError)?;
        let mut candidates = match found {
            Found::One(one) => vec![one],
            Found::Several(several) => several,
            Found::NeedsConsent(_) | Found::None(_) => Vec::new(),
        };
        candidates.retain(|c| runs_over(kind, c));
        Ok(candidates)
    }
}
