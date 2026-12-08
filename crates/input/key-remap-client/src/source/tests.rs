//! `KeyRemapSource` over keymap files, and without any file.

use super::*;
use keymap::{Action, Context, StandardAction};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

fn chords(keymap: &Keymap, action: StandardAction) -> Vec<keymap::Chord> {
    keymap.chords_of(&Action::Standard(action))
}

fn alt_copy() -> keymap::Chord {
    "Primary+Alt+C"
        .parse::<keymap::DefaultChord>()
        .expect("reads")
        .resolve(OURS, Context::Normal)
        .expect("resolves")
}

/// A source with the machine keymap file in `dir` holding `text` (none: no file).
fn file_only(dir: &tempfile::TempDir, text: Option<&str>) -> KeyRemapSource {
    let file = dir.path().join("keymap");
    if let Some(text) = text {
        std::fs::write(&file, text).expect("write");
    }
    KeyRemapSource::new(file, "")
}

#[test]
fn the_machine_file_is_read() {
    let dir = tempfile::tempdir().expect("scratch dir");
    let source = file_only(&dir, Some("copy = Primary+Alt+C\n"));
    assert_eq!(source.machine().origin, Origin::MachineFile);
    let keymap = source.load(OURS).expect("loads");
    assert_eq!(chords(&keymap, StandardAction::Copy), [alt_copy()]);
}

#[test]
fn with_no_file_the_keymap_is_the_conventions_and_the_desktops_bindings() {
    let dir = tempfile::tempdir().expect("scratch dir");
    let keymap = file_only(&dir, None).load(OURS).expect("loads");
    let expected = Keymap::conventional(OURS).with_system(system::system_bindings());
    assert_eq!(
        keymap.bindings(Context::Normal),
        expected.bindings(Context::Normal)
    );
    assert_eq!(chords(&keymap, StandardAction::Launcher).len(), 2);
    assert_eq!(chords(&keymap, StandardAction::Copy).len(), 1);
}

#[test]
fn the_desktops_bindings_only_apply_on_our_desktop() {
    let dir = tempfile::tempdir().expect("scratch dir");
    let keymap = file_only(&dir, None)
        .load(Platform::Windows)
        .expect("loads");
    let plain = Keymap::conventional(Platform::Windows);
    assert_eq!(
        keymap.bindings(Context::Normal),
        plain.bindings(Context::Normal)
    );
}

#[test]
fn a_chord_the_desktop_keeps_is_refused_once_and_a_bad_line_is_reported() {
    let dir = tempfile::tempdir().expect("scratch dir");
    let source = file_only(&dir, Some("copy = Ctrl+1\nteleport = F5\n"));
    let (keymap, problems) = source.load_reporting(OURS);
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(problems.iter().any(|p| p.contains("teleport")));
    assert!(problems.iter().any(|p| p.contains("switches to a Space")));
    assert!(!chords(&keymap, StandardAction::Copy).is_empty());
}

#[test]
fn the_machine_source_reads_its_paths_from_the_environment() {
    let pairs = [
        ("BARDO_KEY_REMAP_CONFIG_DIR", "/tmp/cfg"),
        ("XDG_CONFIG_HOME", "/tmp/xdg"),
        ("HOME", "/home/me"),
    ];
    let lookup = |name: &str| {
        pairs
            .iter()
            .find(|(k, _)| *k == name)
            .map(|(_, v)| (*v).to_owned())
    };
    let source = KeyRemapSource::from_lookup(lookup);
    assert_eq!(source.machine_file, Path::new("/tmp/cfg/keymap"));
    assert_eq!(
        source.person_file(),
        Path::new("/tmp/xdg/bardo/key-remap/keymap")
    );
    let home_only =
        KeyRemapSource::from_lookup(|name| (name == "HOME").then(|| "/home/me".to_owned()));
    assert_eq!(
        home_only.person_file(),
        Path::new("/home/me/.config/bardo/key-remap/keymap")
    );
    let default = KeyRemapSource::from_lookup(|_| None);
    assert_eq!(default.person_file(), Path::new(""));
    assert_eq!(
        default.machine_file,
        Path::new("/etc/bardo/key-remap/keymap")
    );
}

