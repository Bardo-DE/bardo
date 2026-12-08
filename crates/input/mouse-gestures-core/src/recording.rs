//! The reads a sensor is fed: raw bytes with their monotonic arrival times, and which sensor
//! they came from.
//!
//! Raw bytes, not decoded frames, so the sensor's decoder is always in the path.

use crate::sensor::{EvdevMultitouch, EvdevSpec, MagicMouseHid, Sensor};
use crate::time::Mono;
use serde::{Deserialize, Serialize};

/// One read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub at: Mono,
    pub bytes: Vec<u8>,
}

/// Which sensor the reads came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "v", rename_all = "snake_case")]
pub enum RecordedSource {
    MagicMouseHid,
    Evdev(EvdevSpec),
}

impl RecordedSource {
    /// A fresh sensor to feed the reads through.
    #[must_use]
    pub fn sensor(&self) -> Sensor {
        match self {
            RecordedSource::MagicMouseHid => Sensor::MagicMouse(MagicMouseHid::default()),
            RecordedSource::Evdev(spec) => Sensor::Evdev(EvdevMultitouch::new(*spec)),
        }
    }
}
