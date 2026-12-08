//! Every request of `org.bardo.Intents1`.

use crate::bodies::JournalFilter;
use account_core::AppName;
use action_core::{ActivationToken, HaltCause, IndexBatch, SearchAsk, SuggestAsk, UndoScope};
use action_vocab::{ActionRef, CallRequest, UndoId, WindowKey};
use provenance::{EntityId, SpaceScope};
use serde::{Deserialize, Serialize};

/// Every request of `org.bardo.Intents1`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "v", rename_all = "snake_case")]
pub enum IntentsRequest {
    /// `.Registry.Manifests`.
    Manifests,
    /// `.Index.Push`.
    IndexPush(IndexBatch),
    /// `.Index.Reset`.
    IndexReset {
        /// The epoch to start.
        epoch: u64,
    },
    /// `.Search.Query`.
    Search(SearchAsk),
    /// `.Search.Cancel`.
    SearchCancel(action_vocab::Generation),
    /// `.Run.Perform`.
    Perform {
        /// The call.
        call: CallRequest,
        /// The window to anchor a confirmation to.
        parent_window: Option<WindowKey>,
        /// The launcher's activation token (D-Bus option `activation`), passed to the app's
        /// `Perform`. The router drops it for every other role.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        activation: Option<ActivationToken>,
    },
    /// `.Run.DryRun`: what the app would change, through the same arguments check, labels and
    /// policy as `Perform`, without asking the person or dispatching. A call
    /// policy refuses is refused here with the same refusal.
    DryRun {
        /// The call.
        call: CallRequest,
    },
    /// `.Run.Preview`.
    Preview(EntityId),
    /// `.Run.Suggest`.
    Suggest(SuggestAsk),
    /// `.Run.Undo`.
    Undo(UndoId),
    /// `.Run.UndoAll`.
    UndoAll(UndoScope),
    /// `.Context.Current`.
    Context {
        /// The app whose window the person is in.
        app: AppName,
    },
    /// `.Control.Halt`.
    ControlHalt {
        /// Which Spaces.
        scope: SpaceScope,
        /// Why.
        cause: HaltCause,
    },
    /// `.Control.Resume`.
    ControlResume {
        /// Which Spaces.
        scope: SpaceScope,
    },
    /// `.Control.State`.
    ControlState,
    /// `.Control.Journal`.
    ControlJournal(JournalFilter),
    /// `.Control.TerminalGrants`: the actions the terminal may run without asking, until logout.
    ControlTerminalGrants,
    /// `.Control.RevokeTerminalGrant`: the next call of this action from the terminal asks again.
    ControlTerminalRevoke(ActionRef),
    /// `.Control.StandingGrants`: the standing "allow always" grants held (Settings lists them).
    ControlStandingGrants,
    /// `.Control.RevokeStandingGrant`: the next call it covered asks again.
    ControlStandingRevoke(permission_core::StandingGrantId),
}
