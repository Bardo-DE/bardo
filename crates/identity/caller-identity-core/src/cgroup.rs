//! A process's place in the cgroup tree, and the unit names that path spells.

use crate::error::IdError;
use crate::ids::{AppKey, UnitName};
use std::fmt::Write as _;

/// The cgroup path of a process: absolute, on one line.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CgroupPath(String);

impl CgroupPath {
    /// The path `text`.
    ///
    /// # Errors
    ///
    /// Returns an [`IdError`] when `text` is not an absolute path on one line.
    pub fn new(text: &str) -> Result<CgroupPath, IdError> {
        if text.starts_with('/') && !text.contains(['\n', '\0']) {
            Ok(CgroupPath(text.to_owned()))
        } else {
            Err(IdError::new("cgroup path", "not absolute on one line"))
        }
    }

    /// The unified-hierarchy path in `contents`, the text of `/proc/<pid>/cgroup`. A system with
    /// only version 1 hierarchies has no such line, and the contents are refused.
    ///
    /// # Errors
    ///
    /// Returns an [`IdError`] when `contents` has no unified-hierarchy line, or its path is not a
    /// valid cgroup path.
    pub fn from_proc(contents: &str) -> Result<CgroupPath, IdError> {
        contents
            .lines()
            .find_map(|line| line.strip_prefix("0::"))
            .ok_or(IdError::new("cgroup path", "no unified hierarchy line"))
            .and_then(Self::new)
    }

    /// The path's text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The path's components, root first.
    pub fn segments(&self) -> impl Iterator<Item = &str> {
        self.0.split('/').filter(|s| !s.is_empty())
    }

    /// The last component: the unit, or the delegated child of one, the process sits in.
    #[must_use]
    pub fn leaf(&self) -> &str {
        self.0.rsplit('/').next().unwrap_or_default()
    }

    /// The leaf as a unit name, when it is one.
    #[must_use]
    pub fn unit_leaf(&self) -> Option<UnitName> {
        UnitName::new(self.leaf()).ok()
    }
}

/// `text` as a systemd unit-name component: a byte other than `[A-Za-z0-9:_]`, or a `.` at the
/// start, becomes `\xHH` (so `-` becomes `\x2d` and a dash in a unit name is a separator).
#[must_use]
pub fn escape_unit(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (i, byte) in text.bytes().enumerate() {
        let plain =
            byte.is_ascii_alphanumeric() || matches!(byte, b':' | b'_') || (byte == b'.' && i > 0);
        if plain {
            out.push(char::from(byte));
        } else {
            // Writing to a String cannot fail.
            let _ = write!(out, "\\x{byte:02x}");
        }
    }
    out
}

/// `text` with its `\xHH` escapes undone, or `None` for a broken escape or non-UTF-8 result.
#[must_use]
pub fn unescape_unit(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&first, tail)) = rest.split_first() {
        rest = match (first, tail) {
            (b'\\', [b'x', high, low, after @ ..]) => {
                bytes.push((hex(*high)? << 4) | hex(*low)?);
                after
            }
            (b'\\', _) => return None,
            _ => {
                bytes.push(first);
                tail
            }
        };
    }
    String::from_utf8(bytes).ok()
}

fn hex(byte: u8) -> Option<u8> {
    char::from(byte)
        .to_digit(16)
        .and_then(|d| u8::try_from(d).ok())
}

/// The launcher tag Flatpak writes into its own scopes' names.
const FLATPAK_LAUNCHER: &str = "flatpak";

