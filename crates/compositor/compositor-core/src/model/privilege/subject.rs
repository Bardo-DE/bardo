//! Who a grant is about: the app responsible for a program, a program by its image, or a
//! sandboxed app by its id. A grant binds to a subject, never to a display name or a window's
//! claimed app id.

use super::limits::{MAX_APP_BYTES, MAX_SUBJECT_BYTES};
use crate::error::CoreError;
use desktop_protocols::vocab::SubjectKind;
use serde::{Deserialize, Serialize};

/// The path of a program's image as the kernel reports it: absolute, with no empty, `.` or
/// `..` part, so one program has one spelling and a stored row cannot dodge a match.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ProgramPath(String);

impl ProgramPath {
    /// The path written as `text`.
    ///
    /// # Errors
    ///
    /// [`CoreError::Malformed`] when `text` is not a clean absolute path.
    pub fn parse(text: &str) -> Result<ProgramPath, CoreError> {
        let well_formed = text.starts_with('/')
            && text.len() <= MAX_SUBJECT_BYTES
            && !text.chars().any(char::is_control)
            && !text.ends_with(" (deleted)")
            && text
                .split('/')
                .skip(1)
                .all(|part| !part.is_empty() && part != "." && part != "..");
        if well_formed {
            Ok(ProgramPath(text.to_owned()))
        } else {
            Err(CoreError::Malformed {
                what: "program path",
                text: text.chars().take(64).collect(),
            })
        }
    }

    /// The path's text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The last part of the path: the program's file name.
    #[must_use]
    pub fn file_name(&self) -> &str {
        self.0.rsplit('/').next().unwrap_or_default()
    }
}

impl TryFrom<String> for ProgramPath {
    type Error = CoreError;
    fn try_from(text: String) -> Result<ProgramPath, CoreError> {
        ProgramPath::parse(&text)
    }
}

impl From<ProgramPath> for String {
    fn from(path: ProgramPath) -> String {
        path.0
    }
}

/// A sandboxed app's id as its sandbox reports it (`org.gnome.Loupe`): 1 to 255 ASCII
/// letters, digits, `.`, `_` or `-`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct SandboxAppId(String);

impl SandboxAppId {
    /// The id written as `text`.
    ///
    /// # Errors
    ///
    /// [`CoreError::Malformed`] when `text` is not a sandbox app id.
    pub fn parse(text: &str) -> Result<SandboxAppId, CoreError> {
        let well_formed = !text.is_empty()
            && text.len() <= MAX_APP_BYTES
            && text
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'));
        if well_formed {
            Ok(SandboxAppId(text.to_owned()))
        } else {
            Err(CoreError::Malformed {
                what: "sandboxed app id",
                text: text.chars().take(64).collect(),
            })
        }
    }

    /// The id's text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for SandboxAppId {
    type Error = CoreError;
    fn try_from(text: String) -> Result<SandboxAppId, CoreError> {
        SandboxAppId::parse(&text)
    }
}

impl From<SandboxAppId> for String {
    fn from(id: SandboxAppId) -> String {
        id.0
    }
}

/// The sandbox engine that vouches for an app id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Engine {
    /// Flatpak.
    Flatpak,
    /// Snap.
    Snap,
}

/// The id of an installed app's desktop entry (`com.mitchellh.ghostty`): 1 to 255 ASCII letters,
/// digits, `.`, `_` or `-`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct DesktopAppId(String);

impl DesktopAppId {
    /// The id written as `text`.
    ///
    /// # Errors
    ///
    /// [`CoreError::Malformed`] when `text` is not a desktop entry id.
    pub fn parse(text: &str) -> Result<DesktopAppId, CoreError> {
        let well_formed = !text.is_empty()
            && text.len() <= MAX_APP_BYTES
            && text
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'));
        if well_formed {
            Ok(DesktopAppId(text.to_owned()))
        } else {
            Err(CoreError::Malformed {
                what: "desktop app id",
                text: text.chars().take(64).collect(),
            })
        }
    }

    /// The id's text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for DesktopAppId {
    type Error = CoreError;
    fn try_from(text: String) -> Result<DesktopAppId, CoreError> {
        DesktopAppId::parse(&text)
    }
}

impl From<DesktopAppId> for String {
    fn from(id: DesktopAppId) -> String {
        id.0
    }
}

/// The app a program runs in, whose name the person knows.
///
/// A question is asked about it and an answer is kept for it, whatever program the app runs (a
/// script, a build fresh from the compiler, a tool in a terminal tab).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Responsible {
    /// An installed app, by its desktop entry's id.
    App(DesktopAppId),
    /// Programs started by a login outside the desktop (over ssh, on a text console): one entry
    /// for all of them, as one app.
    Login,
}

/// What [`Subject::text`] says for [`Responsible::Login`]: the words a question and the list in
/// Settings show.
pub const LOGIN_TEXT: &str = "A login outside the desktop";

/// What a grant is about.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Subject {
    /// A program whose image the system owns, by its path.
    Program(ProgramPath),
    /// A sandboxed app, by the id its engine vouches for.
    Sandboxed {
        /// The app id.
        app: SandboxAppId,
        /// The engine that vouches for it.
        engine: Engine,
    },
    /// The app responsible for the program, as the system's own records show it.
    Responsible(Responsible),
}

impl Subject {
    /// How the question names this subject on the wire.
    #[must_use]
    pub fn kind(&self) -> SubjectKind {
        match self {
            Subject::Program(_) => SubjectKind::Program,
            Subject::Sandboxed { .. } => SubjectKind::SandboxedApp,
            Subject::Responsible(Responsible::App(_)) => SubjectKind::ResponsibleApp,
            Subject::Responsible(Responsible::Login) => SubjectKind::Login,
        }
    }

    /// The text the question carries: the path, or the app id, or [`LOGIN_TEXT`].
    #[must_use]
    pub fn text(&self) -> &str {
        match self {
            Subject::Program(path) => path.as_str(),
            Subject::Sandboxed { app, .. } => app.as_str(),
            Subject::Responsible(Responsible::App(app)) => app.as_str(),
            Subject::Responsible(Responsible::Login) => LOGIN_TEXT,
        }
    }
}
