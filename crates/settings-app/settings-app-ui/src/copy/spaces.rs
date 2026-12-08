//! The Spaces page's words: the question before a Space is removed.

/// The question's title.
pub(crate) fn removal_title(name: &str) -> String {
    format!("Remove \u{201c}{name}\u{201d}?")
}

/// The line under the title.
pub(crate) const REMOVAL_BODY: &str = "This Space will be removed from the desktop.";

/// The words "Spaces".
pub(crate) const SPACES: &str = "Spaces";

/// The words "No Spaces".
pub(crate) const NO_SPACES: &str = "No Spaces";

/// The words "A Space you make in an app appears here.".
pub(crate) const NO_SPACES_HINT: &str = "A Space you make in an app appears here.";

/// The words "Remove {}".
pub(crate) fn remove(a: impl std::fmt::Display) -> String {
    format!("Remove {a}")
}
