//! Layered configuration over strings: the compiled-in defaults and any text a caller hands in,
//! each read leniently into a `ConfigLayer` and folded into `Profiles`. Reading the files and
//! watching them is the host's: the compositor's (`compositor_app::key_remap`).

mod confine;
mod defaults;
mod devices;
mod layer;
mod layers;
mod lenient;
mod limits;
mod parse;
mod resolve;
#[cfg(test)]
mod tests;
mod warning;

pub use confine::MAX_USER_RULES;
pub use defaults::{DEFAULTS_TOML, builtin};
pub use devices::{LayoutOverrides, layout_overrides};
pub use layer::{ConfigLayer, ConfigSource};
pub use layers::Layers;
pub use limits::{MAX_INHERIT_STEPS, MAX_PROFILES, MAX_RULES_PER_PROFILE, Oversize, within_limits};
pub use resolve::resolve;
pub use warning::Warning;
