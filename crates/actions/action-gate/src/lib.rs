//! The pure steps of a call's way through the router. The facts the policy reads (`facts`) and
//! the gate's mapping from a ruling (`gate`), the call lifecycle (`call`), the classification of
//! an action that classifies per call (`classify`), standing consent (`consent`), the checks on a
//! call's arguments (`argcheck`), the call as the router prepared it (`prepared`) and as it was
//! driven (`driven`), the confirmation sheet's facts (`confirm`), what standing grants say of a
//! call (`standing_ctx`), the terminal's grants (`terminal`), limits (`limits`) and the trace
//! spans (`spans`).
//!
//! Pure: no clock, bus, file or runtime is reached here. It names nothing of `Router` or
//! `Seams`; `action-router` runs these steps over its seams.
#![expect(
    missing_docs,
    reason = "lints baseline: this crate documents its public items when its domain is refactored (plan phases 3-7)"
)]

pub mod argcheck;
pub mod call;
pub mod classify;
pub mod confirm;
pub mod consent;
pub mod driven;
pub mod facts;
pub mod gate;
pub mod limits;
pub mod may_make;
pub mod policylog;
pub mod prepared;
pub mod spans;
pub mod standing_ctx;
mod standing_facts;
pub mod terminal;
