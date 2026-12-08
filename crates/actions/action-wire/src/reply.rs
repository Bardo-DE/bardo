//! Every reply of `org.bardo.Intents1`.

use crate::bodies::{UndoReport, WireRefusal};
use action_core::{
    CallRefusal, ContextSnapshot, Hit, KillSwitch, Outcome, Preview, UndoEntry, UndoFault,
};
use action_vocab::{ActionRef, EntityRef};
use serde::{Deserialize, Serialize};

/// Every reply of `org.bardo.Intents1`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "v", rename_all = "snake_case")]
pub enum IntentsReply {
    /// Nothing to return.
    Done,
    /// The installed manifests.
    Manifests(Vec<action_manifest::ValidManifest>),
    /// Search hits.
    Hits(Vec<Hit>),
    /// How a call ended.
    Performed(Box<Result<Outcome, CallRefusal>>),
    /// A preview.
    Preview(Preview),
    /// Suggested things.
    Suggestions(Vec<EntityRef>),
    /// An undo of one entry.
    Undone(Result<(), UndoFault>),
    /// An undo of several.
    UndoneAll(UndoReport),
    /// What the person is doing in an app.
    Context(Box<ContextSnapshot>),
    /// The kill switch.
    State(KillSwitch),
    /// The journal.
    Journal(Vec<UndoEntry>),
    /// The actions the terminal holds a standing grant for.
    TerminalGrants(Vec<ActionRef>),
    /// The standing grants held.
    StandingGrants(Vec<permission_core::StandingGrant>),
    /// The request was refused.
    Refused(WireRefusal),
}
