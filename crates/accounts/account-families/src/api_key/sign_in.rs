//! The `ApiKey` sign-in flow: one hidden field, the models listing as the check, a review.

use crate::key::{check, signed};
use account_core::SecretText;
use account_family_kit::{Flow, Move};
use account_provider::{ProviderSpec, SignInMode, SignInStep, Signed};
use account_sheet::{
    Entry, FieldAnswer, FieldKind, FieldSpec, FieldValue, SignInFault, SignInInput,
};
use http_core::Http;
use http_reqwest::ReqwestHttp;
use std::sync::Arc;

/// The `ApiKey` sign-in flow.
pub struct ApiKeyFlow<H = ReqwestHttp> {
    spec: ProviderSpec,
    http: Arc<H>,
    mode: SignInMode,
}

impl<H> std::fmt::Debug for ApiKeyFlow<H> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ApiKeyFlow")
            .field("spec", &self.spec.id)
            .finish_non_exhaustive()
    }
}

impl<H> ApiKeyFlow<H> {
    pub(super) fn new(spec: ProviderSpec, http: Arc<H>, mode: SignInMode) -> Self {
        Self { spec, http, mode }
    }

    /// The form: the key.
    fn form() -> Vec<FieldSpec> {
        vec![FieldSpec {
            kind: FieldKind::ApiKey,
            entry: Entry::Secret,
            required: true,
            prefill: None,
        }]
    }

    fn finished(&self, signed: Signed) -> Move<()> {
        match self.mode {
            SignInMode::Add => Move::Review(signed),
            SignInMode::Reauthenticate { .. } => Move::Done(signed),
            // a variant a newer the accounts service adds: the sign-in ends as unreadable
            _ => Move::Fail(SignInFault::Unreadable),
        }
    }
}

/// The key as typed, without the spaces a paste brings along.
fn typed_key(answers: &[FieldAnswer]) -> Option<SecretText> {
    answers
        .iter()
        .find(|a| a.kind == FieldKind::ApiKey)
        .and_then(|a| match &a.value {
            FieldValue::Secret(secret) => Some(secret.expose().trim().to_owned()),
            FieldValue::Plain(_) => None,
        })
        .filter(|key| !key.is_empty())
        .map(SecretText::new)
}

/// A company's key, checked at the company's address.
async fn company_signed<H: Http>(
    http: &H,
    spec: &ProviderSpec,
    answers: &[FieldAnswer],
) -> Result<Signed, SignInFault> {
    let key = typed_key(answers).ok_or(SignInFault::Unreadable)?;
    check(http, spec, &key).await.map_err(SignInFault::from)?;
    Ok(signed(spec, key))
}

impl<H: Http + 'static> ApiKeyFlow<H> {
    async fn submitted(&self, answers: Vec<FieldAnswer>) -> Move<()> {
        match company_signed(&*self.http, &self.spec, &answers).await {
            Ok(signed) => self.finished(signed),
            Err(fault) => Move::Fail(fault),
        }
    }
}

impl<H: Http + 'static> Flow for ApiKeyFlow<H> {
    type Mid = ();

    #[expect(
        clippy::unused_async_trait_impl,
        reason = "`start` implements an async trait method, and this implementation has nothing to wait for"
    )]
    async fn start(&mut self) -> Move<()> {
        Move::Next(SignInStep::AskFields(Self::form()), ())
    }

    async fn resume(&mut self, (): (), input: SignInInput) -> Move<()> {
        match input {
            SignInInput::Fields(answers) => self.submitted(answers).await,
            _ => Move::Fail(SignInFault::Unreadable),
        }
    }
}
