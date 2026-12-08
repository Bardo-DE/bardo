//! The permit an app already holds for a need: the one given most recently, so a repeat request is
//! answered with no sheet.

use crate::Grants;
use account_core::consent::Usage;
use account_core::{AppId, Candidate, DataClass};
use account_match::Need;
use account_service_core::Ports;
use account_service_core::registry::Asker;

impl<E: Ports> Grants<'_, E> {
    /// See [`GrantsApi::existing_permit`](crate::GrantsApi::existing_permit).
    pub(crate) fn existing_permit_of(
        &self,
        app: &AppId,
        need: &Need,
        class: DataClass,
        usage: Usage,
    ) -> Option<Candidate> {
        let asker = Asker { app, class, usage };
        let registry = self.ctx.lock();
        let given = |held: &Candidate| {
            registry
                .grants
                .iter()
                .find(|g| g.id == held.grant)
                .map(|g| g.at)
        };
        registry
            .candidates(need, asker)
            .into_iter()
            .max_by_key(given)
    }
}
