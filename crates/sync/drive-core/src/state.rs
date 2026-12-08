//! Where each item stands, as Files shows it, as pure rules: an item's state and how a folder's
//! is found from the states of what is under it.

use crate::SkipError;
use crate::node::{NodeId, NodeKind};

/// Where an item stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemState {
    /// Listed, not here: it downloads when opened.
    Cloud,
    /// Downloading; the fraction says how far.
    Downloading,
    /// Here, and the same as the drive's version.
    Downloaded,
    /// Made or changed here and not sent yet ("Waiting to upload"): while offline, paused, or
    /// behind other changes.
    Waiting,
    /// Being sent; the fraction says how far.
    Uploading,
    /// Two versions of it are kept side by side (the drive's, and this computer's); each names
    /// the other.
    Conflict,
    /// It could not be downloaded or sent; the reason says why.
    Error,
}

/// An item's details.
#[derive(Debug, Clone, PartialEq)]
pub struct Status {
    /// Where it stands.
    pub state: ItemState,
    /// How far a download or upload is, 0 to 1, while it moves.
    pub fraction: Option<f64>,
    /// What went wrong, when the state is an error, or why it waits.
    pub reason: Option<SkipError>,
    /// Whether it is kept downloaded, itself or with a folder above it.
    pub kept: bool,
    /// What it is.
    pub kind: NodeKind,
    /// The other version of it, while it is in conflict.
    pub other: Option<NodeId>,
}

/// One file's part of a state: where it stands, bytes moved and its size while it moves.
#[derive(Debug)]
pub struct Part {
    /// Where it stands.
    pub state: ItemState,
    /// Bytes moved so far, while it moves.
    pub moved: u64,
    /// Its size, while it moves.
    pub size: u64,
    /// Why it waits or failed.
    pub reason: Option<SkipError>,
}

impl Part {
    /// A part in `state` that moves nothing.
    #[must_use]
    pub fn plain(state: ItemState) -> Self {
        Part {
            state,
            moved: 0,
            size: 0,
            reason: None,
        }
    }

    /// How far a download or upload is, 0 to 1, while it moves.
    #[must_use]
    #[expect(
        clippy::cast_precision_loss,
        reason = "a byte count's low bits do not matter in a progress fraction"
    )]
    pub fn fraction(&self) -> Option<f64> {
        matches!(self.state, ItemState::Downloading | ItemState::Uploading).then(|| {
            match self.size {
                0 => 0.0,
                size => self.moved as f64 / size as f64,
            }
        })
    }
}

/// A folder's state from its files'.
///
/// A conflict or an error when any is, then uploading or
/// downloading (with the share of the moving bytes that moved) while any is, waiting while any
/// waits, downloaded when all are, else cloud.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "a byte count's low bits do not matter in a progress fraction"
)]
pub fn aggregate(parts: &[Part]) -> (ItemState, Option<f64>) {
    let any = |state: ItemState| parts.iter().any(|part| part.state == state);
    for state in [ItemState::Conflict, ItemState::Error] {
        if any(state) {
            return (state, None);
        }
    }
    for state in [ItemState::Uploading, ItemState::Downloading] {
        if any(state) {
            let moving = parts.iter().filter(|part| part.state == state);
            let (moved, size) =
                moving.fold((0u64, 0u64), |(m, s), part| (m + part.moved, s + part.size));
            let fraction = match size {
                0 => 0.0,
                size => moved as f64 / size as f64,
            };
            return (state, Some(fraction));
        }
    }
    if any(ItemState::Waiting) {
        return (ItemState::Waiting, None);
    }
    if !parts.is_empty() && parts.iter().all(|part| part.state == ItemState::Downloaded) {
        return (ItemState::Downloaded, None);
    }
    (ItemState::Cloud, None)
}
