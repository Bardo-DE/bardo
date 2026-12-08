//! The assistant host behind the Assistant page: the list of the assistants installed.

mod bus;
#[cfg(feature = "testing")]
mod fake;

pub use bus::OnBus;
#[cfg(feature = "testing")]
pub use fake::FakeAssistant;
