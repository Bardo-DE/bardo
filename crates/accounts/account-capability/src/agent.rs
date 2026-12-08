//! External coding agents (design/31 R7, R8): a program that talks ACP
//! and is run by the launcher, not by the accounts service. An account that "runs" an agent is either the
//! agent's own login (`AuthKind::AgentLogin`, no credential held here) or an API-key account
//! whose provider file names the agent programs allowed to use its key. This module holds the
//! typed facts about a program: what it is called and how it takes a key.

use base_ids::IdError;
use serde::{Deserialize, Serialize};

/// The name of an agent program (`claude-code`, `gemini-cli`, `codex`, or a generic ACP agent's
/// id): 1 to 48 bytes of lowercase ASCII letters, digits and `-`, starting with a letter.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct AgentProgram(Box<str>);

impl AgentProgram {
    /// The program written as `text`.
    ///
    /// # Errors
    ///
    /// Returns [`IdError`] when `text` is not 1 to 48 bytes of lowercase ASCII letters, digits and
    /// `-`, starting with a letter.
    pub fn parse(text: &str) -> Result<Self, IdError> {
        let mut bytes = text.bytes();
        let ok = text.len() <= 48
            && bytes.next().is_some_and(|b| b.is_ascii_lowercase())
            && bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if ok {
            Ok(Self(text.into()))
        } else {
            Err(IdError::malformed("agent program", text))
        }
    }
}

base_ids::string_newtype!(AgentProgram, IdError);

/// The name of an environment variable (`ANTHROPIC_API_KEY`): 1 to 64 bytes of uppercase ASCII
/// letters, digits and `_`, not starting with a digit. Only the name; a value is never here.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct EnvName(String);

impl EnvName {
    /// The variable name written as `text`.
    ///
    /// # Errors
    ///
    /// Returns [`IdError`] when `text` is not a valid environment variable name.
    pub fn parse(text: &str) -> Result<Self, IdError> {
        let mut bytes = text.bytes();
        let ok = text.len() <= 64
            && bytes
                .next()
                .is_some_and(|b| b.is_ascii_uppercase() || b == b'_')
            && bytes.all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_');
        if ok {
            Ok(Self(text.to_owned()))
        } else {
            Err(IdError::malformed("environment variable name", text))
        }
    }
}

base_ids::string_newtype!(EnvName, IdError);

/// An agent program an account can run (family `acp_agent`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AgentCap {
    /// The program.
    pub program: AgentProgram,
    /// The environment variable the program reads an API key from, or none for a program that
    /// takes no key that way (it signs in itself).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_env: Option<EnvName>,
}
