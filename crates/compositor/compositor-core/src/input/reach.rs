//! Which targets an event of each origin may reach, for which use (I3, I8, the lock, the feed).

use super::Origin;
use crate::ids::{LayerKey, WindowId};
use crate::lock::LockState;

/// What an event would land on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputTarget {
    /// A window's surface tree.
    Window(WindowId),
    /// A popup of this window.
    Popup(WindowId),
    /// A layer surface.
    Layer(LayerKey),
    /// The session lock's surface.
    LockSurface,
    /// Nothing (the desktop background, with no wallpaper client).
    Nothing,
}

/// What the event would be used for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InputUse {
    /// A key press or release.
    Key,
    /// A button or touch press.
    Press,
    /// Pointer motion.
    Motion,
    /// A scroll.
    Scroll,
    /// A system gesture (a Space swipe, Mission Control).
    SystemGesture,
    /// Text typed through an input method.
    Text,
}

/// Why an event was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Refusal {
    /// A feed may only scroll and gesture.
    FeedKind,
    /// The session is locked and the event is not physical, or not for the lock surface.
    Locked,
}

/// Whether an event from `origin` may reach `target` for `use_`: `Ok` when it may, else the
/// reason it may not.
///
/// The checks run in this order, the first that refuses wins:
///
/// 1. **The lock.** While the session is locked (or locking), only physical (and test) input
///    reaches only the lock surface; everything else is [`Refusal::Locked`], whoever sends it.
/// 2. **The feed.** A feed scrolls and gestures only: [`Refusal::FeedKind`].
///
/// Everything else is allowed: a remote session or a virtual keyboard types into windows like
/// the person would.
///
/// # Errors
///
/// The first [`Refusal`] in the order above that applies.
pub fn reach(
    origin: &Origin,
    target: &InputTarget,
    use_: InputUse,
    lock: &LockState,
) -> Result<(), Refusal> {
    [
        refuse_by_lock(origin, target, lock),
        refuse_feed(origin, use_),
    ]
    .into_iter()
    .flatten()
    .next()
    .map_or(Ok(()), Err)
}

fn refuse_by_lock(origin: &Origin, target: &InputTarget, lock: &LockState) -> Option<Refusal> {
    match lock {
        LockState::Unlocked => None,
        LockState::Locking { .. }
        | LockState::Locked { .. }
        | LockState::LockedWithoutSurface { .. } => {
            let reaches_lock = origin.is_physical() && matches!(target, InputTarget::LockSurface);
            (!reaches_lock).then_some(Refusal::Locked)
        }
    }
}

fn refuse_feed(origin: &Origin, use_: InputUse) -> Option<Refusal> {
    let allowed = matches!(use_, InputUse::Scroll | InputUse::SystemGesture);
    (matches!(origin, Origin::Feed) && !allowed).then_some(Refusal::FeedKind)
}
