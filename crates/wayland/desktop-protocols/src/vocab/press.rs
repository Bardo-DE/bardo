//! The press edge of input receipts.

use super::code::wire_enum;

wire_enum! {
    /// Whether a button or key went down or up, in an input receipt.
    PressEdge {
        /// Went down.
        Press = 0,
        /// Went up.
        Release = 1,
    }
}
