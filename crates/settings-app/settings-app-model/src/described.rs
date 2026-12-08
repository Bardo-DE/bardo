//! What a live module's `Describe` and `Get` returned.

use settings_types::schema::{KeyPath, KeySpec};
use std::collections::BTreeMap;

/// What `Describe` and `Get` returned: the keys and each one's value.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Described {
    /// The module's keys.
    pub keys: Vec<KeySpec>,
    /// The value of each key the module answered for with a word.
    pub values: BTreeMap<KeyPath, String>,
    /// The value of each key the module answered for with a list of words.
    pub lists: BTreeMap<KeyPath, Vec<String>>,
}
