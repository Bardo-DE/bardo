//! Keeps consent in step with the desktop's Spaces. When accountd says a Space was removed,
//! every grant scoped to it is dropped; no grant is moved to another Space. A Space removed while the daemon was away (or while the
//! bus was) is found by comparing the grant file with the registry's list each time the
//! subscription is made, so a restart drops what the removal left behind.

use crate::grants::FileGrants;
use account_client::SpacesError;
use account_client_dbus::{Bus, Spaces};
use account_core::{DesktopSpace, SpaceChange};
use action_core::{AuditRecord, EventSink};
use action_dbus::BusConnection;
use action_router::{Router, Seams};
use action_store::GrantFileError;
use base_time::Clock as _;
use permission_core::{Ended, KnownSpaces};
use provenance::SpaceId;
use std::sync::Arc;
use std::time::Duration;

/// Follows accountd's Spaces for one router.
pub struct SpaceKeeper<S: Seams> {
    router: Arc<Router<S>>,
    /// How long to wait before subscribing again after accountd is lost.
    retry: Duration,
}

impl<S: Seams> std::fmt::Debug for SpaceKeeper<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SpaceKeeper")
            .field("retry", &self.retry)
            .finish_non_exhaustive()
    }
}

impl<S: Seams<Grants = FileGrants>> SpaceKeeper<S> {
    /// A keeper for `router`'s consent file.
    pub fn new(router: Arc<Router<S>>, retry: Duration) -> Self {
        Self { router, retry }
    }

    fn said(&self, settled: Result<Vec<Ended>, GrantFileError>) {
        match settled {
            Ok(ended) => {
                let at = self.router.seams.clock().now();
                for ended in ended {
                    self.router
                        .seams
                        .sink()
                        .append(AuditRecord::GrantsEnded { at, ended });
                }
            }
            Err(why) => eprintln!("actiond: {why}"),
        }
    }

    /// Drops what the registry no longer holds.
    async fn sweep(&self, spaces: &Spaces) -> Result<(), SpacesError> {
        let known = KnownSpaces::of(spaces.list().await?.into_iter().map(|r| r.id));
        self.said(self.router.seams.grants().reconcile_with(&known));
        Ok(())
    }

    /// Ends the consent of a Space that was removed.
    fn removed(&self, space: &DesktopSpace) {
        let id = SpaceId::linked(space);
        self.said(self.router.seams.grants().end_space(&id));
    }

    /// Subscribes, settles what is already out of date, then follows the changes until the
    /// stream or accountd ends.
    async fn follow(&self, spaces: &Spaces) -> Result<(), SpacesError> {
        let mut changes = spaces.watch().await?;
        self.sweep(spaces).await?;
        while let Some(change) = changes.next().await {
            match change {
                Ok((space, SpaceChange::Removed)) => self.removed(&space),
                Ok(_) => {}
                Err(why) => eprintln!("actiond: a Space change was not understood: {why:?}"),
            }
        }
        Ok(())
    }

    /// Follows the Spaces on `bus` until the task is dropped; subscribes again when accountd
    /// goes away.
    pub async fn run(self, bus: BusConnection) {
        loop {
            let spaces = Bus::over(bus.clone()).spaces();
            if let Err(why) = self.follow(&spaces).await {
                eprintln!("actiond: the Spaces are not followed for now: {why}");
            }
            tokio::time::sleep(self.retry).await;
        }
    }
}
