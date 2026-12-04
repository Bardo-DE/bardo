//! `xdg_activation_v1`: tokens for launching an app with focus handed over
//! (`HostCtx::activation_token`, `SurfaceHandle::activation_token`).

use std::sync::Mutex;

use smithay_client_toolkit::activation::{ActivationHandler, RequestData};
use tokio::sync::oneshot;

use crate::state::HostState;

/// Where a token request's answer goes. Taken when the token arrives (the request data is
/// `Sync`, and `new_token` gets it by shared reference).
pub(crate) type TokenReply = Mutex<Option<oneshot::Sender<Option<String>>>>;

impl ActivationHandler for HostState {
    type RequestUdata = TokenReply;

    /// Send `token` to the request's reply channel.
    fn new_token(&mut self, token: String, data: &RequestData<TokenReply>) {
        // The receiver may already be gone (the caller dropped the future awaiting it); a
        // failed send just means nobody is listening any more, which is not this handler's
        // problem to report.
        if let Some(reply) = data
            .udata
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
        {
            let _ = reply.send(Some(token));
        }
    }
}
