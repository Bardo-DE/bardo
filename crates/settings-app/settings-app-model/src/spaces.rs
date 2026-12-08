//! The desktop-wide Spaces, as the Spaces page meets them: the list, and the question that asks
//! before a Space is removed.

mod step;

pub use step::{
    RemovalAsk, RemovalStage, SpaceKey, SpaceRow, SpacesEffect, SpacesInput, SpacesReady,
    SpacesState, spaces_step,
};

#[cfg(test)]
mod tests;
