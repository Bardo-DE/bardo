//! The caller side: typed methods over a transport. Each sends one request and reads the one
//! reply it expects; a refusal or an unexpected reply is an error the caller can act on.

use crate::transport::{Transport, TransportError};
use action_core::{
    ActivationToken, CallRefusal, ContextSnapshot, HaltCause, Hit, KillSwitch, Outcome, Preview,
    SearchAsk, SuggestAsk, UndoEntry, UndoScope,
};
use action_manifest::ValidManifest;
use action_vocab::{ActionRef, CallRequest, EntityRef, UndoId, WindowKey};
use action_wire::{IntentsReply, IntentsRequest, JournalFilter, UndoReport, WireRefusal};
use provenance::{AppName, EntityId, SpaceScope};

/// Why a request did not give the reply its caller wanted.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ClientError {
    /// The request did not reach the router, or its reply did not come back.
    #[error("transport: {0}")]
    Transport(TransportError),
    /// The router refused the request.
    #[error("refused: {0:?}")]
    Refused(WireRefusal),
    /// The router answered, but not with the reply this request gets.
    #[error("unexpected reply")]
    Unexpected,
}

impl From<TransportError> for ClientError {
    fn from(error: TransportError) -> Self {
        ClientError::Transport(error)
    }
}

/// A caller of the router.
///
/// Over the router in this process (the `in_process` feature), with the neutral fake apps:
///
/// ```
/// # #[cfg(feature = "in_process")]
/// # #[tokio::main(flavor = "current_thread")]
/// # async fn main() -> Result<(), Box<dyn std::error::Error>> {
/// use action_client::{InProcess, Intents};
/// use action_core::AgentConfig;
/// use action_vocab::CallerRole;
/// use action_wire::CallerId;
/// use action_fake::fake_router;
/// use account_core::{AppId, AppName, Isolation};
/// use std::{collections::BTreeSet, sync::Arc};
///
/// let router = Arc::new(fake_router(AgentConfig::default())?);
/// let caller = CallerId {
///     app: AppId {
///         name: AppName::parse("org.bardo.Shell")?,
///         isolation: Isolation::Unsandboxed,
///     },
///     roles: BTreeSet::from([CallerRole::Launcher]),
/// };
/// let link = Intents::over(InProcess::new(router, caller));
/// assert!(!link.manifests().await?.is_empty());
/// # Ok(()) }
/// # #[cfg(not(feature = "in_process"))]
/// # fn main() {}
/// ```
#[derive(Debug)]
pub struct Intents<T: Transport> {
    transport: T,
}

impl<T: Transport> Intents<T> {
    /// Calls through `transport`.
    pub fn over(transport: T) -> Self {
        Self { transport }
    }

    pub(crate) fn transport(&self) -> &T {
        &self.transport
    }

    pub(crate) async fn ask<R>(
        &self,
        request: IntentsRequest,
        read: impl FnOnce(IntentsReply) -> Option<R>,
    ) -> Result<R, ClientError> {
        match self.transport.call(request).await? {
            IntentsReply::Refused(why) => Err(ClientError::Refused(why)),
            reply => read(reply).ok_or(ClientError::Unexpected),
        }
    }

    /// Performs a call. The outer error is the transport or a refused request; the inner result
    /// is the call's own end.
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the request could not be made or the service's reply was not
    /// the one wanted.
    pub async fn perform(
        &self,
        call: CallRequest,
        parent_window: Option<WindowKey>,
    ) -> Result<Result<Outcome, CallRefusal>, ClientError> {
        self.perform_activated(call, parent_window, None).await
    }

    /// `perform` with the launcher's activation token, which actiond passes to the app when the
    /// caller is the launcher and drops for every other role.
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the request could not be made or the service's reply was not
    /// the one wanted.
    pub async fn perform_activated(
        &self,
        call: CallRequest,
        parent_window: Option<WindowKey>,
        activation: Option<ActivationToken>,
    ) -> Result<Result<Outcome, CallRefusal>, ClientError> {
        let request = IntentsRequest::Perform {
            call,
            parent_window,
            activation,
        };
        self.ask(request, |r| match r {
            IntentsReply::Performed(end) => Some(*end),
            _ => None,
        })
        .await
    }

    /// What the app would change if `call` ran, through the same checks and policy as
    /// `perform`: nobody is asked, nothing runs. A call policy refuses comes back refused.
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the request could not be made or the service's reply was not
    /// the one wanted.
    pub async fn dry_run(&self, call: CallRequest) -> Result<Preview, ClientError> {
        self.ask(IntentsRequest::DryRun { call }, |r| match r {
            IntentsReply::Preview(p) => Some(p),
            _ => None,
        })
        .await
    }

    /// The installed manifests.
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the request could not be made or the service's reply was not
    /// the one wanted.
    pub async fn manifests(&self) -> Result<Vec<ValidManifest>, ClientError> {
        self.ask(IntentsRequest::Manifests, |r| match r {
            IntentsReply::Manifests(all) => Some(all),
            _ => None,
        })
        .await
    }

    /// The undo journal, newest first. A terminal sees only the rows of its own acts.
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the request could not be made or the service's reply was not
    /// the one wanted.
    pub async fn journal(&self, filter: JournalFilter) -> Result<Vec<UndoEntry>, ClientError> {
        self.ask(IntentsRequest::ControlJournal(filter), |r| match r {
            IntentsReply::Journal(rows) => Some(rows),
            _ => None,
        })
        .await
    }

