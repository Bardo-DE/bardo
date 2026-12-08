//! Space vocabulary: `bardo_desktop_space_v1`'s enums.

use super::code::wire_enum;

wire_enum! {
    /// What a Space holds (`bardo_desktop_space_v1.space_kind`).
    SpaceKind {
        /// An ordinary desktop.
        Desktop = 0,
        /// One full-screen window.
        FullScreen = 1,
        /// Two windows side by side.
        SplitView = 2,
    }
}
