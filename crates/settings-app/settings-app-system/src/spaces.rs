//! The desktop-wide Spaces, over accountd's registry.
//!
//! That is the list and the removal. Every call goes to the owner of the service's name that was confirmed, never to the name.

mod bus;
#[cfg(feature = "testing")]
mod fake;

pub use bus::OnBus;
#[cfg(feature = "testing")]
pub use fake::FakeSpaces;
