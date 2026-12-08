//! What syncd may keep of an account, and the grant that says so. syncd is a daemon of its own as
//! far as consent goes (`org.bardo.Sync`): its mirrors run only for an account it holds a
//! `Storage` grant for, with usage `Background` and the class `Files` (the app folder). accountd
//! asks the person for the grant in its consent sheet the first time a sync switch is turned on for
//! an account, and keeps the answer. The grants are syncd's own, as accountd lists them for it, so
//! a key is compared apart from the app, which is whoever accountd judges the connection to be.

use account_capability::StorageScope;
use account_capability::{Capability, CapabilityKind, Offer};
use account_core::AccountId;
use account_core::{Account, AppId, AppName, DataClass, Family, Isolation, SpaceScope};
use account_core::{
    GrantKey,
    consent::{Decision, Grant, Usage},
};
use account_match::{Match, matches};
use sync_storage::storage::drive_need;

/// syncd as an app of consent: a native daemon, as the caller table names it.
///
/// # Panics
///
/// Never in practice: it panics only if the constant app name is not a valid app name.
#[must_use]
pub fn sync_app() -> AppId {
    AppId {
        name: AppName::parse("org.bardo.Sync").expect("a literal app name"),
        isolation: Isolation::Unsandboxed,
    }
}

/// The key of the grant that lets syncd keep the app folder of `account`.
#[must_use]
pub fn sync_key(account: &AccountId) -> GrantKey {
    GrantKey {
        app: sync_app(),
        account: account.clone(),
        kind: CapabilityKind::Storage,
        class: DataClass::Files,
        usage: Usage::Background,
        space: SpaceScope::Any,
        reach: StorageScope::AppFolder,
    }
}

/// The key of the grant that lets syncd list the whole drive of `account` for Files ("Show in
/// Files"): the Files grant's, reaching the whole store, so it is never the app folder's.
#[must_use]
pub fn drive_key(account: &AccountId) -> GrantKey {
    GrantKey {
        reach: StorageScope::Full,
        ..sync_key(account)
    }
}

/// Whether `grant` is under one of the `wanted` keys: the same but for the app, which accountd
/// names itself ([`sync_app`] is what the caller table calls syncd).
#[must_use]
pub fn holds(grant: &Grant, wanted: &[GrantKey]) -> bool {
    wanted.iter().any(|key| {
        let key = GrantKey {
            app: grant.key.app.clone(),
            ..key.clone()
        };
        grant.key == key
    })
}

/// Whether syncd holds an allowing grant of the whole drive of `account`.
#[must_use]
pub fn drive_allowed(grants: &[Grant], account: &AccountId) -> bool {
    let wanted = [drive_key(account)];
    grants
        .iter()
        .any(|g| holds(g, &wanted) && g.decision == Decision::Allow)
}

/// Whether `account` is reached over a drive the listing reads whole: `OneDrive` (Graph) or
/// Google Drive. Its provider must also ask the whole drive on use for Files to offer it.
#[must_use]
pub fn lists_whole_drive(account: &Account) -> bool {
    has_endpoint(account, Family::Graph) || has_endpoint(account, Family::GoogleDrive)
}

/// Whether `account` was given the whole drive: it claims an offer the drive's need fits.
#[must_use]
pub fn claims_whole_drive(account: &Account) -> bool {
    let need = drive_need();
    account
        .capabilities
        .iter()
        .any(|claim| matches(&need, &claim.offer) == Match::Fits)
}

fn has_endpoint(account: &Account, family: Family) -> bool {
    account.endpoints.iter().any(|e| e.family == family)
}

/// Whether syncd can keep the app folder of `account`: the account offers Storage over Graph or
/// the Google Drive app data folder (the stores syncd mirrors).
#[must_use]
pub fn offers_sync(account: &Account) -> bool {
    let storage = account
        .capabilities
        .iter()
        .any(|claim| matches!(&claim.offer, Offer::Present(Capability::Storage(_))));
    storage && (has_endpoint(account, Family::Graph) || has_endpoint(account, Family::GoogleDrive))
}

/// Whether syncd holds an allowing grant to keep the app folder of `account`.
#[must_use]
pub fn sync_allowed(grants: &[Grant], account: &AccountId) -> bool {
    let wanted = [sync_key(account)];
    grants
        .iter()
        .any(|g| holds(g, &wanted) && g.decision == Decision::Allow)
}

#[cfg(test)]
mod tests {
    use super::*;
    use account_core::GrantId;
    use account_core::consent::GrantScope;
    use base_time::UnixSeconds;

    fn grant(key: GrantKey, decision: Decision) -> Grant {
        Grant {
            id: GrantId::parse("g1").expect("id"),
            key,
            decision,
            scope: GrantScope::Always,
            at: UnixSeconds(1),
        }
    }

    #[test]
    fn the_app_folder_is_allowed_only_by_an_allowing_grant_of_its_key() {
        let id = AccountId::parse("cloud").expect("id");
        let other = AccountId::parse("other").expect("id");
        let cases = [
            (vec![], false),
            (vec![grant(sync_key(&id), Decision::Allow)], true),
            (vec![grant(sync_key(&id), Decision::Deny)], false),
            (vec![grant(drive_key(&id), Decision::Allow)], false),
            (vec![grant(sync_key(&other), Decision::Allow)], false),
        ];
        for (grants, want) in cases {
            assert_eq!(sync_allowed(&grants, &id), want);
        }
    }
}
