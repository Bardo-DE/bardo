//! What the API-key family shares: the account's one secret is an API key that never leaves
//! accountd, checked by listing the provider's models with it. The listing is only a check (a 200
//! with a readable body is a live key); nothing in it is kept, so no model list sits in accountd
//! or on any bus.

use account_capability::Capability;
use account_capability::CapabilityKind;
use account_capability::{Claim, Offer, Provenance, Subject};
use account_core::AccountId;
use account_core::request_to;
use account_core::{
    AccountLabel, Audience, Credential, EndpointUrl, Family, IssuedToken, Restriction,
    SecretPurpose, SecretText,
};
use account_provider::{Presented, ProviderError, ProviderSession, ProviderSpec, Signed};
use http_core::http::Method;
use http_core::http::header::{ACCEPT, AUTHORIZATION, HeaderName};
use http_core::http::request::Builder;
use http_core::{Http, SensitiveHeader};

/// The key a presented credential holds, or `Unauthorized` when the account has none.
pub(crate) fn key_of(presented: &Presented) -> Result<&SecretText, ProviderError> {
    match presented {
        Presented::Credential(Credential::ApiKey(key)) => Ok(key),
        _ => Err(ProviderError::Unauthorized),
    }
}

/// The check's target: the check URL under the file's chat endpoint, and how the company
/// wants the key presented, which its wire family says.
fn target_of(spec: &ProviderSpec) -> Result<(EndpointUrl, Family), ProviderError> {
    let (base, family) = spec
        .capabilities
        .iter()
        .filter(|row| row.capability.kind() == CapabilityKind::Llm)
        .find_map(|row| Some((row.endpoint.as_ref()?, row.family)))
        .ok_or(ProviderError::Unreadable)?;
    let url = EndpointUrl::parse(&format!("{}/{}", base.trim_end_matches('/'), "models"))
        .map_err(ProviderError::garbled)?;
    Ok((url, family))
}

/// The version header Anthropic's API requires with every call.
const ANTHROPIC_VERSION: &str = "2023-06-01";

/// `request` carrying `key` the way the company documents: `x-api-key` and `anthropic-version`
/// for Anthropic's Messages API, `x-goog-api-key` for Gemini, a bearer token for the
/// OpenAI-compatible rest (`OpenAI`).
pub(crate) fn present_key(request: Builder, family: Family, key: &SecretText) -> Builder {
    match family {
        Family::Messages => request
            .sensitive_header(HeaderName::from_static("x-api-key"), key.expose())
            .header("anthropic-version", ANTHROPIC_VERSION),
        Family::GenerateContent => {
            request.sensitive_header(HeaderName::from_static("x-goog-api-key"), key.expose())
        }
        _ => request.sensitive_header(AUTHORIZATION, &format!("Bearer {}", key.expose())),
    }
}

/// Lists the models with `key`. A refused key is `Unauthorized` (or `Forbidden`), a server that
/// is down or busy `Unreachable`, an answer that is not a list `Unreadable`. The list is dropped.
pub(crate) async fn check<H: Http>(
    http: &H,
    spec: &ProviderSpec,
    key: &SecretText,
) -> Result<(), ProviderError> {
    let (url, family) = target_of(spec)?;
    check_at(http, &url, family, key).await
}

/// The one call that checks a key, at `url`, presented the way `family` wants.
async fn check_at<H: Http>(
    http: &H,
    url: &EndpointUrl,
    family: Family,
    key: &SecretText,
) -> Result<(), ProviderError> {
    let request = request_to(Method::GET, url)
        .map_err(ProviderError::down)?
        .header(ACCEPT, "application/json");
    // A key that cannot be a header's value is never sent; the request fails as an unreachable
    // server would, as it did when the client refused it.
    let request = present_key(request, family, key)
        .body(Vec::new())
        .map_err(ProviderError::down)?;
    let response = http.send(request).await.map_err(ProviderError::down)?;
    match response.status().as_u16() {
        200..=299 => {
            if is_listing(response.body()) {
                Ok(())
            } else {
                Err(ProviderError::Unreadable)
            }
        }
        401 => Err(ProviderError::Unauthorized),
        403 => Err(ProviderError::Forbidden),
        408 | 425 | 429 | 500..=599 => Err(ProviderError::Unreachable),
        _ => Err(ProviderError::Unreadable),
    }
}

