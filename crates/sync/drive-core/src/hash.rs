//! A content's hash in the form its drive reports one.
//!
//! The form is sync-core's `ContentHash`, lowercase hex: MD5 for Google Drive, `QuickXorHash` for
//! `OneDrive`, SHA-256 where a drive reports that. Other kinds are not computed here; a fetch of
//! such a drive is checked by its version instead.

use account_capability::HashKind;
use quickxorhash::QuickXorHash;
use sha2::Digest;

/// Whether this crate computes hashes of `kind`.
#[must_use]
pub fn computes(kind: HashKind) -> bool {
    matches!(kind, HashKind::Md5 | HashKind::Sha256 | HashKind::QuickXor)
}

/// One of the hashes computed here, being computed.
#[derive(Debug)]
pub enum Hasher {
    /// MD5.
    Md5(md5::Md5),
    /// SHA-256.
    Sha256(sha2::Sha256),
    /// `QuickXorHash`.
    QuickXor(QuickXorHash),
}

impl Hasher {
    /// A hasher of `kind`; `None` for a kind not computed here.
    #[must_use]
    pub fn of(kind: HashKind) -> Option<Self> {
        match kind {
            HashKind::Md5 => Some(Hasher::Md5(md5::Md5::new())),
            HashKind::Sha256 => Some(Hasher::Sha256(sha2::Sha256::new())),
            HashKind::QuickXor => Some(Hasher::QuickXor(QuickXorHash::new())),
            _ => None,
        }
    }

    /// Takes more of the bytes.
    pub fn update(&mut self, bytes: &[u8]) {
        match self {
            Hasher::Md5(h) => h.update(bytes),
            Hasher::Sha256(h) => h.update(bytes),
            Hasher::QuickXor(h) => h.update(bytes),
        }
    }

    /// The hash, as lowercase hex.
    #[must_use]
    pub fn hex(self) -> String {
        match self {
            Hasher::Md5(h) => hex::encode(h.finalize()),
            Hasher::Sha256(h) => hex::encode(h.finalize()),
            Hasher::QuickXor(h) => hex::encode(h.finalize()),
        }
    }
}

/// The `kind` hash of `bytes`; `None` for a kind not computed here.
#[must_use]
pub fn of_bytes(kind: HashKind, bytes: &[u8]) -> Option<String> {
    let mut hasher = Hasher::of(kind)?;
    hasher.update(bytes);
    Some(hasher.hex())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_is_hashed_as_its_drive_reports_it() {
        assert_eq!(
            of_bytes(HashKind::Md5, b"").as_deref(),
            Some("d41d8cd98f00b204e9800998ecf8427e")
        );
        assert_eq!(
            of_bytes(HashKind::Sha256, b"abc").as_deref(),
            Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
        assert_eq!(
            of_bytes(HashKind::QuickXor, b"J").as_deref(),
            Some("4a00000000000000000000000100000000000000")
        );
        assert_eq!(of_bytes(HashKind::None, b"x"), None);
        assert!(!computes(HashKind::Dropbox));
    }
}
