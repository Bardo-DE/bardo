//! Builders the tests share.

use account_core::AppName;
use provenance::{SpaceId, UnixSeconds};

pub fn app(name: &str) -> AppName {
    AppName::parse(name).expect("app")
}
pub fn space(name: &str) -> SpaceId {
    SpaceId::parse(name).expect("space")
}

pub fn at(t: i64) -> UnixSeconds {
    UnixSeconds(t)
}
