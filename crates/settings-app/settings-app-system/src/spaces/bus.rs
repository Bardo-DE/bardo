//! The Spaces list and its removal, over accountd's registry. Every call
//! goes to the owner of the service's name that was confirmed, never to the name.

use crate::bus::{absence_of, because, pinned_starting, said};
use account_core::DesktopSpace;
use account_wire::names::ACCOUNTS_BUS;
use base_time::deadline::within;
use settings_app_link::bus::BusSource;
use settings_app_link::spaces::SpacesLink;
use settings_app_link::{Deadline, answered, peer};
use settings_app_model::{Absence, SpaceKey, SpaceRow, Work};

/// What the person reads when a removal could not be done.
const COULD_NOT_REMOVE: &str = "The Space could not be removed. Try again in a moment.";

/// The desktop-wide Spaces, in the order they were made.
async fn list(bus: &BusSource) -> Result<Vec<SpaceRow>, Absence> {
    let accountd = pinned_starting(bus, ACCOUNTS_BUS).await?;
    let asked = async {
        let spaces = accountd.bus()?.spaces();
        spaces.list().await.map_err(absence_of)
    };
    let records = within(Deadline::READ, peer::ACCOUNTS, asked)
        .await
        .map_err(because(Absence::Failed))??;
    Ok(records
        .into_iter()
        .map(|record| SpaceRow {
            id: SpaceKey(record.id.as_str().to_owned()),
            name: record.name.as_str().to_owned(),
        })
        .collect())
}

/// Asks the registry to remove the Space.
async fn remove(bus: &BusSource, space: &SpaceKey) -> Result<(), String> {
    let accountd = pinned_starting(bus, ACCOUNTS_BUS)
        .await
        .map_err(said(COULD_NOT_REMOVE))?;
    let registry = accountd.bus().map_err(said(COULD_NOT_REMOVE))?.spaces();
    let id = DesktopSpace::parse(&space.0).map_err(said(COULD_NOT_REMOVE))?;
    answered(Deadline::ACTION, peer::ACCOUNTS, registry.remove(&id))
        .await
        .ok_or_else(|| COULD_NOT_REMOVE.to_owned())?
        .map_err(said(COULD_NOT_REMOVE))
}

/// accountd's registry on the bus it is built over.
#[derive(Debug)]
pub struct OnBus(pub BusSource);

impl SpacesLink for OnBus {
    fn list(&self) -> Work<'_, Result<Vec<SpaceRow>, Absence>> {
        Box::pin(list(&self.0))
    }

    fn remove(&self, space: SpaceKey) -> Work<'_, Result<(), String>> {
        Box::pin(async move { remove(&self.0, &space).await })
    }
}