fn is_word(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// The dash-separated words of the app name an `app-…` unit spells: `app-<name>-<random>.scope`
/// or `app-<name>[@<instance>].service` (systemd's desktop naming: `<name>` is `[<launcher>-]<id>`).
fn app_words(segment: &str) -> Option<Vec<&str>> {
    let rest = segment.strip_prefix("app-")?;
    let name = match rest.strip_suffix(".scope") {
        Some(scope) => {
            let (name, random) = scope.rsplit_once('-')?;
            is_word(random).then_some(name)?
        }
        None => rest.strip_suffix(".service")?.split('@').next()?,
    };
    (!name.is_empty()).then(|| name.split('-').collect())
}

/// The app a launcher's scope names, as a **claim**: `app-[<launcher>-]<id>-<n>.scope` anywhere in the path.
///
/// Anyone may run `systemd-run --user --scope -u app-<id>-1`, so this is for display and grouping,
/// never for authorisation. Flatpak's own scopes name nobody here.
#[must_use]
#[expect(
    clippy::case_sensitive_file_extension_comparisons,
    reason = "a unit's type suffix is case-sensitive; it is not a file extension"
)]
pub fn scope_app(cgroup: &CgroupPath) -> Option<AppKey> {
    cgroup
        .segments()
        .filter(|segment| segment.ends_with(".scope"))
        .find_map(|segment| {
            let id = match app_words(segment)?.as_slice() {
                [id] => *id,
                [launcher, id] if is_word(launcher) && *launcher != FLATPAK_LAUNCHER => *id,
                _ => return None,
            };
            AppKey::new(&unescape_unit(id)?).ok()
        })
}

/// Where a process's cgroup says it lives, as a **claim**: any process of the same user can start
/// a unit under an `app-…` name, so a consumer checks the claim before it relies on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Home {
    /// An app's unit (`app-[<launcher>-]<id>[-<n>].scope`, or `app-<id>[@<instance>].service`):
    /// the ids the name could spell, the likeliest first. A name that follows systemd's
    /// convention spells one; a launcher that adds words of its own (Ghostty's
    /// `app-ghostty-surface-transient-<n>.scope`) spells each of its words.
    App(Vec<AppKey>),
    /// A login session of the login manager (`session-<id>.scope` directly under the user's
    /// slice): a login outside the desktop's own units, over ssh or on a text console. The
    /// scope's name tells one session from another.
    Login(UnitName),
}

/// The ids an app unit's name words could spell (see [`Home::App`]). Flatpak's own scopes name
/// nobody here: the sandbox's metadata does.
fn app_candidates(words: &[&str]) -> Vec<AppKey> {
    let ids: &[&str] = match words {
        [] | [FLATPAK_LAUNCHER, _, ..] => &[],
        [id] => std::slice::from_ref(id),
        [launcher, id] if is_word(launcher) => std::slice::from_ref(id),
        many => many,
    };
    ids.iter()
        .filter(|word| !word.bytes().all(|b| b.is_ascii_digit()))
        .filter_map(|word| unescape_unit(word))
        .filter_map(|id| AppKey::new(&id).ok())
        .collect()
}

/// The login session scope in `slice`/`unit`, when `unit` is one directly under a user's slice.
#[expect(
    clippy::case_sensitive_file_extension_comparisons,
    reason = "a unit's type suffix is case-sensitive; it is not a file extension"
)]
fn login_scope(slice: &str, unit: &str) -> Option<UnitName> {
    let under_user = slice.starts_with("user-") && slice.ends_with(".slice");
    let id = unit.strip_prefix("session-")?.strip_suffix(".scope")?;
    (under_user && is_word(id))
        .then(|| UnitName::new(unit).ok())
        .flatten()
}

/// Where the path says the process lives: in an app's unit, else in a login session. An app's unit
/// anywhere in the path wins, so a login shell's job inside an app's scope is the app's.
#[must_use]
pub fn home_of(cgroup: &CgroupPath) -> Option<Home> {
    let segments: Vec<&str> = cgroup.segments().collect();
    let app = segments.iter().find_map(|segment| {
        let ids = app_candidates(&app_words(segment)?);
        (!ids.is_empty()).then_some(Home::App(ids))
    });
    app.or_else(|| {
        segments
            .windows(2)
            .find_map(|pair| login_scope(pair[0], pair[1]).map(Home::Login))
    })
}

/// Whether the path holds the scope Flatpak makes for a run of `app`:
/// `app-flatpak-<escaped id>-<number>.scope`.
#[must_use]
pub fn flatpak_scope_in(cgroup: &CgroupPath, app: &AppKey) -> bool {
    let prefix = format!("app-{FLATPAK_LAUNCHER}-{}-", escape_unit(app.as_str()));
    cgroup.segments().any(|segment| {
        segment
            .strip_prefix(&prefix)
            .and_then(|rest| rest.strip_suffix(".scope"))
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    })
}
