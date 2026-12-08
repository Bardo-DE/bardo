//! Opening the sensor: the Magic Mouse's hidraw node, or its evdev node when the mouse gestures daemon cannot
//! decode the mouse's report; the sensor that decodes it, and what the socket announces about it.

use super::discover::{self, SYS_HIDRAW};
use super::evdev::{self, SYS_INPUT, UDEV_DATA};
use super::hidraw::{self, READ_LEN};
use crate::error::Error;
use mouse_gestures_core::recording::RecordedSource;
use mouse_gestures_core::sensor::evdev::EVENT_LEN;
use mouse_gestures_proto::DeviceInfo;
use rustix::fd::OwnedFd;
use std::path::Path;

/// The most evdev events one read takes.
pub const EVDEV_READ_EVENTS: usize = 64;

/// An opened node.
pub struct Opened {
    pub fd: OwnedFd,
    /// Which sensor the node needs, and and what the reads of it are.
    pub source: RecordedSource,
    pub info: DeviceInfo,
}

impl Opened {
    /// How many bytes one read may take.
    pub fn read_len(&self) -> usize {
        match self.source {
            RecordedSource::MagicMouseHid => READ_LEN,
            RecordedSource::Evdev(_) => EVENT_LEN * EVDEV_READ_EVENTS,
        }
    }
}

/// Finds and opens the mouse: its hidraw node, or its evdev node through the kernel's multitouch
/// driver when the mouse gestures daemon does not decode its report. The error is the line to log.
pub fn open() -> Result<Opened, Error> {
    match open_hidraw() {
        Err(undecodable @ Error::UndecodableReport { .. }) => {
            eprintln!("bardo-mouse-gestures: {undecodable}; reading it through evdev instead");
            open_evdev()
        }
        other => other,
    }
}

fn open_hidraw() -> Result<Opened, Error> {
    let found = discover::find(Path::new(SYS_HIDRAW)).ok_or(Error::NoMagicMouse)?;
    let d = found.device;
    if !d.model.decodable() {
        return Err(Error::UndecodableReport {
            path: found.info.path,
            model: d.model,
        });
    }
    if !d.verified {
        eprintln!(
            "bardo-mouse-gestures: {:?} ({:04x}:{:04x}) has never been run with bardo-mouse-gestures",
            d.model, d.vendor, d.product
        );
    }
    let (fd, writable) =
        hidraw::open(&found.node).map_err(|source| Error::HidrawOpen {
            node: found.node.clone(),
            source,
        })?;
    if writable {
        if let Err(e) = hidraw::enable_multitouch(&fd) {
            eprintln!("bardo-mouse-gestures: enabling multitouch failed: {e}");
        }
    } else {
        eprintln!(
            "bardo-mouse-gestures: {} is read-only; multitouch left as the kernel set it",
            found.info.path
        );
    }
    Ok(Opened {
        fd,
        source: RecordedSource::MagicMouseHid,
        info: found.info,
    })
}

fn open_evdev() -> Result<Opened, Error> {
    let (node, info) =
        evdev::find(Path::new(SYS_INPUT), Path::new(UDEV_DATA)).ok_or(Error::NoEvdevNode)?;
    let (fd, spec) = evdev::open(&node).map_err(|source| Error::EvdevOpen {
        node: node.clone(),
        source,
    })?;
    eprintln!(
        "bardo-mouse-gestures: reading {} through evdev (untested beyond the Magic Mouse)",
        info.path
    );
    Ok(Opened {
        fd,
        source: RecordedSource::Evdev(spec),
        info,
    })
}
