//! The nodes of a drive's tree as a file system shows them, and the numbers they are named by.

use base_time::UnixSeconds;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sync_core::{ItemKind, RemoteId};

/// The inode number of the top of the drive.
pub const ROOT_INO: u64 = 1;

/// How deep a path or a folder walk goes before it is given up as a loop.
pub const DEPTH: usize = 64;

/// What a node of the drive's tree is.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum NodeId {
    /// The top of the drive.
    Top,
    /// One of the drive's own items.
    Remote(RemoteId),
    /// A file or folder made on this computer and not on the drive yet, by its number. Once the
    /// drive has it, the index's `Index::canonical` names its drive id.
    Local(u64),
}

/// What a node is, as a file system shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeKind {
    /// A folder.
    Folder,
    /// A file with bytes.
    File,
    /// An online document's link file.
    Online {
        /// Where it opens.
        url: String,
        /// The MIME type a copy of it is saved as, when it has one.
        export: Option<String>,
    },
}

impl NodeKind {
    /// What the listing's `kind` is shown as.
    #[must_use]
    pub fn of(kind: &ItemKind) -> Self {
        match kind {
            ItemKind::Folder => NodeKind::Folder,
            ItemKind::Online { url, export } => NodeKind::Online {
                url: url.as_str().to_owned(),
                export: export.clone(),
            },
            ItemKind::File => NodeKind::File,
        }
    }
}

/// A node with the name it is shown by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    /// Which node.
    pub id: NodeId,
    /// The folder it is in (the top's is the top).
    pub parent: NodeId,
    /// The name it is shown by in that folder.
    pub name: String,
    /// What it is.
    pub kind: NodeKind,
    /// Its size as a file system shows it: the drive's size, or an online document's link file's.
    pub size: u64,
    /// When it last changed, when the drive says.
    pub modified: Option<UnixSeconds>,
}

impl Node {
    /// The top of the drive.
    #[must_use]
    pub fn top() -> Self {
        Node {
            id: NodeId::Top,
            parent: NodeId::Top,
            name: String::new(),
            kind: NodeKind::Folder,
            size: 0,
            modified: None,
        }
    }
}

/// What a node is and how large, without its name (which needs its folder read).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attrs {
    /// What it is.
    pub kind: NodeKind,
    /// Its size.
    pub size: u64,
    /// When it last changed.
    pub modified: Option<UnixSeconds>,
}

/// The nodes whose details changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changed(pub Vec<NodeId>);

/// The text an inode number is made from, and the index names an item by when it keeps the
/// inode number of what it was.
#[must_use]
pub fn key_text(id: &NodeId) -> String {
    match id {
        NodeId::Top => String::new(),
        NodeId::Remote(id) => format!("r:{}", id.0),
        NodeId::Local(n) => format!("l:{n}"),
    }
}

/// The inode number of `id`: stable for a remote id, the same after a restart.
#[must_use]
pub fn ino_for(id: &NodeId) -> u64 {
    if *id == NodeId::Top {
        return ROOT_INO;
    }
    let digest = Sha256::digest(key_text(id).as_bytes());
    let ino = u64::from_be_bytes(digest[..8].try_into().unwrap_or([0; 8]));
    // 0 is no inode and 1 the top.
    ino.max(2)
}
