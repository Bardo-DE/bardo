//! Whether a scope's claim of an app is backed by an installed entry and an ancestor.

use caller_identity_core::{AppKey, FileTrust, Follow, Pid, ProcFs, Writer, backed_entry};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

/// A file tree in memory: files, links, and the paths a user can write.
#[derive(Default)]
struct Tree {
    files: BTreeMap<PathBuf, Vec<u8>>,
    links: BTreeMap<PathBuf, PathBuf>,
    writable: BTreeSet<PathBuf>,
}

impl Tree {
    /// A process `pid` with parent `ppid` running `exe`.
    fn process(mut self, pid: u32, parent: u32, exe: &str) -> Tree {
        let stat = format!("{pid} (a ) name) S {parent} {pid} 0 0\n");
        self.files
            .insert(format!("/proc/{pid}/stat").into(), stat.into_bytes());
        self.links
            .insert(format!("/proc/{pid}/exe").into(), exe.into());
        self
    }

    fn file(mut self, path: &str, text: &str) -> Tree {
        self.files.insert(path.into(), text.as_bytes().to_vec());
        self
    }

    fn writable(mut self, path: &str) -> Tree {
        self.writable.insert(path.into());
        self
    }

    fn exists(&self, path: &Path) -> bool {
        self.files
            .keys()
            .chain(self.links.keys())
            .any(|known| known.starts_with(path))
    }
}

impl ProcFs for Tree {
    fn proc_root(&self) -> &Path {
        Path::new("/proc")
    }

    fn read_capped(&self, path: &Path, _cap: u64) -> io::Result<Vec<u8>> {
        self.files
            .get(path)
            .cloned()
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
    }

    fn read_link(&self, path: &Path) -> io::Result<PathBuf> {
        self.links
            .get(path)
            .cloned()
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
    }

    fn trust_of(&self, path: &Path, _follow: Follow) -> io::Result<FileTrust> {
        match (self.exists(path), self.writable.contains(path)) {
            (false, _) => Err(io::Error::from(io::ErrorKind::NotFound)),
            (true, true) => Ok(FileTrust::Writable(Writer::Other)),
            (true, false) => Ok(FileTrust::RootOnly),
        }
    }

    fn list_dir(&self, path: &Path) -> io::Result<Vec<PathBuf>> {
        Ok(self
            .files
            .keys()
            .filter(|file| file.parent() == Some(path))
            .cloned()
            .collect())
    }
}

const ENTRY: &str = "/usr/share/applications/com.mitchellh.ghostty.desktop";

/// Ghostty installed, and a python in a shell in a Ghostty tab.
fn ghostty() -> Tree {
    Tree::default()
        .file(
            ENTRY,
            "[Desktop Action x]\nExec=/bin/other\n[Desktop Entry]\nName=Ghostty\nExec=/usr/bin/ghostty --gtk-single-instance=true\n",
        )
        .file("/usr/bin/ghostty", "")
        .process(300, 200, "/usr/bin/python3.13")
        .process(200, 100, "/usr/bin/zsh")
        .process(100, 1, "/usr/bin/ghostty")
}

fn ask(tree: &Tree, ids: &[&str]) -> Option<String> {
    let entries = [Path::new("/usr/share/applications")];
    let bins = [Path::new("/usr/bin")];
    let candidates: Vec<AppKey> = ids
        .iter()
        .map(|id| AppKey::new(id).expect("an app"))
        .collect();
    backed_entry(
        tree,
        &entries,
        &bins,
        Pid::new(300).expect("a pid"),
        &candidates,
    )
    .map(|id| id.to_string())
}

#[test]
fn a_claim_is_backed_by_an_entry_whose_program_an_ancestor_runs() {
    assert_eq!(
        ask(&ghostty(), &["surface", "ghostty"]).as_deref(),
        Some("com.mitchellh.ghostty")
    );
    assert_eq!(
        ask(&ghostty(), &["com.mitchellh.ghostty"]).as_deref(),
        Some("com.mitchellh.ghostty")
    );
}

#[test]
fn a_bare_program_name_is_looked_for_in_the_bin_folders() {
    let tree = ghostty().file(ENTRY, "[Desktop Entry]\nExec=\"ghostty\" %U\n");
    assert_eq!(
        ask(&tree, &["ghostty"]).as_deref(),
        Some("com.mitchellh.ghostty")
    );
}

#[test]
fn a_claim_nothing_backs_is_refused() {
    // Another app's name.
    assert_eq!(ask(&ghostty(), &["kitty"]), None);
    // A scope renamed by a script that is not below the app.
    let elsewhere = ghostty()
        .process(200, 50, "/usr/bin/zsh")
        .process(50, 1, "/usr/bin/sshd");
    assert_eq!(ask(&elsewhere, &["ghostty"]), None);
    // An entry the person can write.
    let entry = ghostty().writable(ENTRY);
    assert_eq!(ask(&entry, &["ghostty"]), None);
    // A program the person can write, even one an ancestor runs.
    let program = ghostty().writable("/usr/bin/ghostty");
    assert_eq!(ask(&program, &["ghostty"]), None);
    // An entry with no program.
    let bare = ghostty().file(ENTRY, "[Desktop Entry]\nName=Ghostty\n");
    assert_eq!(ask(&bare, &["ghostty"]), None);
}
