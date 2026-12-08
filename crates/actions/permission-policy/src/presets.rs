//! The permissions preset, built into its policy set.

use crate::layered::LayerError;
use crate::layers::{Layer, PolicySource};
use crate::pdp::{Pdp, PolicyError, SCHEMA};
use std::path::PathBuf;

/// The policy set that rules every call.
///
/// It is the core, the preset folder and the person's and administrator's layers; the
/// preset stays a folder the person can copy and edit. One grid serves both modes: the call's rows
/// (`context.rows`) pick the rules that apply.
#[derive(Debug)]
pub struct Presets {
    /// The set.
    pub pdp: Pdp,
}

impl Presets {
    /// The built-in core and preset: no files are read, so tests and the fake router get the
    /// same grid whatever is installed.
    ///
    /// # Errors
    ///
    /// Returns `PolicyError` if the built-in schema or policies fail to load, which is a bug in the
    /// build.
    pub fn built_in() -> Result<Presets, PolicyError> {
        Ok(Presets {
            pdp: Pdp::built_in()?,
        })
    }

    /// The built-in core and preset with the text of the person's rules file on top: what the
    /// file makes when it holds exactly this. A source the layers refuse is left out, like a file
    /// on disk would be.
    ///
    /// # Errors
    ///
    /// Returns `LayerError` when the layers cannot make a policy set; a refused person source is
    /// left out, not an error.
    pub fn with_rules(person: &str) -> Result<Presets, LayerError> {
        let sources = [
            PolicySource::core(),
            PolicySource::file(
                Layer::Person,
                PathBuf::from("never.cedar"),
                person.to_owned(),
            ),
        ];
        Ok(Presets {
            pdp: Pdp::layered(SCHEMA, &sources).map(|layered| layered.pdp)?,
        })
    }

    /// The set that rules calls.
    pub fn pdp(&self) -> &Pdp {
        &self.pdp
    }
}
