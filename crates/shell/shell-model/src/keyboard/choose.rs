//! The pure choice: which profile the sources pick for a window.

use key_remap_core::ProfileName;

use super::model::FocusedWindow;
use super::source::ProfileSource;

/// The first source that has a profile for `window`, in the order given; the default profile
/// when none does.
pub fn choose(sources: &[&dyn ProfileSource], window: Option<FocusedWindow<'_>>) -> ProfileName {
    window
        .and_then(|window| {
            sources
                .iter()
                .find_map(|source| source.profile_for(&window))
        })
        .unwrap_or_else(ProfileName::default_profile)
}
