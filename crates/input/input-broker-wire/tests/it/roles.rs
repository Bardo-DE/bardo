//! The role constants of the wire crate are rows of the shipped caller table.

use caller_identity_core::Table;
use input_broker_wire::PAD_DAEMON;

const SHIPPED: &str = include_str!("../../../../../packaging/dist/desktop-callers.toml");

#[test]
fn the_shipped_table_has_a_row_for_the_daemon_role() {
    let table = Table::from_toml(SHIPPED).expect("the shipped table reads");
    assert!(
        table.has_role(&PAD_DAEMON),
        "the shipped table has no row for {PAD_DAEMON}"
    );
}
