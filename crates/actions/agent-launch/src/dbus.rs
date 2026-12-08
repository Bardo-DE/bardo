//! The real accounts link: the accounts service's launcher interface
//! (`account_client_dbus::Launcher`) over the bus.
//!
//! Built only with the `dbus` feature. A secret passes through here once, from the bus reply into
//! the caller's hands, and is in no log: `SecretText`'s `Debug` shows nothing, and no error carries
//! a value.

use crate::accounts::{AccountError, Accounts, AskKind, Heard, Issued, LoginAsk};
use account_capability::LoginOutcome;
use account_capability::{AgentProgram, EnvName};
use account_client::{Changes, LinkError};
use account_client_dbus::{
    AskKind as AccountAskKind, Bus, ChildKey, Delivery as KeyDelivery, Launcher, LauncherError,
    LauncherRequest, Revoked,
};
use account_core::{DataClass, GrantId, ProcessCredentialId, SessionToken};
use account_dbus::BusConnection;
use account_wire::LauncherWireError;
use tokio::sync::Mutex;

/// The launcher's link to accountd.
pub struct DbusAccounts {
    launcher: Launcher,
    requests: Mutex<Changes<LauncherRequest>>,
    revocations: Mutex<Changes<Revoked>>,
}

impl std::fmt::Debug for DbusAccounts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DbusAccounts").finish_non_exhaustive()
    }
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "passed by name to `map_err`, which hands the error over by value"
)]
fn fault(error: LauncherError) -> AccountError {
    let cause = AccountError::source_of(error.clone());
    match error {
        LauncherError::Link(LinkError::Unreachable) => AccountError::Unreachable(cause),
        LauncherError::Refused(_)
        | LauncherError::Link(LinkError::Denied)
        | LauncherError::Fault(LauncherWireError::OnceGrant) => AccountError::Refused(cause),
        _ => AccountError::Other(cause),
    }
}

/// What was wrong with the key accountd handed over.
#[derive(Debug, thiserror::Error)]
enum BadReplyError {
    #[error("the key was not given as a value")]
    NotValue,
}

impl DbusAccounts {
    /// Connects over `connection`, which accountd must know as the agent launcher. The request
    /// and revocation streams are subscribed before anything is registered or issued, so none
    /// is missed.
    ///
    /// # Errors
    ///
    /// Returns an [`AccountError`] when the bus cannot subscribe to the launcher's request and
    /// revocation streams.
    pub async fn connect(connection: &BusConnection) -> Result<Self, AccountError> {
        let launcher = Bus::over(connection.clone()).launcher();
        let requests = launcher.requests().await.map_err(fault)?;
        let revocations = launcher.revocations().await.map_err(fault)?;
        Ok(Self {
            launcher,
            requests: Mutex::new(requests),
            revocations: Mutex::new(revocations),
        })
    }
}

impl Accounts for DbusAccounts {
    async fn register(&self, programs: &[AgentProgram]) -> Result<(), AccountError> {
        self.launcher.register(programs).await.map_err(fault)
    }

    async fn begin_session(&self, session: &SessionToken) -> Result<(), AccountError> {
        self.launcher.begin_session(session).await.map_err(fault)
    }

    async fn end_session(&self, session: &SessionToken) -> Result<(), AccountError> {
        self.launcher.end_session(session).await.map_err(fault)
    }

    async fn request_key(
        &self,
        program: &AgentProgram,
        class: DataClass,
        session: &SessionToken,
    ) -> Result<GrantId, AccountError> {
        self.launcher
            .request_agent_key(program, class, Some(session))
            .await
            .map(|candidate| candidate.grant)
            .map_err(fault)
    }

    async fn issue(
        &self,
        permit: &GrantId,
        program: &AgentProgram,
        key_env: &EnvName,
    ) -> Result<Issued, AccountError> {
        let credential = self
            .launcher
            .issue_credential(permit, program)
            .await
            .map_err(fault)?;
        let ChildKey::Value { value: key, .. } = credential
            .child_key(key_env, KeyDelivery::Value)
            .map_err(|error| AccountError::Other(AccountError::source_of(error)))?
        else {
            return Err(AccountError::Other(AccountError::source_of(
                BadReplyError::NotValue,
            )));
        };
        Ok(Issued {
            id: credential.id().clone(),
            key,
        })
    }

    async fn revoke(&self, id: &ProcessCredentialId) -> Result<(), AccountError> {
        self.launcher.revoke_credential(id).await.map_err(fault)
    }

    async fn hear(&self) -> Option<Heard> {
        let mut requests = self.requests.lock().await;
        let mut revocations = self.revocations.lock().await;
        loop {
            // A message that is not well formed is not answered; the next is heard.
            tokio::select! {
                ask = requests.next() => {
                    if let Ok(ask) = ask? {
                        return Some(Heard::Ask(LoginAsk {
                            kind: match ask.kind {
                                AccountAskKind::Login => AskKind::Login,
                                AccountAskKind::Logout => AskKind::Logout,
                            },
                            request: ask.request,
                            account: ask.account,
                            program: ask.program,
                        }));
                    }
                }
                gone = revocations.next() => {
                    if let Ok(revoked) = gone? {
                        return Some(Heard::Revoked(revoked.id));
                    }
                }
            }
        }
    }

    async fn report(&self, ask: &LoginAsk, outcome: LoginOutcome) -> Result<(), AccountError> {
        let result = match ask.kind {
            AskKind::Login => self.launcher.report_login(&ask.request, outcome).await,
            AskKind::Logout => self.launcher.report_logout(&ask.request, outcome).await,
        };
        result.map_err(fault)
    }
}