fn counter() -> (Arc<AtomicUsize>, ChangeCallback) {
    let count = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&count);
    (
        count,
        Box::new(move || {
            seen.fetch_add(1, Ordering::SeqCst);
        }),
    )
}

#[test]
fn watch_fires_when_the_machine_file_changes() {
    let dir = tempfile::tempdir().expect("scratch dir");
    let source = file_only(&dir, Some("copy = Primary+Alt+C\n"));
    let (count, callback) = counter();
    let _watch = source.watch(callback).expect("watches");
    // Best-effort absence check: the watch thread announces nothing when it stays quiet, so a
    // short real pause is all there is.
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(count.load(Ordering::SeqCst), 0);

    std::fs::write(
        dir.path().join("keymap"),
        "copy = Primary+Alt+C\nredo = none\n",
    )
    .expect("write");
    base_testkit::eventually_blocking("the callback", || count.load(Ordering::SeqCst) >= 1);
}

#[test]
fn dropping_the_watch_ends_it() {
    let dir = tempfile::tempdir().expect("scratch dir");
    let source = file_only(&dir, Some("copy = Primary+Alt+C\n"));
    let (count, callback) = counter();
    let watch = source.watch(callback).expect("watches");
    drop(watch);
    // Best-effort absence check: the file is polled by a thread that cannot be observed ending,
    // so both pauses outlast its poll interval (watch.rs POLL).
    std::thread::sleep(Duration::from_millis(1200));
    std::fs::write(dir.path().join("keymap"), "redo = none\n").expect("write");
    std::thread::sleep(Duration::from_millis(1200));
    assert_eq!(count.load(Ordering::SeqCst), 0);
}

#[test]
fn the_persons_file_wins_over_the_machines_and_problems_say_whose_they_are() {
    let dir = tempfile::tempdir().expect("scratch dir");
    let machine = dir.path().join("machine");
    let person = dir.path().join("person");
    std::fs::write(&machine, "copy = Primary+Alt+X\nundo = none\nbogus = F5\n").expect("write");
    std::fs::write(&person, "copy = Primary+Alt+C\nteleport = F5\n").expect("write");
    let source = KeyRemapSource::new(&machine, &person);

    let (keymap, problems) = source.load_reporting(OURS);
    assert_eq!(chords(&keymap, StandardAction::Copy), [alt_copy()]);
    assert!(
        chords(&keymap, StandardAction::Undo).is_empty(),
        "the machine's change stands"
    );
    let mine: Vec<_> = problems
        .iter()
        .filter(|p| p.starts_with("Your keymap: "))
        .collect();
    let theirs: Vec<_> = problems
        .iter()
        .filter(|p| p.starts_with("System keymap: "))
        .collect();
    assert_eq!((mine.len(), theirs.len()), (1, 1), "{problems:?}");
    assert!(mine[0].contains("teleport") && theirs[0].contains("bogus"));
    assert_eq!(source.person().origin, Origin::PersonFile);
}

#[test]
fn watch_fires_when_the_persons_file_changes() {
    let dir = tempfile::tempdir().expect("scratch dir");
    let person = dir.path().join("person");
    std::fs::write(&person, "copy = Primary+Alt+C\n").expect("write");
    let source = KeyRemapSource::new("/nonexistent/keymap", &person);
    let (count, callback) = counter();
    let _watch = source.watch(callback).expect("watches");
    // Best-effort absence check: the watch thread announces nothing when it stays quiet, so a
    // short real pause is all there is.
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(count.load(Ordering::SeqCst), 0);

    std::fs::write(&person, "copy = Primary+Alt+C\nredo = none\n").expect("write");
    base_testkit::eventually_blocking("the callback", || count.load(Ordering::SeqCst) >= 1);
}
