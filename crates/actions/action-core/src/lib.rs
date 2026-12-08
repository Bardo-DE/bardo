//! The actions service's vocabulary above `action-vocab`, `action-manifest` and
//! `permission-core`, and the pure behaviour that is cheap to build with it: context and
//! previews, calls and every way they end, the undo journal, confirmation, the denial breaker, the kill switch, the
//! shadow index, audit records and the proposed configuration. Ids, units, values, call requests,
//! dates and the `Clock` seam live in `action-vocab`; the manifest and its argument reader in
//! `action-manifest`; grants and limits in `permission-core`. The Intents1 wire is in
//! `action-wire`, above this crate.
//!
//! Pure and portable: serde only. Names `provenance` for who and what, and `account-core` for
//! accounts and labels.

mod audit;
mod breaker;
mod call;
mod config;
mod confirm;
mod context;
mod external;
mod halt;
mod index;
mod link;
mod preview;
mod schema;
mod undo;

pub use audit::{AuditRecord, ConfirmAnswerKind, DecidedBy};
pub use breaker::{
    ArgDigest, Breaker, DecisionMark, DenialMark, DeniedBy, GoalKey, note, repeated,
};
pub use call::{
    ActivatedInvocation, ActivationToken, AppRefusal, ArgFault, CallEnd, CallProgress, CallRefusal,
    FailText, Follow, Invocation, Outcome, Undoable,
};
pub use config::{AgentConfig, BreakerLimits, SETTING_ROWS, SettingRow, SettingValue, UNDO_KEEP};
pub use confirm::{
    Anchor, ArgLine, ConfirmAnswer, ConfirmDetail, ConfirmEnd, ConfirmId, ConfirmOffer,
    ConfirmParts, ConfirmRequest, Confirmer, EditorRoute, Gesture, GrantScope, NeverOffer,
    SheetLimits, Shown, TaintNote,
};
pub use context::{
    CharRange, ContextSnapshot, EditTarget, Here, Selection, TextPurpose, TextTarget, Visible,
    WindowPrivacy,
};
pub use external::{ExternalAgent, SheetSurface};
pub use halt::{Halt, HaltCause, KillSwitch, halted};
pub use index::{Hit, IndexBatch, IndexEntry, IndexState, SearchAsk, SearchScope, SuggestAsk};
pub use link::{EventSink, LinkError};
pub use preview::{
    FactLine, FileFacts, FileMove, Markdownish, MessageSnip, PageIndex, Preview, TimeRange, size_of,
};
pub use schema::{ToolSchema, tool_schema};
pub use undo::{UndoEntry, UndoFault, UndoScope, UndoState};
