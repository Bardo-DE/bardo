//! The remapper's vocabulary and state: data and accessors only.

use std::collections::BTreeMap;

use crate::profile::ProfileName;

use crate::escape::Escape;
use crate::event::{DeviceId, Edge, OutEvent, Physical};
use crate::held::{At, Held};
use crate::layout::Layout;
use crate::role::{Role, Roles};
use crate::time::Mono;

/// What the host feeds the remapper.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemapInput {
    /// A key event from a keyboard; `layout` is that keyboard's.
    Key {
        device: DeviceId,
        layout: Layout,
        key: Physical,
        edge: Edge,
        at: Mono,
    },
    /// The desktop's focused profile; it applies from the next press.
    Focus(ProfileName),
    /// A keyboard vanished: everything its keys wrote is released.
    DeviceGone(DeviceId),
    /// Release everything held (the session locks or leaves the seat, the host stops).
    ReleaseAll,
    /// Leave `Paused`: the host's own wish. The escape chord, pressed again while paused, does the
    /// same.
    Resume,
}

/// What the remapper asks the host to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemapOut {
    /// Events for the keyboard the host writes the mapped keys to, always ending with one
    /// `OutEvent::Sync`, never empty.
    Write(Vec<OutEvent>),
    /// The core changed state: the escape chord paused it, or paused or not it was resumed.
    /// While paused the host passes keys through unmapped.
    Status {
        /// Whether keys are left unmapped now.
        paused: bool,
    },
}

/// The mapping state machine.
///
/// `held` is the truth about what the wire has down. `roles` names which of the held records
/// belong to role keys; it is read through `held` and pruned with it, so it cannot list a key
/// `held` has let go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remapper {
    pub(super) held: Held,
    pub(super) roles: BTreeMap<At, Role>,
    pub(super) escape: Escape,
    pub(super) focus: ProfileName,
    pub(super) paused: bool,
}

impl Remapper {
    /// Nothing held, running, focused on `default`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            held: Held::new(),
            roles: BTreeMap::new(),
            escape: Escape::new(),
            focus: ProfileName::default_profile(),
            paused: false,
        }
    }

    /// Whether keys are being mapped; `Paused` after the escape chord, until `RemapInput::Resume`.
    #[must_use]
    pub fn paused(&self) -> bool {
        self.paused
    }

    /// The roles of the role keys held now.
    pub(super) fn held_roles(&self) -> Roles {
        self.roles
            .iter()
            .filter(|(at, _)| self.held.is_held(**at))
            .map(|(_, role)| *role)
            .collect()
    }
}

impl Default for Remapper {
    fn default() -> Self {
        Self::new()
    }
}
