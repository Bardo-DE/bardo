//! The bodies of `org.bardo.Intents1` that are not the request or reply enums themselves: the
//! envelope, the journal filter, the undo report and the wire refusal.

use action_core::{CallRefusal, UndoFault};
use action_vocab::IntentsVocab;
use base_ids::Count;
use provenance::RunId;
use serde::{Deserialize, Serialize};

/// A body with the vocabulary it is written in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Envelope<T> {
    /// The vocabulary.
    pub vocab: IntentsVocab,
    /// The body.
    pub body: T,
}

/// What to list of the undo journal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalFilter {
    /// Only this run.
    pub run: Option<RunId>,
    /// At most this many, newest first.
    pub limit: Count,
}

/// How far an undo got.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UndoReport {
    /// How many entries were undone.
    pub undone: Count,
    /// Why it stopped early, if it did.
    pub stopped: Option<UndoFault>,
}

/// Why a request got no answer of its own kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "v", rename_all = "snake_case")]
pub enum WireRefusal {
    /// This caller's role may not make this request.
    NotAllowed,
    /// The request is malformed.
    Malformed,
    /// A call was refused.
    Call(CallRefusal),
}
