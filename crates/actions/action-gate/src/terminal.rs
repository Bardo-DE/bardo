//! The terminal's standing grants, the pure half: whether the terminal holds a grant for an action.
//!
//! A terminal cannot tell the person from an agent typing in it, so every act that is not a read
//! asks; the one way to skip the ask is the person's own answer on the sheet, "Allow from the
//! terminal: this action, until logout".

use action_vocab::ActionRef;
use permission_policy::TerminalGrant;
use std::collections::BTreeSet;

/// Whether the terminal holds a standing grant for `action`.
#[must_use]
pub fn held(granted: &BTreeSet<ActionRef>, action: &ActionRef) -> TerminalGrant {
    if granted.contains(action) {
        TerminalGrant::Granted
    } else {
        TerminalGrant::NotGranted
    }
}
