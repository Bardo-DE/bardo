//! A content file's hash, read a piece at a time (the kinds are drive-core's `hash`).

use account_capability::HashKind;
use drive_core::hash::Hasher;
use std::io::Read;
use std::path::Path;

/// The `kind` hash of the file at `path`, read a piece at a time; `None` for a kind not
/// computed here.
pub(crate) fn of_file(kind: HashKind, path: &Path) -> std::io::Result<Option<String>> {
    let Some(mut hasher) = Hasher::of(kind) else {
        return Ok(None);
    };
    let mut file = std::fs::File::open(path)?;
    let mut buffer = vec![0u8; 1 << 16];
    loop {
        match file.read(&mut buffer)? {
            0 => return Ok(Some(hasher.hex())),
            n => hasher.update(&buffer[..n]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_hashed_as_its_bytes_are() {
        let dir = base_testkit::Scratch::new("hash");
        let path = dir.join("f");
        std::fs::write(&path, vec![7u8; 200_000]).expect("write");
        assert_eq!(
            of_file(HashKind::Md5, &path).expect("read"),
            drive_core::hash::of_bytes(HashKind::Md5, &vec![7u8; 200_000])
        );
    }
}
