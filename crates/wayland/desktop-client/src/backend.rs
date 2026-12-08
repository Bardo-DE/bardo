//! Which arm carries the toplevels.

use crate::protocol::{Protocol, ProtocolSet};

/// The protocols that describe and act on toplevels, chosen from the offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DesktopBackend {
    /// `ext-foreign-toplevel-list` for identity plus `bardo_desktop_v1` for state, places,
    /// apps and Spaces.
    Bardo,
    /// The ext list alone: identity, title and app id, no state and no actions.
    Ext,
}

/// The arm for `offered`, from the globals alone.
///
/// Never from a compositor's name or the environment: Bardo when `bardo_desktop_v1` and the ext
/// list are offered, else the ext list alone; `None` when no toplevel protocol is offered.
///
/// ```
/// use desktop_client::{DesktopBackend, Protocol, ProtocolSet, backend_for};
///
/// let list = ProtocolSet::empty().with(Protocol::ExtForeignToplevelList);
/// assert_eq!(backend_for(&list), Some(DesktopBackend::Ext));
/// let bardo = list.with(Protocol::BardoDesktop);
/// assert_eq!(backend_for(&bardo), Some(DesktopBackend::Bardo));
/// assert_eq!(backend_for(&ProtocolSet::empty()), None);
/// ```
#[must_use]
pub fn backend_for(offered: &ProtocolSet) -> Option<DesktopBackend> {
    let has = |p| offered.contains(p);
    if has(Protocol::BardoDesktop) && has(Protocol::ExtForeignToplevelList) {
        Some(DesktopBackend::Bardo)
    } else if has(Protocol::ExtForeignToplevelList) {
        Some(DesktopBackend::Ext)
    } else {
        None
    }
}
