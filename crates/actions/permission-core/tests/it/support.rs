//! Builders the tests share.

use account_core::AppName;
use provenance::SpaceId;

pub fn app(name: &str) -> AppName {
    AppName::parse(name).expect("app")
}
pub fn space(name: &str) -> SpaceId {
    SpaceId::parse(name).expect("space")
}
