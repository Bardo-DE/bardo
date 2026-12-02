//! Whether an app's claim to a process is backed: the check behind "responsible app".
//!
//! A unit name (`app-ghostty-…scope`) is a claim that any process of the same user can make. The
//! claim is backed when the app is installed by the system and the process runs below the app's
//! own program: an installed desktop entry (in a folder only an administrator can change) names the
//! app and starts a root-owned program, and some ancestor of the process, up the parent chain,
//! is running exactly that program.
//!
//! This is a speed bump, not a boundary. The parent chain is read from `/proc` by number, one
//! process after another, so a parent that exits and whose number is reused in between could be
//! mistaken for the program; a same-user process can also run the real program under a preloaded
//! library, and can edit the person's book anyway. What the check does stop is the cheap forgery,
//! a scope renamed by a script that is not below the app at all.

use crate::facts::FileTrust;
use crate::ids::{AppKey, Pid};
use crate::procfs::{Follow, ProcFs};
use crate::walk::path_trust;
use std::path::{Path, PathBuf};

/// The most ancestors looked at: a process tree is not deeper in practice, and a loop in a damaged
/// tree ends here.
pub const ANCESTORS_MAX: usize = 64;

/// The largest desktop entry read.
const ENTRY_CAP: u64 = 64 * 1024;

/// The largest `stat` read.
const STAT_CAP: u64 = 4096;

/// The entry of an installed app that `candidates` name and `pid` runs below, if any: its id (the
/// entry's file name without `.desktop`), the id the person's apps are known by.
///
/// `entry_dirs` are the folders desktop entries are installed in and `bin_dirs` where a bare
/// program name in an `Exec` line is looked for. An entry counts only when it and its program are
/// root-only all the way up. A candidate names an entry when it is the entry's id or its last
/// dotted part, ignoring case (`ghostty` names `com.mitchellh.ghostty`).
#[must_use]
pub fn backed_entry<P: ProcFs + ?Sized>(
    fs: &P,
    entry_dirs: &[&Path],
    bin_dirs: &[&Path],
    pid: Pid,
    candidates: &[AppKey],
) -> Option<AppKey> {
    let images = ancestor_images(fs, pid);
    candidates.iter().find_map(|claimed| {
        entry_dirs
            .iter()
            .find_map(|dir| entry_in(fs, dir, bin_dirs, &images, claimed))
    })
}

/// The images `pid` and its ancestors run, nearest first.
fn ancestor_images<P: ProcFs + ?Sized>(fs: &P, pid: Pid) -> Vec<PathBuf> {
    let mut images = Vec::new();
    let mut next = Some(pid);
    for _ in 0..ANCESTORS_MAX {
        let Some(current) = next else {
            break;
        };
        let dir = fs.proc_root().join(current.get().to_string());
        if let Ok(image) = fs.read_link(&dir.join("exe"))
            && image.to_str().is_some_and(|t| !t.ends_with(" (deleted)"))
        {
            images.push(image);
        }
        next = parent_of(fs, &dir).filter(|parent| parent.get() != 1);
    }
    images
}

/// The parent of the process whose `/proc` folder is `dir`.
fn parent_of<P: ProcFs + ?Sized>(fs: &P, dir: &Path) -> Option<Pid> {
    let bytes = fs.read_capped(&dir.join("stat"), STAT_CAP).ok()?;
    let text = String::from_utf8(bytes).ok()?;
    // `pid (comm) state ppid …`: the name may hold anything, so count from its closing bracket.
    let after = text.rsplit_once(')')?.1;
    Pid::new(after.split_whitespace().nth(1)?.parse().ok()?)
}

/// Whether the entry id `stem` is the one `claimed` names.
fn names(stem: &str, claimed: &str) -> bool {
    stem == claimed
        || stem
            .rsplit_once('.')
            .is_some_and(|(_, last)| last.eq_ignore_ascii_case(claimed))
}

/// The id of the entry in `dir` that `claimed` names and whose program one of `images` is.
fn entry_in<P: ProcFs + ?Sized>(
    fs: &P,
    dir: &Path,
    bin_dirs: &[&Path],
    images: &[PathBuf],
    claimed: &AppKey,
) -> Option<AppKey> {
    let mut files = fs.list_dir(dir).ok()?;
    files.sort();
    files.into_iter().find_map(|file| {
        let stem = file.file_name()?.to_str()?.strip_suffix(".desktop")?;
        if !names(stem, claimed.as_str()) {
            return None;
        }
        let program = entry_program(fs, &file, bin_dirs)?;
        images
            .contains(&program)
            .then(|| AppKey::new(stem).ok())
            .flatten()
    })
}

/// The program the entry `file` starts, when the entry and the program are root-only.
fn entry_program<P: ProcFs + ?Sized>(fs: &P, file: &Path, bin_dirs: &[&Path]) -> Option<PathBuf> {
    root_only(fs, file)?;
    let text = String::from_utf8(fs.read_capped(file, ENTRY_CAP).ok()?).ok()?;
    let word = exec_word(&text)?;
    let program = if word.starts_with('/') {
        PathBuf::from(word)
    } else if word.contains('/') {
        return None;
    } else {
        bin_dirs
            .iter()
            .map(|dir| dir.join(&word))
            .find(|path| fs.trust_of(path, Follow::No).is_ok())?
    };
    root_only(fs, &program)?;
    Some(program)
}

/// `Some` when `path` and every folder above it is root-only.
fn root_only<P: ProcFs + ?Sized>(fs: &P, path: &Path) -> Option<()> {
    (path_trust(fs, path).ok()? == FileTrust::RootOnly).then_some(())
}

/// The program word of the `Exec` line of the `[Desktop Entry]` group in `text`.
fn exec_word(text: &str) -> Option<String> {
    let mut in_entry = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
        } else if let Some(value) = line.strip_prefix("Exec=").filter(|_| in_entry) {
            let value = value.trim_start();
            let word = match value.strip_prefix('"') {
                Some(quoted) => quoted.split('"').next()?,
                None => value.split_whitespace().next()?,
            };
            return (!word.is_empty()).then(|| word.to_owned());
        }
    }
    None
}
