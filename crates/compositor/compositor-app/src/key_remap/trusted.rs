//! Reading a machine-wide layer file: the one reader the system file in `/etc/bardo/key-remap` and the
//! vendor file in `/usr/lib/bardo/key-remap` share.
//!
//! Both are trusted like an administrator's word: they may hold the rules that only an
//! administrator can set, such as one on a key pressed alone. So each is read only when it is
//! root-only (see [`caller_identity_core::dirs_trust`]): the file and every folder above it are root's and
//! not writable by anyone else, and the file is not a link. Anything less is not a layer.

use std::io::{self, ErrorKind};
use std::path::Path;

use caller_identity_core::{FileTrust, ProcFs, path_trust};
use key_remap_core::{ConfigLayer, ConfigSource, Warning};

use super::FILE;

/// The largest layer file read: a real one is a few dozen lines, and a bigger one is not ours.
pub(super) const LAYER_FILE_CAP: u64 = 64 * 1024;

/// Why a layer file that exists is not a layer.
#[derive(Debug)]
enum Refusal {
    /// Someone other than root can change the file or a folder above it, or it is a link.
    NotRootOnly,
    /// The file is not text.
    NotText,
    /// The file could not be read.
    Unreadable(io::Error),
}

impl Refusal {
    /// The problem in plain words, for the person who reads the log.
    fn text(&self, source: ConfigSource) -> String {
        match self {
            Refusal::NotRootOnly => format!(
                "{source}: not used, because someone other than an administrator could change \
                 this file or a folder it is in"
            ),
            Refusal::NotText => format!("{source}: not used, because the file is not text"),
            Refusal::Unreadable(e) => format!("{source}: cannot be read: {e}"),
        }
    }
}

/// The layer `source` from `key-remap.toml` in `dir`, judged on `fs`. A missing file or folder is no
/// layer and no warning; a file that is not trusted or cannot be read is no layer and one
/// warning, because the keyboard must keep working whatever the file says.
pub(super) fn read_layer<P: ProcFs>(
    fs: &P,
    dir: &Path,
    source: ConfigSource,
) -> (ConfigLayer, Vec<Warning>) {
    let path = dir.join(FILE);
    match read_trusted(fs, &path) {
        Layer::Text(text) => ConfigLayer::parse(&text, source),
        Layer::Absent => (ConfigLayer::default(), Vec::new()),
        Layer::Refused(refusal) => (
            ConfigLayer::default(),
            vec![Warning {
                key: path.display().to_string(),
                problem: refusal.text(source),
            }],
        ),
    }
}

/// What the file of one layer came to: not there, its text, or a refusal to use it.
enum Layer {
    /// There is no such file or folder.
    Absent,
    /// The text of a file that is root-only.
    Text(String),
    /// The file exists and is not used.
    Refused(Refusal),
}

