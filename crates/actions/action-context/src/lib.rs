//! What the router remembers and shows. The session record and the lock around everything the
//! router keeps (`state`), the session machine with its breaker pause (`session`), the undo
//! journal (`journal`), the manifest registry (`registry`), the labels a value carries
//! (`labels`), who is asking (`who`), the sheets open now (`asks`), the relation between Spaces
//! (`spacing`) and the shadow index machine (`index`).
//!
//! Pure: no clock, bus, file or runtime is reached here. `action-router` ties these to its
//! seams.

pub mod asks;
pub mod index;
pub mod journal;
pub mod labels;
pub mod registry;
pub mod session;
pub mod spacing;
pub mod state;
pub mod who;
