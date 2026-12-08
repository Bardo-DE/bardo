//! The layers the key remap stage maps with: read from their files and followed while the
//! compositor runs.
//!
//! The stage ([`compositor_core::input::remap::KeyRemap`]) is pure; this is its file side. Three
//! files, each `key-remap.toml`, lie over the built-in mapping, the person's last:
//!
//! - the vendor file in `/usr/lib/bardo/key-remap`, what the desktop ships;
//! - the system file in `/etc/bardo/key-remap`, the administrator's;
//! - the person's own in `bardo/key-remap` under their config directory.
//!
//! The two machine-wide files are read only when root alone can change them ([`trusted`]); they
//! may hold the rules that type for the person on a key pressed alone. The person's file is
//! cut down to what a person's own shortcuts may say, by the stage. A file that is missing is no
//! layer; one that cannot be used is no layer and a line in the log, because the keyboard must
//! keep working whatever the files say. A stand-in config home (a test, a jail) reads only the
//! person's file inside itself.
//!
//! A change to any of the files reads all three again, so the person's layer is cut against the
//! machine files as they are now.

mod trusted;

use crate::State;
use base_fs::{ReadCap, ReadError, read_text_capped};
use base_xdg::Xdg;
use caller_identity_core::ProcFs;
use compositor_core::input::remap::KeyRemap;
use compositor_ipc::dbus::RealProc;
use key_remap_core::{ConfigSource, Warning};
use settings_store_fs::watch_file_on_thread;
use smithay::reexports::calloop::channel::{self, Event as ChannelEvent, Sender};
use std::any::Any;
use std::path::{Path, PathBuf};
use trusted::{LAYER_FILE_CAP, read_layer};

/// The file every layer is called, in its folder.
const FILE: &str = "key-remap.toml";
/// Where the administrator's file is.
const SYSTEM_DIR: &str = "/etc/bardo/key-remap";
/// Where the desktop's own file is.
const VENDOR_DIR: &str = "/usr/lib/bardo/key-remap";
/// The person's folder below their config directory.
const PERSON_DIR: &str = "bardo/key-remap";
/// The person's folder below a stand-in config home.
const STAND_IN_DIR: &str = "key-remap";

/// The folders the layer files are in; a layer with no folder is not read.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Dirs {
    vendor: Option<PathBuf>,
    system: Option<PathBuf>,
    person: Option<PathBuf>,
}

impl Dirs {
    /// The folders of the real machine and person for no home, else only the person's folder
    /// inside the stand-in `home`.
    fn of(home: Option<&Path>) -> Dirs {
        match home {
            None => Dirs {
                vendor: Some(PathBuf::from(VENDOR_DIR)),
                system: Some(PathBuf::from(SYSTEM_DIR)),
                person: Xdg::process()
                    .config_home()
                    .ok()
                    .map(|config| config.join(PERSON_DIR)),
            },
            Some(home) => Dirs {
                vendor: None,
                system: None,
                person: Some(home.join(STAND_IN_DIR)),
            },
        }
    }
}

/// Reads every layer file in `dirs` and puts it in force in `stage`; what was wrong, to be told.
fn load(stage: &mut KeyRemap, dirs: &Dirs, fs: &impl ProcFs) -> Vec<Warning> {
    let mut warnings = Vec::new();
    if let Some(dir) = &dirs.vendor {
        let (layer, found) = read_layer(fs, dir, ConfigSource::Vendor);
        warnings.extend(found);
        warnings.extend(stage.vendor_changed(layer));
    }
    if let Some(dir) = &dirs.system {
        let (layer, found) = read_layer(fs, dir, ConfigSource::System);
        warnings.extend(found);
        warnings.extend(stage.system_changed(layer));
    }
    if let Some(dir) = &dirs.person {
        let text = person_text(dir, &mut warnings);
        warnings.extend(stage.user_changed(text.as_deref()));
    }
    warnings
}

/// The text of the person's file in `dir`; none when there is no such file or it cannot be used
/// (then a warning says why).
fn person_text(dir: &Path, warnings: &mut Vec<Warning>) -> Option<String> {
    let path = dir.join(FILE);
    match read_text_capped(&path, ReadCap::bytes(LAYER_FILE_CAP)) {
        Ok(text) => Some(text),
        Err(ReadError::NotFound { .. }) => None,
        Err(why) => {
            warnings.push(Warning {
                key: path.display().to_string(),
                problem: format!("your key mapping settings: not used: {why}"),
            });
            None
        }
    }
}

/// Tells the log what was wrong with the files.
fn report(warnings: &[Warning]) {
    for warning in warnings {
        tracing::warn!(key = %warning.key, problem = %warning.problem, "key mapping settings");
    }
}

