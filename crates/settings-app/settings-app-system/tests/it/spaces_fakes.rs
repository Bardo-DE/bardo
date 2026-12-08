//! A registry (`org.bardo.Spaces1` on accountd's name) on a private bus, writing what it was
//! asked, in order, into a log.

use account_dbus::accounts::{SPACE_KEY_CREATED, SPACE_KEY_LOOK, SPACE_KEY_NAME};
use base_testkit::PrivateBus;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use zbus::zvariant::{OwnedValue, Value};

type Details = HashMap<String, OwnedValue>;

/// What the registry was asked, in order: `registry remove <space>`.
pub type Log = Arc<Mutex<Vec<String>>>;

struct Registry {
    rows: Mutex<Vec<(String, String)>>,
    log: Log,
}

fn owned(value: Value<'_>) -> OwnedValue {
    OwnedValue::try_from(value).expect("a plain value")
}

#[zbus::interface(name = "org.bardo.Spaces1")]
#[expect(
    clippy::unnecessary_wraps,
    clippy::needless_pass_by_value,
    reason = "the zbus interface macro has methods answer with `fdo::Result` so a service can refuse and hands a method its arguments by value, whatever this one holds or does"
)]
impl Registry {
    fn list(&self) -> Vec<(String, Details)> {
        let rows = self.rows.lock().expect("rows").clone();
        rows.into_iter()
            .map(|(id, name)| {
                let details: Details = [
                    (SPACE_KEY_NAME.to_owned(), owned(Value::from(name.as_str()))),
                    (SPACE_KEY_LOOK.to_owned(), owned(Value::from("{}"))),
                    (SPACE_KEY_CREATED.to_owned(), owned(Value::from(1_i64))),
                ]
                .into_iter()
                .collect();
                (id, details)
            })
            .collect()
    }

    fn remove(&self, id: String) -> zbus::fdo::Result<()> {
        self.log
            .lock()
            .expect("log")
            .push(format!("registry remove {id}"));
        self.rows
            .lock()
            .expect("rows")
            .retain(|(row, _)| *row != id);
        Ok(())
    }
}

/// The connection that keeps the registry on the bus.
pub struct Fakes {
    pub log: Log,
    pub registry: zbus::Connection,
}

/// A registry holding `spaces` (`(id, name)`) on its own connection, writing into `log`; it has no
/// name yet.
async fn registry_holding(
    bus: &PrivateBus,
    spaces: &[(&str, &str)],
    log: &Log,
) -> zbus::Connection {
    let rows = spaces
        .iter()
        .map(|(id, name)| ((*id).to_owned(), (*name).to_owned()))
        .collect();
    let registry = bus.connect().await;
    registry
        .object_server()
        .at(
            "/org/bardo/Spaces1",
            Registry {
                rows: Mutex::new(rows),
                log: Arc::clone(log),
            },
        )
        .await
        .expect("registry served");
    dbus_kit::ready::serving(&registry)
        .await
        .expect("the object server answers");
    registry
}

/// The registry holding `spaces` as accountd.
pub async fn serve(bus: &PrivateBus, spaces: &[(&str, &str)]) -> Fakes {
    let log: Log = Arc::default();
    let registry = registry_holding(bus, spaces, &log).await;
    registry
        .request_name("org.bardo.Accounts1")
        .await
        .expect("accountd's name");
    Fakes { log, registry }
}

/// A second registry holding `spaces` that does not own accountd's name: a program a test hands
/// the name to.
pub async fn serve_unnamed(bus: &PrivateBus, spaces: &[(&str, &str)]) -> Fakes {
    let log: Log = Arc::default();
    let registry = registry_holding(bus, spaces, &log).await;
    Fakes { log, registry }
}

impl Fakes {
    /// What the registry was asked, in order.
    pub fn asked(&self) -> Vec<String> {
        self.log.lock().expect("log").clone()
    }
}
