//! How a save lands (SETTINGS-03, -04, -15): the file's mode and a link to it survive, writers
//! take turns, and several keys arrive in one rename.

use crate::round_trip::{home, read_file, save_key, spec, word, write_file};
use base_fs::{NewFileMode, ReadCap, update_atomic};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::sync::Arc;
use std::time::Duration;

#[test]
fn a_private_file_stays_private() {
    let (_scratch, home) = home("writes-mode");
    write_file(&home, "[dock]\nposition = \"left\"\n");
    let path = home.path_of(&spec().file);
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).expect("chmod");
    save_key(&home, "dock.bounce", &toml::Value::Boolean(false)).expect("save");
    let mode = std::fs::metadata(&path).expect("meta").permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
}

#[test]
fn a_linked_settings_file_stays_a_link_and_its_target_changes() {
    let (scratch, home) = home("writes-link");
    let path = home.path_of(&spec().file);
    let target = scratch.join("dotfiles/settings.toml");
    std::fs::create_dir_all(target.parent().expect("parent")).expect("mkdir");
    std::fs::write(&target, "[dock]\nposition = \"left\"\n").expect("write");
    std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    symlink(&target, &path).expect("link");

    save_key(&home, "dock.bounce", &toml::Value::Boolean(false)).expect("save");

    assert!(
        std::fs::symlink_metadata(&path)
            .expect("meta")
            .file_type()
            .is_symlink(),
        "the link was replaced by a copy"
    );
    let text = std::fs::read_to_string(&target).expect("target");
    assert!(text.contains("bounce = false"), "{text}");
    assert!(text.contains("position = \"left\""), "{text}");
}

#[test]
fn saves_from_two_threads_both_land() {
    let (_scratch, home) = home("writes-turns");
    let home = Arc::new(home);
    let keys = [
        ("dock.bounce", toml::Value::Boolean(false)),
        ("dock.position", word("right")),
        ("dock.size_px", toml::Value::Integer(64)),
        ("scroll.speed", toml::Value::Float(2.5)),
    ];
    let threads: Vec<_> = keys
        .iter()
        .cycle()
        .take(48)
        .cloned()
        .map(|(path, value)| {
            let home = Arc::clone(&home);
            std::thread::spawn(move || save_key(&home, path, &value).expect("save"))
        })
        .collect();
    for thread in threads {
        thread.join().expect("a thread");
    }
    let text = read_file(&home);
    for want in [
        "bounce = false",
        "position = \"right\"",
        "size_px = 64",
        "speed = 2.5",
    ] {
        assert!(text.contains(want), "{want} missing from\n{text}");
    }
}

#[test]
fn a_save_waits_for_another_writer_of_the_file_and_keeps_its_change() {
    let (_scratch, home) = home("writes-cross");
    write_file(&home, "[dock]\nposition = \"left\"\n");
    let path = home.path_of(&spec().file);
    let (held, holding) = std::sync::mpsc::channel();
    // Another program changing the file: it holds the file's lock, says so, and lands its change
    // a moment later. A save that read the file before that would put the old text back.
    let other = {
        let path = path.clone();
        std::thread::spawn(move || {
            update_atomic(&path, ReadCap::mib(1), NewFileMode::Umask, |text| {
                held.send(()).expect("the test is listening");
                // Best-effort ordering check: nothing announces that the save is blocked on the
                // lock (it waits inside the flock call), so the lock is held long enough for it
                // to get there. A slow machine only makes the save arrive later, which the
                // lock still orders correctly; the wait proves the case only when it is reached.
                std::thread::sleep(Duration::from_millis(300));
                let text = text.unwrap_or_default();
                Ok::<_, std::convert::Infallible>(format!("{text}[scroll]\nspeed = 3\n"))
            })
            .expect("the other writer");
        })
    };
    holding.recv().expect("the other writer holds the file");

    save_key(&home, "dock.bounce", &toml::Value::Boolean(false)).expect("save");

    other.join().expect("the other writer");
    let text = read_file(&home);
    for want in ["speed = 3", "bounce = false", "position = \"left\""] {
        assert!(text.contains(want), "{want} missing from\n{text}");
    }
}