/// The text of the file at `path` when it exists and is root-only.
fn read_trusted<P: ProcFs>(fs: &P, path: &Path) -> Layer {
    let trust = match path_trust(fs, path) {
        Ok(trust) => trust,
        Err(e) if e.kind() == ErrorKind::NotFound => return Layer::Absent,
        Err(e) => return Layer::Refused(Refusal::Unreadable(e)),
    };
    if trust != FileTrust::RootOnly {
        return Layer::Refused(Refusal::NotRootOnly);
    }
    let bytes = match fs.read_capped(path, LAYER_FILE_CAP) {
        Ok(bytes) => bytes,
        Err(e) => return Layer::Refused(Refusal::Unreadable(e)),
    };
    match String::from_utf8(bytes) {
        Ok(text) => Layer::Text(text),
        Err(_) => Layer::Refused(Refusal::NotText),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base_testkit::Scratch;
    use caller_identity_core::{Uid, Writer};
    use caller_identity_linux::FixtureProc;
    use key_remap_core::{Hold, RuleAction, Stroke, Trigger, resolve};
    use std::path::Path;

    const CAPS_RULE: &str =
        "[profile.default]\nrules = [{ when = \"capslock\", then = \"ctrl+space\" }]\n";

    /// One of the two machine-wide files: where it lives and what it is called in a warning.
    struct Layer {
        source: ConfigSource,
        /// The folder the file is in, and the folder above that.
        dir: &'static str,
        parent: &'static str,
    }

    const LAYERS: [Layer; 2] = [
        Layer {
            source: ConfigSource::Vendor,
            dir: "/usr/lib/bardo/key-remap",
            parent: "/usr/lib",
        },
        Layer {
            source: ConfigSource::System,
            dir: "/etc/bardo/key-remap",
            parent: "/etc",
        },
    ];

    fn map(s: &str) -> RuleAction {
        RuleAction::Map(
            Stroke::parse(s).expect("test strokes are valid"),
            Hold::Restore,
        )
    }

    /// What `capslock` writes in the default profile once `layer` is laid over the built-in mapping.
    fn capslock_in(layer: ConfigLayer) -> Option<RuleAction> {
        let (defaults, _) = key_remap_core::builtin();
        let (profiles, _) = resolve(&[defaults, layer]);
        profiles
            .default_profile()
            .rules
            .get(&Trigger::parse("capslock").expect("a trigger"))
            .cloned()
    }

    impl Layer {
        fn file(&self) -> String {
            format!("{}/{FILE}", self.dir)
        }

        /// What this layer in `fs` comes to: whether its rule applies, and the problems.
        fn read(&self, fs: &FixtureProc) -> (Option<RuleAction>, Vec<String>) {
            let (layer, warnings) = read_layer(fs, Path::new(self.dir), self.source);
            let problems = warnings.into_iter().map(|w| w.problem).collect();
            (capslock_in(layer), problems)
        }
    }

    #[test]
    fn a_layer_file_is_read_only_when_root_alone_can_change_it() {
        let applies = Some(map("ctrl+space"));
        let owner = Writer::Owner(Uid::new(1000));
        for layer in LAYERS {
            let (dir, parent, file) = (layer.dir, layer.parent, layer.file());
            let over_cap = vec![b'#'; usize::try_from(LAYER_FILE_CAP).unwrap() + 1];
            let cases: Vec<(&str, FixtureProc, Option<RuleAction>, &str)> = vec![
                (
                    "root's own file",
                    FixtureProc::new().file(&file, CAPS_RULE, FileTrust::RootOnly),
                    applies.clone(),
                    "",
                ),
                (
                    "a file its group can write",
                    FixtureProc::new().file(&file, CAPS_RULE, FileTrust::Writable(Writer::Group)),
                    None,
                    "not used",
                ),
                (
                    "a file anyone can write",
                    FixtureProc::new().file(&file, CAPS_RULE, FileTrust::Writable(Writer::Other)),
                    None,
                    "not used",
                ),
                (
                    "a file a person owns",
                    FixtureProc::new().file(&file, CAPS_RULE, FileTrust::Writable(owner)),
                    None,
                    "not used",
                ),
                (
                    "a folder a person owns",
                    FixtureProc::new()
                        .dir(dir, FileTrust::Writable(owner))
                        .file(&file, CAPS_RULE, FileTrust::RootOnly),
                    None,
                    "not used",
                ),
                (
                    "a folder above that anyone can write",
                    FixtureProc::new()
                        .dir(parent, FileTrust::Writable(Writer::Other))
                        .file(&file, CAPS_RULE, FileTrust::RootOnly),
                    None,
                    "not used",
                ),
                (
                    "a file that is not text",
                    FixtureProc::new().file(&file, vec![0xffu8, 0xfe], FileTrust::RootOnly),
                    None,
                    "not text",
                ),
                (
                    "a file over the cap",
                    FixtureProc::new().file(&file, over_cap, FileTrust::RootOnly),
                    None,
                    "cannot be read",
                ),
                (
                    "a file that is not a config",
                    FixtureProc::new().file(&file, "[profile\n", FileTrust::RootOnly),
                    None,
                    "not valid TOML",
                ),
            ];
            let name = layer.source.to_string();
            for (case, fs, want, problem) in cases {
                let (got, problems) = layer.read(&fs);
                assert_eq!(got, want, "{name}: {case}");
                match problem {
                    "" => assert_eq!(problems, Vec::<String>::new(), "{name}: {case}"),
                    text => {
                        assert_eq!(problems.len(), 1, "{name}: {case}: {problems:?}");
                        assert!(problems[0].contains(text), "{name}: {case}: {problems:?}");
                    }
                }
                if !problems.is_empty() {
                    assert!(
                        problems[0].starts_with(&name),
                        "{name}: {case}: {problems:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_missing_file_or_folder_is_no_layer_and_no_problem() {
        for layer in LAYERS {
            let trees = [
                ("no folder", FixtureProc::new()),
                (
                    "an empty folder",
                    FixtureProc::new().dir(layer.dir, FileTrust::RootOnly),
                ),
            ];
            for (case, fs) in trees {
                assert_eq!(layer.read(&fs), (None, vec![]), "{}: {case}", layer.source);
            }
        }
    }

    #[test]
    fn a_file_on_the_real_system_in_a_folder_a_person_owns_is_refused() {
        // A machine file written in a scratch folder is the person's, so it gives no layer.
        let dir = Scratch::new("person-owned");
        std::fs::write(dir.path().join(FILE), CAPS_RULE).expect("scratch file is writable");
        let real = caller_identity_linux::RealProc::system();
        let (layer, warnings) = read_layer(&real, dir.path(), ConfigSource::System);
        assert_eq!(layer, ConfigLayer::default());
        assert_eq!(warnings.len(), 1);
        assert!(
            warnings[0]
                .problem
                .starts_with("machine settings: not used")
        );
    }
}