    /// The actions the terminal may run without asking, until logout (control centre).
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the request could not be made or the service's reply was not
    /// the one wanted.
    pub async fn terminal_grants(&self) -> Result<Vec<ActionRef>, ClientError> {
        self.ask(IntentsRequest::ControlTerminalGrants, |r| match r {
            IntentsReply::TerminalGrants(actions) => Some(actions),
            _ => None,
        })
        .await
    }

    /// Withdraws one standing terminal grant (control centre).
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the request could not be made or the service's reply was not
    /// the one wanted.
    pub async fn revoke_terminal_grant(&self, action: ActionRef) -> Result<(), ClientError> {
        self.ask(IntentsRequest::ControlTerminalRevoke(action), |r| match r {
            IntentsReply::Done => Some(()),
            _ => None,
        })
        .await
    }

    /// The standing "allow always" grants held (Settings).
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the request could not be made or the service's reply was not
    /// the one wanted.
    pub async fn standing_grants(
        &self,
    ) -> Result<Vec<permission_core::StandingGrant>, ClientError> {
        self.ask(IntentsRequest::ControlStandingGrants, |r| match r {
            IntentsReply::StandingGrants(grants) => Some(grants),
            _ => None,
        })
        .await
    }

    /// Revokes one standing grant (Settings): the next call it covered asks again.
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the request could not be made or the service's reply was not
    /// the one wanted.
    pub async fn revoke_standing_grant(
        &self,
        id: permission_core::StandingGrantId,
    ) -> Result<(), ClientError> {
        self.ask(IntentsRequest::ControlStandingRevoke(id), |r| match r {
            IntentsReply::Done => Some(()),
            _ => None,
        })
        .await
    }

    /// Resumes `scope` after a halt (control centre).
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the request could not be made or the service's reply was not
    /// the one wanted.
    pub async fn resume(&self, scope: SpaceScope) -> Result<(), ClientError> {
        self.ask(IntentsRequest::ControlResume { scope }, |r| match r {
            IntentsReply::Done => Some(()),
            _ => None,
        })
        .await
    }

    /// Halts `scope` (control centre, compositor).
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the request could not be made or the service's reply was not
    /// the one wanted.
    pub async fn halt(&self, scope: SpaceScope, cause: HaltCause) -> Result<(), ClientError> {
        self.ask(IntentsRequest::ControlHalt { scope, cause }, |r| match r {
            IntentsReply::Done => Some(()),
            _ => None,
        })
        .await
    }

    /// The kill switch (control centre, compositor).
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the request could not be made or the service's reply was not
    /// the one wanted.
    pub async fn kill_switch(&self) -> Result<KillSwitch, ClientError> {
        self.ask(IntentsRequest::ControlState, |r| match r {
            IntentsReply::State(kill) => Some(kill),
            _ => None,
        })
        .await
    }

    /// A preview of one thing.
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the request could not be made or the service's reply was not
    /// the one wanted.
    pub async fn preview(&self, id: EntityId) -> Result<Preview, ClientError> {
        self.ask(IntentsRequest::Preview(id), |r| match r {
            IntentsReply::Preview(p) => Some(p),
            _ => None,
        })
        .await
    }

    /// Options for a parameter.
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the request could not be made or the service's reply was not
    /// the one wanted.
    pub async fn suggest(&self, ask: SuggestAsk) -> Result<Vec<EntityRef>, ClientError> {
        self.ask(IntentsRequest::Suggest(ask), |r| match r {
            IntentsReply::Suggestions(s) => Some(s),
            _ => None,
        })
        .await
    }

    /// Searches the router's index; the answer is complete, no hits come later.
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the request could not be made or the service's reply was not
    /// the one wanted.
    pub async fn search(&self, ask: SearchAsk) -> Result<Vec<Hit>, ClientError> {
        self.ask(IntentsRequest::Search(ask), |r| match r {
            IntentsReply::Hits(h) => Some(h),
            _ => None,
        })
        .await
    }

    /// Undoes one journal row.
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the request could not be made or the service's reply was not
    /// the one wanted.
    pub async fn undo(
        &self,
        entry: UndoId,
    ) -> Result<Result<(), action_core::UndoFault>, ClientError> {
        self.ask(IntentsRequest::Undo(entry), |r| match r {
            IntentsReply::Undone(end) => Some(end),
            _ => None,
        })
        .await
    }

    /// Undoes a run or an entry.
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the request could not be made or the service's reply was not
    /// the one wanted.
    pub async fn undo_all(&self, scope: UndoScope) -> Result<UndoReport, ClientError> {
        self.ask(IntentsRequest::UndoAll(scope), |r| match r {
            IntentsReply::UndoneAll(report) => Some(report),
            _ => None,
        })
        .await
    }

    /// What the person is doing in `app`.
    ///
    /// # Errors
    ///
    /// Returns [`ClientError`] when the request could not be made or the service's reply was not
    /// the one wanted.
    pub async fn context(&self, app: AppName) -> Result<ContextSnapshot, ClientError> {
        self.ask(IntentsRequest::Context { app }, |r| match r {
            IntentsReply::Context(view) => Some(*view),
            _ => None,
        })
        .await
    }
}
