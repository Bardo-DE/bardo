//! The sheet that asks the person: `org.bardo.Confirm1`, served by the shell. Only a process that
//! `actiond-callers.toml` names as the sheet host (the shell's unit, with the `sheet_host` role of
//! the system's table) and that plays the `confirm` role in `actiond.toml` is trusted with a
//! question: the well-known name only says where to send it, and a process nobody trusted answers
//! nothing. An unanswered sheet is a dismissal, never an allow.

use crate::acp_gate::AcpGate;
use crate::callers;
use crate::config::ActiondConfig;
use crate::peer::Peers;
use account_callers::ProcRoot;
use action_core::{ConfirmAnswer, ConfirmEnd, ConfirmId, ConfirmRequest, Confirmer};
use action_dbus::callers::Identity;
use action_dbus::{BusConnection, CONFIRM_BUS, ConfirmProxy};
use action_vocab::CallerRole;
use std::sync::Arc;
use std::time::Duration;

/// How long past the sheet's own expiry actiond waits before it stops: the shell that never answers
/// must not hold a call open for ever.
const GRACE: Duration = Duration::from_secs(10);

/// Asks through the shell's `Confirm1` (a sheet in phase A, the trusted surface in phase B). The
/// receipt's input proof says how the person answered; a spoken answer is never one.
#[derive(Debug, Clone)]
pub struct SheetConfirmer {
    connection: BusConnection,
    config: Arc<ActiondConfig>,
    who: Arc<Identity>,
    peers: Peers,
    grace: Duration,
}

impl SheetConfirmer {
    /// Asks over `connection`, trusting the `confirm` role of the shipped configuration, held by
    /// the processes the shipped `actiond-callers.toml` names.
    #[must_use]
    pub fn new(connection: BusConnection) -> Self {
        let config = ActiondConfig::shipped().unwrap_or_else(|_| ActiondConfig::empty());
        let who = Arc::new(Identity::on_system(connection.clone(), callers::shipped()));
        Self::trusting(connection, Arc::new(config), who)
    }

    /// Asks over `connection`, trusting the `confirm` role of `config` for the app `who` names.
    pub fn trusting(
        connection: BusConnection,
        config: Arc<ActiondConfig>,
        who: Arc<Identity>,
    ) -> Self {
        let peers = Peers::new(connection.clone(), Arc::clone(&config), Arc::clone(&who));
        Self {
            connection,
            config,
            who,
            peers,
            grace: GRACE,
        }
    }

    /// Trusts the agent host's role only while `acp` shows its setting on.
    #[must_use]
    pub fn gated(mut self, acp: AcpGate, proc_root: &ProcRoot) -> Self {
        self.peers = Peers::gated(
            self.connection.clone(),
            Arc::clone(&self.config),
            Arc::clone(&self.who),
            proc_root,
            acp,
        );
        self
    }

    /// Waits `grace` past a sheet's own expiry before ending it as expired.
    #[must_use]
    pub fn waiting(mut self, grace: Duration) -> Self {
        self.grace = grace;
        self
    }

    /// Whether the owner of the sheet's service is the one process actiond trusts to draw there.
    async fn trusted(&self) -> bool {
        self.peers
            .owner_of(CONFIRM_BUS)
            .await
            .is_ok_and(|owner| owner.roles.contains(&CallerRole::Confirm))
    }

    async fn proxy(&self) -> Option<ConfirmProxy<'static>> {
        ConfirmProxy::builder(&self.connection)
            .destination(CONFIRM_BUS.to_owned())
            .ok()?
            .build()
            .await
            .ok()
    }

    async fn ask(&self, request: &ConfirmRequest) -> ConfirmAnswer {
        let Ok(text) = serde_json::to_string(request) else {
            return ConfirmAnswer::Ended(ConfirmEnd::Dismissed);
        };
        let Some(proxy) = self.proxy().await else {
            return ConfirmAnswer::Ended(ConfirmEnd::Dismissed);
        };
        let wait = Duration::from_secs(u64::from(request.expires.0)) + self.grace;
        let asked = action_client::requested(&self.connection, CONFIRM_BUS, proxy.confirm(&text));
        match tokio::time::timeout(wait, asked).await {
            Err(_) => ConfirmAnswer::Ended(ConfirmEnd::Expired),
            Ok(Ok(Ok((0, reply)))) => {
                serde_json::from_str(&reply).unwrap_or(ConfirmAnswer::Ended(ConfirmEnd::Dismissed))
            }
            Ok(Ok(Ok((1, _)))) => ConfirmAnswer::Ended(ConfirmEnd::Cancelled),
            Ok(_) => ConfirmAnswer::Ended(ConfirmEnd::Dismissed),
        }
    }
}

impl Confirmer for SheetConfirmer {
    async fn confirm(&self, request: ConfirmRequest) -> ConfirmAnswer {
        if !self.trusted().await {
            return ConfirmAnswer::Ended(ConfirmEnd::Dismissed);
        }
        self.ask(&request).await
    }

    async fn cancel(&self, id: &ConfirmId) {
        if !self.trusted().await {
            return;
        }
        if let Some(proxy) = self.proxy().await {
            let _ = proxy.cancel(id.as_str()).await;
        }
    }
}
