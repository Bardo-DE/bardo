//! `Warning`: one problem found while reading a config.

/// A problem found in a config, keyed by the dotted config path it concerns. The config is read
/// leniently: a bad value costs that value, and the host tells the person with one of these.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warning {
    /// The dotted config path the problem concerns, or the file's path for a file-level one.
    pub key: String,
    /// What is wrong, in plain words.
    pub problem: String,
}
