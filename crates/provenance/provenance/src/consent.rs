//! The record that a person said yes.

use base_ids::is_id;
use base_ids::text_id;
use base_time::UnixSeconds;
use serde::{Deserialize, Serialize};

text_id!(
    /// One confirmation, as the sheet minted it.
    ConfirmId,
    "confirm id",
    is_id
);

/// What the answer came from. Voice is never one of these: a spoken answer cannot confirm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputProof {
    /// A hardware key or pointer event on the sheet, attested by the compositor.
    HardwareSeat,
    /// The sheet's own pointer event with no compositor attestation (stock compositor).
    SheetFallback,
}

/// The record that a person confirmed something.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ConfirmReceipt {
    /// Which confirmation.
    pub id: ConfirmId,
    /// What the answer came from.
    pub input: InputProof,
    /// When.
    pub at: UnixSeconds,
}
