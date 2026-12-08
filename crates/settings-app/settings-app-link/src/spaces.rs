//! The desktop-wide Spaces, over accountd's registry.
//!
//! That is the list and the removal. Every call goes to the owner of the service's name that was confirmed, never to the name.

use settings_app_model::{Absence, SpaceKey, SpaceRow, Work};
use std::fmt::Debug;

/// What the Spaces page asks of the services.
pub trait SpacesLink: Debug + Send + Sync {
    /// The desktop-wide Spaces, in the order they were made.
    fn list(&self) -> Work<'_, Result<Vec<SpaceRow>, Absence>>;
    /// Removes `space`; the words that say why not.
    fn remove(&self, space: SpaceKey) -> Work<'_, Result<(), String>>;
}
