//! The index on the disk: `index.json` in the cache directory, written atomically through
//! base-fs, owner-only, with the copy from before its last change beside it. What it holds is
//! drive-core's [`Index`].

use base_fs::atomic::AtomicFile;
use drive_core::index::{FORMAT, Index};
use std::path::{Path, PathBuf};

/// The index file's name in the cache directory.
const INDEX: &str = "index.json";

/// The index file of a cache directory.
#[derive(Debug, Clone)]
pub(crate) struct IndexFile(AtomicFile);

impl IndexFile {
    pub fn new(dir: &Path) -> Self {
        Self(AtomicFile::new(dir.to_path_buf(), INDEX))
    }

    /// The index as stored, or an empty one; one of another format is not read. When the file is
    /// unreadable, the copy before it,
    /// without its cached items: what it says is kept and what was made here stands, but it
    /// cannot vouch for the content files, written to after it, so it claims none of them.
    pub fn load(&self) -> Index {
        let read = |path: PathBuf| {
            std::fs::read(&path)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Index>(&bytes).ok())
                .filter(|index| index.format == FORMAT)
        };
        let mut index = read(self.0.path())
            .or_else(|| {
                read(self.0.backup_path()).map(|mut index| {
                    index.items.clear();
                    index
                })
            })
            .unwrap_or_default();
        index.format = FORMAT;
        index
    }

    /// Writes `index` whole.
    pub fn save(&self, index: &Index) -> std::io::Result<()> {
        let text = serde_json::to_string(index).map_err(std::io::Error::other)?;
        self.0.write(&text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_index_of_another_format_is_not_read() {
        let dir = base_testkit::Scratch::new("index-format");
        let file = IndexFile::new(dir.path());
        let mut index = file.load();
        index.next_local = 5;
        file.save(&index).expect("save");
        assert_eq!(file.load().next_local, 5);
        // A second save would leave the first as the backup, which load falls back to; so the
        // other format is the only copy.
        let other = base_testkit::Scratch::new("index-other-format");
        let file = IndexFile::new(other.path());
        index.format = FORMAT + 1;
        file.save(&index).expect("save");
        assert_eq!(file.load().next_local, 0);
    }
}
