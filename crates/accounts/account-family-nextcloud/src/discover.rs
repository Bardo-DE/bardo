//! What a signed-in Nextcloud account can do and where its servers are: the OCS capabilities
//! (which apps are on), the DAV principal (who the user id is, where the calendar and address
//! book homes are) and the files root with its quota. Every request carries the new app
//! password, so a refused one is found here, before anything is stored. The requests and the
//! reading of the answers are account-nextcloud-proto's and dav-proto's; this sends them.

use super::fault;
use account_capability::Claim;
use account_core::web_url;
use account_core::{EndpointUrl, LoginName, SecretText, ServiceEndpoint};
use account_family_kit::Io;
use account_family_kit::password::{authorize, basic, fault_of, sensitive};
use account_nextcloud_proto::{endpoints, judged, ocs, paths};
use account_sheet::SignInFault;
use dav_proto::discovery::{Discovered, Discovery, Error as DiscoveryError, Step, Until};
use dav_proto::{HomeSetKind, PropertyName, Propfind};
use http_core::http::{Request, Response, Uri};
use http_core::{Http, HttpError, uri};

/// Who is signed in, and where.
#[derive(Debug, Clone)]
pub(super) struct Who {
    pub(super) server: EndpointUrl,
    pub(super) login: LoginName,
    pub(super) password: SecretText,
}

/// What was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Found {
    pub(super) claims: Vec<Claim>,
    pub(super) endpoints: Vec<ServiceEndpoint>,
}

impl Who {
    /// The request for the OCS capabilities.
    fn capabilities(&self) -> Result<Request<Vec<u8>>, SignInFault> {
        let authorization = sensitive(&basic(&self.login.0, &self.password)).map_err(fault_of)?;
        ocs::request(&self.server, authorization).map_err(fault)
    }

    fn propfind(
        &self,
        url: &EndpointUrl,
        props: [PropertyName; 2],
    ) -> Result<Request<Vec<u8>>, SignInFault> {
        let url = web_url(url).map_err(fault_of)?;
        self.signed(Propfind::new(url.as_str()).properties(props).build())
    }

    /// `request`, a discovery's or a PROPFIND's, as the `http` crate's type with the new app
    /// password.
    fn signed(&self, request: dav_proto::Request) -> Result<Request<Vec<u8>>, SignInFault> {
        let mut request = Request::try_from(request)
            .map_err(|error| fault_of(HttpError::malformed(error)))?
            .map(String::into_bytes);
        authorize(&mut request, &basic(&self.login.0, &self.password)).map_err(fault_of)?;
        Ok(request)
    }
}

/// Sends `request`; a success is returned, anything else is the fault it means.
async fn send(io: &Io, request: Request<Vec<u8>>) -> Result<Response<Vec<u8>>, SignInFault> {
    let response = io.http.send(request).await.map_err(fault_of)?;
    judged(&response).map_err(fault)?;
    Ok(response)
}

/// The principal and the homes it names, found by the DAV walk from the DAV root. The first
/// reply is also the first call that needs the password, so a refusal shows here; an answer
/// that is not a multistatus means no principal, and a later request that fails means the homes
/// are not known (the conventional paths stand in for them). A redirect is not followed: it is
/// read as the status it is, as the password goes only where the account's server is.
async fn walked(
    io: &Io,
    who: &Who,
    dav: &EndpointUrl,
) -> Result<(Option<Uri>, Discovered), SignInFault> {
    let root = uri(&web_url(dav).map_err(fault_of)?).map_err(fault_of)?;
    let mut discovery = Discovery::new(root).until(Until::HomeSets);
    let mut first = true;
    let found = loop {
        let request = match discovery.poll() {
            Step::Send(request) => request,
            Step::Done(found) => break found,
            _ => break Discovered::default(),
        };
        let reply = match send_signed(io, who, request).await {
            Ok(reply) => reply,
            Err(fault) if first => return Err(fault),
            Err(_) => break Discovered::default(),
        };
        match discovery.handle_response(reply.status().as_u16(), reply.body()) {
            Ok(()) => first = false,
            Err(DiscoveryError::Unauthorized | DiscoveryError::Forbidden) if first => {
                return Err(SignInFault::Refused);
            }
            Err(DiscoveryError::Status(500..=599)) if first => {
                return Err(SignInFault::Unreachable);
            }
            Err(DiscoveryError::Status(_)) if first => return Err(SignInFault::Unreadable),
            Err(_) => break Discovered::default(),
        }
    };
    Ok((discovery.principal().cloned(), found))
}

/// `request` with the new app password, sent.
async fn send_signed(
    io: &Io,
    who: &Who,
    request: dav_proto::Request,
) -> Result<Response<Vec<u8>>, SignInFault> {
    io.http.send(who.signed(request)?).await.map_err(fault_of)
}

/// Finds out what the account can do.
pub(super) async fn discover(io: &Io, who: &Who) -> Result<Found, SignInFault> {
    let unreadable = || SignInFault::Unreadable;
    let dav = paths::dav_root(&who.server).ok_or_else(unreadable)?;

    let (principal, found) = walked(io, who, &dav).await?;
    let user = principal
        .and_then(|uri| paths::user_of(uri.path()))
        .unwrap_or_else(|| who.login.0.clone());

    let capabilities = io.http.send(who.capabilities()?).await.map_err(fault_of)?;
    let claims = ocs::capabilities(&capabilities).map_err(fault)?;

    let files = paths::files(&who.server, &user).ok_or_else(unreadable)?;
    // The files root answers or the account has no storage worth offering; the quota is the
    // question asked (the claim says it is reported).
    send(
        io,
        who.propfind(
            &files,
            [
                PropertyName::QUOTA_USED_BYTES,
                PropertyName::QUOTA_AVAILABLE_BYTES,
            ],
        )?,
    )
    .await?;

    let first = |kind| {
        found
            .home_sets(kind)
            .iter()
            .find_map(|uri| EndpointUrl::parse(&uri.to_string()).ok())
    };
    let endpoints = endpoints(
        &who.server,
        &user,
        &who.login,
        &claims,
        first(HomeSetKind::Calendar),
        first(HomeSetKind::AddressBook),
    )
    .ok_or_else(unreadable)?;
    Ok(Found { claims, endpoints })
}
