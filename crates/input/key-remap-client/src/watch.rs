//! Telling a program its keymap changed: the machine's file or the person's was edited.

use keymap::ChangeCallback;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

/// How often the files are looked at.
const POLL: Duration = Duration::from_millis(500);

/// Ends the watch when dropped; the thread notices within a poll.
#[derive(Debug)]
pub(crate) struct Stop(Arc<AtomicBool>);

impl Drop for Stop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// What a file looked like: its modification time and size.
type Fingerprint = Option<(SystemTime, u64)>;

fn fingerprint(path: &Path) -> Fingerprint {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

/// Starts the watch thread.
pub(crate) fn spawn(
    machine_file: PathBuf,
    person_file: PathBuf,
    on_change: ChangeCallback,
) -> io::Result<Stop> {
    let stopped = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&stopped);
    // The files are looked at before the thread starts, so a change made right after `spawn`
    // returns is a change, not the baseline.
    let files = Files {
        machine: fingerprint(&machine_file),
        person: fingerprint(&person_file),
        machine_file,
        person_file,
    };
    std::thread::Builder::new()
        .name("key-remap-keymap-watch".to_owned())
        .spawn(move || run(files, &on_change, &seen))?;
    Ok(Stop(stopped))
}

/// The two keymap files and how they looked when last checked.
struct Files {
    machine_file: PathBuf,
    person_file: PathBuf,
    machine: Fingerprint,
    person: Fingerprint,
}

impl Files {
    /// Whether either file changed since the last look.
    fn changed(&mut self) -> bool {
        let machine = fingerprint(&self.machine_file);
        let person = fingerprint(&self.person_file);
        let machine_changed = std::mem::replace(&mut self.machine, machine) != machine;
        let person_changed = std::mem::replace(&mut self.person, person) != person;
        machine_changed || person_changed
    }
}

fn run(mut files: Files, on_change: &ChangeCallback, stopped: &AtomicBool) {
    while !stopped.load(Ordering::Relaxed) {
        if files.changed() {
            on_change();
        }
        std::thread::sleep(POLL);
    }
}
