//! Builders the tests share.

use account_core::AppName;
use provenance::ActionName;

pub fn app(name: &str) -> AppName {
    AppName::parse(name).expect("app")
}
pub fn action(name: &str) -> ActionName {
    ActionName::parse(name).expect("action")
}
