//! `ProfileName`: a profile's name, valid by construction.

use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// The longest a profile name may be, in bytes.
const MAX_NAME_BYTES: usize = 64;

/// Why a string is not a profile name.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum NameError {
    /// The string is empty.
    #[error("profile name is empty")]
    Empty,
    /// The string is longer than a name may be.
    #[error("profile name is {0} bytes, over the {MAX_NAME_BYTES} limit")]
    TooLong(usize),
    /// The string has a character a name may not.
    #[error("profile name has {0:?}, allowed are a-z, 0-9, '_' and '-'")]
    BadChar(char),
}

/// A profile's name, valid by construction: 1 to 64 bytes of `[a-z0-9_-]`. Serde validates on
/// deserialize, so a name that arrives in stored data needs no second check.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ProfileName(String);

impl ProfileName {
    /// The name of the profile every other one inherits from.
    #[must_use]
    pub fn default_profile() -> Self {
        Self("default".to_owned())
    }

    /// Validates `s` once, at the boundary.
    ///
    /// # Errors
    ///
    /// Returns a [`NameError`] when `s` is not a valid name.
    pub fn parse(s: &str) -> Result<Self, NameError> {
        match (s.len(), s.chars().find(|c| !is_name_char(*c))) {
            (0, _) => Err(NameError::Empty),
            (n, _) if n > MAX_NAME_BYTES => Err(NameError::TooLong(n)),
            (_, Some(c)) => Err(NameError::BadChar(c)),
            (_, None) => Ok(Self(s.to_owned())),
        }
    }

    /// The name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn is_name_char(c: char) -> bool {
    matches!(c, 'a'..='z' | '0'..='9' | '_' | '-')
}

impl TryFrom<String> for ProfileName {
    type Error = NameError;

    fn try_from(s: String) -> Result<Self, NameError> {
        Self::parse(&s)
    }
}

impl From<ProfileName> for String {
    fn from(name: ProfileName) -> Self {
        name.0
    }
}

impl fmt::Display for ProfileName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_one_to_sixty_four_lowercase_word_bytes() {
        let long = "a".repeat(MAX_NAME_BYTES);
        let too_long = "a".repeat(MAX_NAME_BYTES + 1);
        let cases = [
            ("terminal", Ok("terminal")),
            ("keymap-aware", Ok("keymap-aware")),
            ("a_1", Ok("a_1")),
            (long.as_str(), Ok(long.as_str())),
            ("", Err(NameError::Empty)),
            (
                too_long.as_str(),
                Err(NameError::TooLong(MAX_NAME_BYTES + 1)),
            ),
            ("Terminal", Err(NameError::BadChar('T'))),
            ("a b", Err(NameError::BadChar(' '))),
            ("a.b", Err(NameError::BadChar('.'))),
        ];
        for (text, want) in cases {
            let got = ProfileName::parse(text).map(|name| name.as_str().to_owned());
            assert_eq!(got, want.map(str::to_owned), "{text:?}");
        }
    }

    #[test]
    fn the_default_profile_is_called_default() {
        assert_eq!(ProfileName::default_profile().as_str(), "default");
        assert_eq!(ProfileName::default_profile().to_string(), "default");
    }
}
