//! The policy point: a Cedar wrapper. It holds the entity schema and the built-in policies (the
//! core and the two presets), the shape of a policy request, `Pdp::layered`, which builds one
//! set from the layers (core, preset, person, administrator) and decides what to do
//! with a source that is bad, and `Pdp::decide`, which maps two Cedar queries onto the three
//! [`Ruling`](permission_core::Ruling)s. Pure: no I/O, no runtime; the caller reads the files and
//! passes their text as [`PolicySource`]s.
//!
//! The rulings and the reasons to ask live in `permission-core` because the router's refusals and
//! the audit name them.

mod eval;
mod fault;
mod layered;
mod layers;
mod pdp;
mod presets;
mod request;

pub use fault::{EvalError, QueryError, Ruled};
pub use layered::{LayerError, Layered};
pub use layers::{Layer, PolicyOrigin, PolicySource, ReadError, Rejected};
pub use pdp::{CORE_POLICIES, PRESET, Pdp, PolicyError, SCHEMA};
pub use presets::Presets;
pub use request::{
    ActionFacts, GrantState, HaltFact, LimitFact, Op, PolicyContext, PolicyRequest, PrincipalFacts,
    SpaceRelation, TerminalGrant,
};