/// Reads the layers into the stage now, and again whenever one of the files changes.
///
/// A folder that cannot be watched has its file read once.
///
/// # Errors
///
/// Returns [`crate::StartError`] when the watch cannot be inserted into the event loop.
pub fn attach(state: &mut State, home: Option<&Path>) -> Result<(), crate::StartError> {
    let dirs = Dirs::of(home);
    if let Some(dir) = &dirs.person
        && let Err(error) = std::fs::create_dir_all(dir)
    {
        // So the watch has a folder to stand on.
        tracing::debug!(dir = %dir.display(), %error, "the key mapping folder was not made");
    }
    let fs = RealProc::system();
    report(&load(&mut state.core.remap, &dirs, &fs));
    let (sender, receiver) = channel::channel::<()>();
    let watches: Vec<Box<dyn Any>> = [&dirs.vendor, &dirs.system, &dirs.person]
        .into_iter()
        .flatten()
        .filter_map(|dir| watch(dir, &sender))
        .collect();
    state
        .event_loop
        .clone()
        .insert_source(receiver, move |event, (), state: &mut State| {
            // The watchers end with the loop's source.
            let _held = &watches;
            if matches!(event, ChannelEvent::Msg(())) {
                report(&load(&mut state.core.remap, &dirs, &fs));
            }
        })
        .map(|_| ())
        .map_err(|error| crate::StartError::Loop(error.to_string()))
}

/// A watch on the layer file in `dir` that tells `sender` after each settled change. A folder
/// that is not there cannot be watched; its file is read once.
fn watch(dir: &Path, sender: &Sender<()>) -> Option<Box<dyn Any>> {
    let sender = sender.clone();
    let name = format!("key-remap-watch-{}", dir.display());
    match watch_file_on_thread(dir, FILE, name, move || sender.send(()).is_ok()) {
        Ok(watcher) => Some(Box::new(watcher)),
        Err(error) => {
            tracing::debug!(dir = %dir.display(), %error, "key mapping settings are read once");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use caller_identity_core::FileTrust;
    use caller_identity_linux::FixtureProc;
    use compositor_core::DeviceId;
    use compositor_core::input::remap::{KeyRemap, Keyboard};
    use compositor_core::input::{DeviceClass, InputEvent, InputKind, KeyCode, Origin};
    use compositor_core::time::Mono;
    use desktop_protocols::vocab::PressEdge;
    use key_remap_core::ProfileName;
    use std::time::Duration;

    /// What the person's Command+J writes with `stage`, the keys written down in order; then both
    /// keys are let go.
    fn command_j(stage: &mut KeyRemap) -> Vec<u32> {
        let key = |name: &str| KeyCode(u32::from(key_types::KeyCode::named(name).unwrap().code()));
        let event = |name: &str, edge| InputEvent {
            origin: Origin::Physical(DeviceClass::Keyboard),
            device: DeviceId(1),
            at: Mono(Duration::ZERO),
            kind: InputKind::Key {
                code: key(name),
                edge,
            },
        };
        let default = ProfileName::default_profile();
        let mut written = Vec::new();
        for name in ["leftmeta", "j"] {
            for out in stage.key(&event(name, PressEdge::Press), &default) {
                if let InputKind::Key {
                    code,
                    edge: PressEdge::Press,
                } = out.kind
                {
                    written.push(code.0);
                }
            }
        }
        for name in ["j", "leftmeta"] {
            stage.key(&event(name, PressEdge::Release), &default);
        }
        written
    }

    fn apple() -> Keyboard {
        Keyboard {
            name: "Apple Keyboard".to_owned(),
            vendor: 0x05ac,
            product: 0x0343,
        }
    }

    #[test]
    fn the_files_lie_over_the_builtin_mapping_in_order_and_a_stand_in_home_reads_only_its_own() {
        let home = tempfile::tempdir().expect("a scratch directory");
        let dirs = Dirs::of(Some(home.path()));
        assert_eq!((&dirs.vendor, &dirs.system), (&None, &None));
        let person = dirs.person.clone().expect("the person's folder");
        std::fs::create_dir_all(&person).expect("a folder");

        let mut stage = KeyRemap::default();
        stage.plugged(DeviceId(1), apple());
        let fs = FixtureProc::new();
        let builtin = command_j(&mut stage);

        std::fs::write(
            person.join(FILE),
            "[profile.default]\nrules = [{ when = \"command+j\", then = \"alt+z\" }]\n",
        )
        .expect("the person's file");
        assert_eq!(load(&mut stage, &dirs, &fs), []);
        assert_ne!(command_j(&mut stage), builtin, "the person's rule applies");

        std::fs::remove_file(person.join(FILE)).expect("remove");
        assert_eq!(load(&mut stage, &dirs, &fs), []);
        assert_eq!(command_j(&mut stage), builtin, "a missing file is no layer");
    }

    #[test]
    fn the_machine_files_are_read_through_the_trust_check() {
        let mut stage = KeyRemap::default();
        let dirs = Dirs {
            vendor: Some(PathBuf::from(VENDOR_DIR)),
            system: Some(PathBuf::from(SYSTEM_DIR)),
            person: None,
        };
        let file = format!("{SYSTEM_DIR}/{FILE}");
        let rule = "[profile.default]\nrules = [{ when = \"command+j\", then = \"alt+z\" }]\n";
        let trusted = FixtureProc::new().file(&file, rule, FileTrust::RootOnly);
        assert_eq!(load(&mut stage, &dirs, &trusted), []);
        stage.plugged(DeviceId(1), apple());
        let applied = command_j(&mut stage);

        let mut other = KeyRemap::default();
        other.plugged(DeviceId(1), apple());
        let untrusted = FixtureProc::new().file(
            &file,
            rule,
            FileTrust::Writable(caller_identity_core::Writer::Other),
        );
        let warnings = load(&mut other, &dirs, &untrusted);
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert_ne!(
            command_j(&mut other),
            applied,
            "a file anyone can write is no layer"
        );
    }
}
