//! The input a seat's devices produce (P1-T): the tty backend's counterpart of the headless
//! backend's queue of virtual events. [`InputFeed`] is the one seam for a real seat: it reads
//! what libinput reports, converts it once into our events (device, instant and origin stamped
//! here and never changed downstream, I8) and configures the devices
//! ([`InputFeed::apply`]). Real: `libinput_real.rs` (feature `libinput`), whose
//! devices are opened through the seat's session; fake: `compositor_testkit::fakes::FakeInputFeed`.
//!
//! ```no_run
//! use compositor_backend::input::{FedInput, InputFeed, PollContext};
//! use compositor_core::geometry::{LogicalPoint, LogicalRect, LogicalSize};
//! use compositor_core::time::Mono;
//! use std::time::Duration;
//!
//! fn events(feed: &mut dyn InputFeed) -> usize {
//!     let extent = LogicalRect::new(LogicalPoint { x: 0, y: 0 }, LogicalSize { w: 1920, h: 1080 });
//!     let now = PollContext::new(Mono(Duration::ZERO), extent);
//!     feed.poll(&now)
//!         .iter()
//!         .filter(|fed| matches!(fed, FedInput::Event(_)))
//!         .count()
//! }
//! ```

use super::{Applied, DeviceName, DeviceSettings};
use compositor_core::DeviceId;
use compositor_core::geometry::LogicalRect;
use compositor_core::input::{DeviceClass, InputEvent};
use compositor_core::time::Mono;

/// A device that appeared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FedDevice {
    /// Its id for the rest of the run.
    pub id: DeviceId,
    /// What kind of device.
    pub class: DeviceClass,
    /// Its name, as a device list shows it.
    pub name: DeviceName,
    /// The ids of a device that is hardware; none for a stand-in (a fake, a window standing in for
    /// a seat).
    pub hardware: Option<HardwareIds>,
}

/// The USB or Bluetooth ids of a hardware device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HardwareIds {
    /// The vendor id.
    pub vendor: u16,
    /// The product id.
    pub product: u16,
}

impl FedDevice {
    /// A device that is not hardware (a fake, a window standing in for a seat).
    #[must_use]
    pub fn new(id: DeviceId, class: DeviceClass, name: DeviceName) -> FedDevice {
        FedDevice {
            id,
            class,
            name,
            hardware: None,
        }
    }

    /// This device as hardware with `ids`.
    #[must_use]
    pub fn with_hardware(self, ids: HardwareIds) -> FedDevice {
        FedDevice {
            hardware: Some(ids),
            ..self
        }
    }
}

/// One thing the feed reports, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FedInput {
    /// A device appeared (the loop configures it with the stored settings).
    Appeared(FedDevice),
    /// A device went away.
    Gone(DeviceId),
    /// An input event, already in our words.
    Event(InputEvent),
}

/// What a poll is told: the instant on the session clock, and the desktop's extent (an absolute
/// device, a touchscreen or a tablet, covers it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PollContext {
    /// Now, on the session clock. The events of one poll are stamped with it: libinput's own
    /// timestamps are on the kernel's clock, which the session clock is not.
    pub now: Mono,
    /// The union of the outputs, in global logical coordinates.
    pub extent: LogicalRect,
}

impl PollContext {
    /// A poll at `now` over `extent`.
    #[must_use]
    pub fn new(now: Mono, extent: LogicalRect) -> PollContext {
        PollContext { now, extent }
    }
}

/// The seat's input devices: what they report, and their configuration.
pub trait InputFeed: std::fmt::Debug {
    /// Configures `device` with `settings`.
    fn apply(&mut self, device: DeviceId, settings: &DeviceSettings) -> Applied;

    /// What the devices reported since the last poll, in order.
    fn poll(&mut self, context: &PollContext) -> Vec<FedInput>;

    /// The seat was lent away: stop reading (libinput's file descriptors are revoked).
    fn suspend(&mut self);

    /// The seat is back: read again.
    fn resume(&mut self);
}