/// Whether `body` looks like a models list or a key's description: a JSON object with `data` (`OpenAI`, Anthropic)
/// or `models` (Gemini). A cheap structural check; nothing is parsed or kept.
fn is_listing(body: &[u8]) -> bool {
    let text = String::from_utf8_lossy(body);
    let text = text.trim_start();
    text.starts_with('{') && (text.contains("\"data\"") || text.contains("\"models\""))
}

/// What a live key can do: the file's language-model rows, shown by a small real call, and the
/// agent programs it names.
pub(crate) fn claims(spec: &ProviderSpec) -> Vec<Claim> {
    let models = spec
        .capabilities
        .iter()
        .filter(|row| row.capability.kind() == CapabilityKind::Llm)
        .map(|row| Claim {
            subject: Subject::Account,
            offer: Offer::Present(row.capability.clone()),
            provenance: Provenance::Probed,
        });
    // The agent programs the file names may run on this key. Declared, not probed: the file says
    // so, and the key's one call checks the key, not the programs.
    let agents = spec
        .capabilities
        .iter()
        .filter_map(|row| match &row.capability {
            Capability::Agent(agent) => Some(Claim {
                subject: Subject::Agent(agent.program.clone()),
                offer: Offer::Present(row.capability.clone()),
                provenance: Provenance::Declared,
            }),
            _ => None,
        });
    models.chain(agents).collect()
}

/// The finished sign-in of a live key.
pub(crate) fn signed(spec: &ProviderSpec, key: SecretText) -> Signed {
    Signed::new(
        AccountLabel(spec.label.clone()),
        vec![(SecretPurpose::ApiKey, Credential::ApiKey(key))],
        claims(spec),
        Vec::new(),
        Restriction::none(),
    )
}

/// An open account. An API key is never handed to an app, whatever the audience: only the agent
/// launcher's call reads it, and only for a process the launcher spawns.
#[derive(Debug)]
pub struct KeySession {
    account: AccountId,
}

impl KeySession {
    pub(crate) fn new(account: AccountId) -> Self {
        Self { account }
    }

    /// The account it is open for.
    #[must_use]
    pub fn account(&self) -> &AccountId {
        &self.account
    }
}

impl ProviderSession for KeySession {
    #[expect(
        clippy::unused_async_trait_impl,
        reason = "`access_token` implements an async trait method, and this implementation has nothing to wait for"
    )]
    async fn access_token(&self, _audience: &Audience) -> Result<IssuedToken, ProviderError> {
        Err(ProviderError::Forbidden)
    }

    fn renewed(&self) -> Option<Credential> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_listing_is_an_object_with_data() {
        const CASES: &[(&str, bool)] = &[
            (r#"{"data":[]}"#, true),
            (r#"{"models":[{"name":"models/gemini"}]}"#, true),
            (r#"  {"object":"list","data":[{"id":"m"}]}"#, true),
            ("<html>captive portal</html>", false),
            (r#"{"error":{"message":"x"}}"#, false),
            ("", false),
        ];
        for (body, want) in CASES {
            assert_eq!(is_listing(body.as_bytes()), *want, "{body}");
        }
    }

    #[test]
    fn each_company_gets_its_documented_header() {
        let url = base_url::WebUrl::parse("https://api.example.org/v1/models").expect("url");
        let key = SecretText::new("KEY");
        let headers = |family| {
            present_key(http_core::request(Method::GET, &url), family, &key)
                .body(Vec::<u8>::new())
                .expect("request")
                .headers()
                .iter()
                .map(|(name, value)| {
                    let value = value.to_str().expect("text").to_owned();
                    (name.as_str().to_owned(), value)
                })
                .collect::<Vec<_>>()
        };
        let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        assert_eq!(
            headers(Family::Messages),
            [
                pair("x-api-key", "KEY"),
                pair("anthropic-version", "2023-06-01")
            ]
        );
        assert_eq!(
            headers(Family::GenerateContent),
            [pair("x-goog-api-key", "KEY")]
        );
        assert_eq!(
            headers(Family::ChatCompletions),
            [pair("authorization", "Bearer KEY")]
        );
    }
}
