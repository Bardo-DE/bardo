//! `KeyRemapSource`: this desktop's `keymap::KeymapSource`.

use crate::{fallback, system, watch};
use base_xdg::Xdg;
use keymap::{
    ChangeCallback, Desktop, Keymap, KeymapSource, Overrides, Platform, SourceError, Watch,
};
use std::path::{Path, PathBuf};

/// Where the machine's keymap file lives unless `BARDO_KEY_REMAP_CONFIG_DIR` says otherwise.
const CONFIG_DIR: &str = "/etc/bardo/key-remap";
/// A keymap file's name inside its directory, in the chord keymap's overrides line format.
const KEYMAP_FILE: &str = "keymap";
/// The largest keymap file anyone reads.
pub(crate) const KEYMAP_MAX_BYTES: u64 = 32 * 1024;

/// Where our desktop's keymap is the person's own: our desktop.
const OURS: Platform = Platform::Linux {
    desktop: Desktop::Ours,
};

/// Where a layer of overrides came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// The machine's keymap file.
    MachineFile,
    /// The person's own keymap file.
    PersonFile,
}

impl Origin {
    /// How a problem from this layer is introduced.
    fn label(self) -> &'static str {
        match self {
            Origin::MachineFile => "System keymap",
            Origin::PersonFile => "Your keymap",
        }
    }
}

/// One layer of overrides and what was wrong with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layer {
    pub overrides: Overrides,
    /// Skipped or refused lines, in plain words, not yet labelled with their origin.
    pub problems: Vec<String>,
    pub origin: Origin,
}

/// The keymap of our desktop.
///
/// The chord keymap's conventions for it, the desktop's own bindings ([`crate::system_bindings`]),
/// the machine's keymap and the person's own keymap laid over them, the person's last.
#[derive(Debug, Clone)]
pub struct KeyRemapSource {
    machine_file: PathBuf,
    person_file: PathBuf,
}

impl KeyRemapSource {
    /// A source reading the machine's overrides from `machine_file` and the person's from
    /// `person_file`. An empty `person_file` means none.
    pub fn new(
        machine_file: impl Into<PathBuf>,
        person_file: impl Into<PathBuf>,
    ) -> KeyRemapSource {
        KeyRemapSource {
            machine_file: machine_file.into(),
            person_file: person_file.into(),
        }
    }

    /// The source for this machine and person, read through `lookup`: the machine file in `$BARDO_KEY_REMAP_CONFIG_DIR` (else `/etc/bardo/key-remap`)
    /// and the person's file `bardo/key-remap/keymap` in `$XDG_CONFIG_HOME` (else `$HOME/.config`).
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> KeyRemapSource {
        let non_empty = |name: &str| lookup(name).filter(|value| !value.is_empty());
        let config =
            non_empty("BARDO_KEY_REMAP_CONFIG_DIR").unwrap_or_else(|| CONFIG_DIR.to_owned());
        let person = Xdg::new(&lookup)
            .config_home()
            .ok()
            .map_or_default(|dir| dir.join("bardo/key-remap").join(KEYMAP_FILE));
        KeyRemapSource::new(Path::new(&config).join(KEYMAP_FILE), person)
    }

    /// The source for this machine and person, from the process environment.
    #[must_use]
    pub fn standard() -> KeyRemapSource {
        KeyRemapSource::from_lookup(|name| std::env::var(name).ok())
    }

    /// The file Settings writes the person's shortcuts to. It needs no privilege.
    #[must_use]
    pub fn person_file(&self) -> &Path {
        &self.person_file
    }

    /// The machine's keymap, from its file.
    #[must_use]
    pub fn machine(&self) -> Layer {
        let (overrides, problems) = fallback::read(&self.machine_file);
        Layer {
            overrides,
            problems,
            origin: Origin::MachineFile,
        }
    }

    /// The person's own keymap.
    #[must_use]
    pub fn person(&self) -> Layer {
        let (overrides, problems) = fallback::read(&self.person_file);
        Layer {
            overrides,
            problems,
            origin: Origin::PersonFile,
        }
    }

    /// The keymap of `platform` with, on ours, the desktop's own bindings, then the machine's
    /// overrides, then the person's (which win); and every problem in plain words, labelled by
    /// the file it came from, the chords the desktop keeps for itself included.
    #[must_use]
    pub fn load_reporting(&self, platform: Platform) -> (Keymap, Vec<String>) {
        let base = Keymap::conventional(platform);
        let base = if platform == OURS {
            base.with_system(system::system_bindings())
        } else {
            base
        };
        let (keymap, mut problems) = lay(base, self.machine());
        let (keymap, more) = lay(keymap, self.person());
        problems.extend(more);
        (keymap, problems)
    }
}

/// `keymap` with `layer` over it; the layer's problems and refusals, labelled.
fn lay(keymap: Keymap, layer: Layer) -> (Keymap, Vec<String>) {
    let (keymap, refused) = keymap.with_overrides(&layer.overrides);
    let mut problems = layer.problems;
    for refusal in refused.iter().map(ToString::to_string) {
        if !problems.contains(&refusal) {
            problems.push(refusal);
        }
    }
    let label = layer.origin.label();
    (
        keymap,
        problems
            .into_iter()
            .map(|problem| format!("{label}: {problem}"))
            .collect(),
    )
}

impl KeymapSource for KeyRemapSource {
    fn load(&self, platform: Platform) -> Result<Keymap, SourceError> {
        Ok(self.load_reporting(platform).0)
    }

    /// Calls `on_change` when the machine's or the person's keymap file changes. Keep the returned
    /// `Watch` alive.
    fn watch(&self, on_change: ChangeCallback) -> Result<Watch, SourceError> {
        watch::spawn(
            self.machine_file.clone(),
            self.person_file.clone(),
            on_change,
        )
        .map(Watch::holding)
        .map_err(|e| SourceError::Unsupported(format!("couldn't start watching: {e}")))
    }
}

#[cfg(test)]
mod tests;
