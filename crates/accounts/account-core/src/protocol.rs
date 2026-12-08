//! The wire protocol a relay speaks for an endpoint. A leaf: the endpoint (which names the
//! family) and the family (which names its protocol) both use it, and it names neither.

use base_url::UrlScheme;
use serde::{Deserialize, Serialize};

/// The wire protocol an authenticated relay speaks for an endpoint (`account-proxy`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndpointProtocol {
    /// IMAP: the relay authenticates and the app sees a `PREAUTH` greeting.
    Imap,
    /// SMTP submission: the relay does EHLO, STARTTLS and AUTH.
    Smtp,
    /// HTTP/1.1 (`WebDAV`, `CalDAV`, `CardDAV`, OCS, JMAP): the relay adds `Authorization`.
    Http,
}

impl EndpointProtocol {
    /// The protocol a URL scheme names; none for a scheme this build does not know.
    #[must_use]
    pub fn of_scheme(scheme: UrlScheme) -> Option<Self> {
        match scheme {
            UrlScheme::Http | UrlScheme::Https => Some(EndpointProtocol::Http),
            UrlScheme::Imap | UrlScheme::Imaps => Some(EndpointProtocol::Imap),
            UrlScheme::Smtp | UrlScheme::Smtps => Some(EndpointProtocol::Smtp),
            UrlScheme::Sieve | UrlScheme::Sieves | UrlScheme::Pop3 | UrlScheme::Pop3s => None,
        }
    }
}
