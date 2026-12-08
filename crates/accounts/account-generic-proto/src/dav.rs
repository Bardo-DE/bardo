//! Finding a generic DAV server from the name a person typed.
//!
//! That is `.well-known/caldav` and `.well-known/carddav` on a bare server, or the address itself
//! when it names a path, and a `PROPFIND` with the password at each to see that it is accepted
//! (dav-proto's discovery as far as the principal).

use crate::{Error, bodiless, web};
use account_capability::{AbsentReason, CapabilityKind, Claim, Offer, Provenance, Subject};
use account_core::{EndpointUrl, Family};
use account_provider::ProviderSpec;
use dav_proto::discovery::{Discovery, Error as DiscoveryError, Step, Until};
use http::header::AUTHORIZATION;
use http::{HeaderValue, Method, Request, Response, Uri};

/// One DAV service a generic server may offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Service {
    /// The capability it is.
    pub kind: CapabilityKind,
    /// The family of its endpoint.
    pub family: Family,
    /// Where a bare server publishes it (RFC 6764).
    pub well_known: &'static str,
}

/// The two DAV services a generic server may offer.
pub const SERVICES: [Service; 2] = [
    Service {
        kind: CapabilityKind::Calendar,
        family: Family::CalDav,
        well_known: "/.well-known/caldav",
    },
    Service {
        kind: CapabilityKind::Contacts,
        family: Family::CardDav,
        well_known: "/.well-known/carddav",
    },
];

/// Where to look for a service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Root {
    /// The address names the service itself (it has a path), or names nowhere (`None`).
    Is(Option<EndpointUrl>),
    /// A bare server: ask this `.well-known` URL where the service is.
    WellKnown(EndpointUrl),
}

/// Where `service` is on `server`: the address itself when it names a path, else wherever its
/// `.well-known` points.
#[must_use]
pub fn root(server: &EndpointUrl, service: &Service) -> Root {
    if server.path() != "/" {
        return Root::Is(server.join("/"));
    }
    match server.join(service.well_known) {
        Some(url) => Root::WellKnown(url),
        None => Root::Is(None),
    }
}

/// The request for a `.well-known` URL.
///
/// # Errors
///
/// [`Error::Insecure`] when `url` is plain `http` to another computer, [`Error::Unreadable`] when
/// it is not a web address or the request cannot be built.
pub fn well_known_request(url: &EndpointUrl) -> Result<Request<Vec<u8>>, Error> {
    bodiless(Method::GET, url, None)
}

/// The PROPFIND that asks `url` for its principal with the account's `authorization`, and the
/// discovery that reads the answer ([`accepted`]).
///
/// # Errors
///
/// As [`well_known_request`]: the URL is insecure or not a web address. [`Error::Request`] when
/// the request cannot be built.
pub fn probe(
    url: &EndpointUrl,
    authorization: HeaderValue,
) -> Result<(Discovery, Request<Vec<u8>>), Error> {
    let uri: Uri = web(url)?.as_str().parse().map_err(Error::Uri)?;
    let mut discovery = Discovery::new(uri).until(Until::Principal);
    // A discovery that has not begun always has a request to send.
    let Step::Send(request) = discovery.poll() else {
        return Err(Error::Unreadable);
    };
    let mut request = Request::try_from(request)
        .map_err(Error::Request)?
        .map(String::into_bytes);
    request.headers_mut().insert(AUTHORIZATION, authorization);
    Ok((discovery, request))
}

/// Whether the server answered the probe: `true` for a success (whatever it put in the body),
/// `false` when it does not speak DAV there, a refusal or a failure as the error.
///
/// # Errors
///
/// [`Error::Refused`] when the server refused the credential and [`Error::Unreachable`] when it
/// failed with a 5xx.
pub fn accepted(discovery: &mut Discovery, response: &Response<Vec<u8>>) -> Result<bool, Error> {
    match discovery.handle_response(response.status().as_u16(), response.body()) {
        Ok(()) | Err(DiscoveryError::InvalidResponse(_)) => Ok(true),
        Err(DiscoveryError::Unauthorized | DiscoveryError::Forbidden) => Err(Error::Refused),
        Err(DiscoveryError::Status(500..=599)) => Err(Error::Unreachable),
        Err(_) => Ok(false),
    }
}

/// The spec's row for `kind` as found, or the kind missing on this server.
#[must_use]
pub fn claim(spec: &ProviderSpec, kind: CapabilityKind, present: bool) -> Claim {
    let row = spec
        .capabilities
        .iter()
        .find(|row| row.capability.kind() == kind);
    let offer = match (present, row) {
        (true, Some(row)) => Offer::Present(row.capability.clone()),
        _ => Offer::Absent {
            kind,
            reason: AbsentReason::NotOnServer,
        },
    };
    Claim {
        subject: Subject::Account,
        offer,
        provenance: Provenance::Discovered,
    }
}

#[cfg(test)]
mod tests;
