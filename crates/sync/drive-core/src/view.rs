//! The tree as shown, as pure rules.
//!
//! The listing's entries with what was changed here and not on
//! the drive yet laid over them. An item moved, renamed or removed here is shown where it is
//! here; one made here is shown by its number until the drive gives it an id.

use crate::index::Edit;
use crate::listing::Entry;
use crate::naming;
use crate::node::{Attrs, Node, NodeId, NodeKind};
use crate::online;
use base_ids::Bytes;
use base_time::UnixSeconds;
use sync_core::{ItemKind, RemoteId, RemoteVersion};

/// `listed` (the listing's entry of `id`, if it has one) as `edit` changed it here; `None` when
/// it was removed here.
#[must_use]
pub fn overlay(listed: Option<Entry>, id: &RemoteId, edit: &Edit) -> Option<Entry> {
    if edit.removed {
        return None;
    }
    let base = edit.base.as_ref()?;
    let mut entry = listed.unwrap_or_else(|| Entry {
        id: id.clone(),
        parent: base.parent.clone().map(RemoteId),
        name: base.name.clone(),
        kind: if edit.folder {
            ItemKind::Folder
        } else {
            ItemKind::File
        },
        size: Bytes(base.size),
        version: RemoteVersion(base.version.clone()),
        hash: None,
        modified: base.modified.map(UnixSeconds),
    });
    if entry.version.0 != base.version {
        // What was sent from here, which the listing has not caught up with.
        entry.version = RemoteVersion(base.version.clone());
        entry.size = Bytes(base.size);
        entry.modified = base.modified.map(UnixSeconds);
        entry.hash = None;
    }
    entry.name.clone_from(&edit.name);
    match &edit.parent {
        NodeId::Top => entry.parent = None,
        NodeId::Remote(parent) => entry.parent = Some(parent.clone()),
        NodeId::Local(_) => {}
    }
    if let Some(dirty) = &edit.dirty {
        entry.size = Bytes(dirty.size);
        entry.modified = Some(UnixSeconds(dirty.modified));
    }
    Some(entry)
}

/// What a listed entry is as a file system shows it.
#[must_use]
pub fn attrs_of_entry(entry: &Entry) -> Attrs {
    let kind = NodeKind::of(&entry.kind);
    let size = match &kind {
        NodeKind::Online { url, .. } => online::link_file(url, &entry.id).len() as u64,
        NodeKind::Folder => 0,
        NodeKind::File => entry.size.0,
    };
    Attrs {
        kind,
        size,
        modified: entry.modified,
    }
}

/// What an item made here is as a file system shows it.
#[must_use]
pub fn attrs_of_made(edit: &Edit) -> Attrs {
    Attrs {
        kind: if edit.folder {
            NodeKind::Folder
        } else {
            NodeKind::File
        },
        size: edit.dirty.as_ref().map_or(0, |dirty| dirty.size),
        modified: Some(UnixSeconds(
            edit.dirty
                .as_ref()
                .map_or(edit.made, |dirty| dirty.modified),
        )),
    }
}

/// The nodes of `folder` with their shown names.
///
/// The drive's items in it as they are here (`remote`) come first, then the ones made here
/// (`made`), each in id order, named by [`naming::assign`] so the same names come out of the same
/// items every time.
#[must_use]
pub fn lay_out(folder: &NodeId, mut remote: Vec<Entry>, mut made: Vec<Edit>) -> Vec<Node> {
    remote.sort_by(|a, b| a.id.cmp(&b.id));
    made.sort_by(|a, b| a.id.cmp(&b.id));
    let bases: Vec<String> = remote
        .iter()
        .map(|entry| naming::base_of(&entry.name, &entry.kind))
        .chain(made.iter().map(|edit| naming::shown_base(&edit.name)))
        .collect();
    let mut names = naming::assign(&bases).into_iter();
    let mut nodes = Vec::with_capacity(remote.len() + made.len());
    for entry in &remote {
        let attrs = attrs_of_entry(entry);
        nodes.push(Node {
            id: NodeId::Remote(entry.id.clone()),
            parent: folder.clone(),
            name: names.next().unwrap_or_default(),
            kind: attrs.kind,
            size: attrs.size,
            modified: attrs.modified,
        });
    }
    for edit in &made {
        let attrs = attrs_of_made(edit);
        nodes.push(Node {
            id: edit.id.clone(),
            parent: folder.clone(),
            name: names.next().unwrap_or_default(),
            kind: attrs.kind,
            size: attrs.size,
            modified: attrs.modified,
        });
    }
    nodes
}
