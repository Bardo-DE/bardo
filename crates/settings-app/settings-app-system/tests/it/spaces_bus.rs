//! The real Spaces link over a registry on a private bus: the list is read and a removal is asked
//! of the registry.

use crate::spaces_fakes::serve;
use base_testkit::PrivateBus;
use settings_app_link::bus::{BusSource, Vouch};
use settings_app_link::spaces::SpacesLink;
use settings_app_model::SpaceKey;
use settings_app_system::spaces::OnBus;
use settings_dbus::AnyOwner;
fn link(bus: &PrivateBus) -> OnBus {
    OnBus(BusSource::Address(
        bus.address().to_owned(),
        Vouch::of(AnyOwner),
    ))
}

/// The registry's Spaces.
const SPACES: [(&str, &str); 2] = [("space-1", "Trip"), ("space-2", "Work")];

fn trip() -> SpaceKey {
    SpaceKey("space-1".to_owned())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_removal_asks_the_registry() {
    let bus = PrivateBus::start();
    let fakes = serve(&bus, &SPACES).await;
    let link = link(&bus);
    link.remove(trip()).await.expect("removed");
    assert_eq!(fakes.asked(), ["registry remove space-1".to_owned()]);
    let left = link.list().await.expect("the registry answers");
    assert_eq!(left.len(), 1, "the removed Space is gone from the list");
}
