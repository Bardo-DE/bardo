//! The probe against a private `dbus-daemon`: a fake service claims a name.
//! Nothing here reaches the real session or system bus; the guard kills the daemon by PID.

use base_testkit::PrivateBus;
use ui_desktop::{Capability, Desktop};

#[tokio::test]
async fn an_owned_name_is_here() {
    let bus = PrivateBus::start();
    let client = bus.connect().await;
    let service = bus.connect().await;

    let before = Desktop::probe_on(Some(&client), None).await;
    assert!(Capability::ALL.iter().all(|&c| !before.here(c)));

    service
        .request_name("org.bardo.Accounts1")
        .await
        .expect("claims the name");
    let after = Desktop::probe_on(Some(&client), None).await;
    for capability in Capability::ALL {
        assert_eq!(after.here(capability), capability == Capability::Accounts);
    }
}

#[tokio::test]
async fn an_activatable_name_is_here_before_anyone_owns_it() {
    let bus = PrivateBus::start_activatable(&["org.bardo.Intents1"]);
    let client = bus.connect().await;
    let desktop = Desktop::probe_on(Some(&client), None).await;
    assert!(desktop.here(Capability::Intents));
    assert!(!desktop.here(Capability::Accounts));
}

#[tokio::test]
async fn a_missing_bus_leaves_its_capabilities_absent() {
    let bus = PrivateBus::start();
    let session = bus.connect().await;
    let desktop = Desktop::probe_on(Some(&session), None).await;
    assert!(!desktop.here(Capability::Helpers));
}

#[tokio::test]
async fn the_system_bus_carries_packagekit() {
    let session_bus = PrivateBus::start();
    let system_bus = PrivateBus::start();
    let session = session_bus.connect().await;
    let system = system_bus.connect().await;
    let daemon = system_bus.connect().await;
    // A name on the session bus does not count as PackageKit.
    let _decoy = session_bus.connect().await;
    daemon
        .request_name("org.freedesktop.PackageKit")
        .await
        .expect("claims the name");
    let desktop = Desktop::probe_on(Some(&session), Some(&system)).await;
    assert!(desktop.here(Capability::Helpers));
}
