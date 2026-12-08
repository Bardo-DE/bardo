//! The requests the replica sends, as values. Each is `Malformed` when the URL is not one the
//! `http` crate takes as a URI.

use base_url::WebUrl;
use dav_proto::{Depth, PropertyName, Propfind, SyncCollection, SyncLevel};
use http_core::HttpError;
use http_core::http::Request;

/// `request` as the `http` crate's type, which the seam sends.
fn sendable(request: dav_proto::Request) -> Result<Request<Vec<u8>>, HttpError> {
    let request = Request::try_from(request).map_err(HttpError::malformed)?;
    Ok(request.map(String::into_bytes))
}

fn propfind(
    url: &WebUrl,
    depth: Depth,
    props: impl IntoIterator<Item = PropertyName>,
) -> Result<Request<Vec<u8>>, HttpError> {
    sendable(
        Propfind::new(url.as_str())
            .depth(depth)
            .properties(props)
            .build(),
    )
}

/// What a listing reads of each resource.
const LISTED: [PropertyName; 3] = [
    PropertyName::GETETAG,
    PropertyName::RESOURCETYPE,
    PropertyName::GETCONTENTLENGTH,
];

/// A PROPFIND at depth 1 of what a listing needs.
pub fn list(url: &WebUrl) -> Result<Request<Vec<u8>>, HttpError> {
    propfind(url, Depth::One, LISTED)
}

/// A PROPFIND at depth 0 of what a listing needs, for one resource.
pub fn stat(url: &WebUrl) -> Result<Request<Vec<u8>>, HttpError> {
    propfind(url, Depth::Zero, LISTED)
}

/// A PROPFIND of the quota properties (RFC 4331).
pub fn quota(url: &WebUrl) -> Result<Request<Vec<u8>>, HttpError> {
    propfind(
        url,
        Depth::Zero,
        [
            PropertyName::QUOTA_USED_BYTES,
            PropertyName::QUOTA_AVAILABLE_BYTES,
        ],
    )
}

/// A sync-collection REPORT from `token` (empty for the first listing) over everything below
/// the folder (RFC 6578 section 3.3, `sync-level` `infinite`), asking for what a listing reads.
pub fn sync(url: &WebUrl, token: &str) -> Result<Request<Vec<u8>>, HttpError> {
    sendable(
        SyncCollection::new(url.as_str())
            .token(token)
            .level(SyncLevel::Infinite)
            .properties(LISTED)
            .build(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_report_asks_for_every_level_and_what_a_listing_reads_and_escapes_the_token() {
        let url = WebUrl::parse("http://127.0.0.1:1/dav/").expect("url");
        let request = sync(&url, "t&<1>").expect("request");
        let text = String::from_utf8(request.into_body()).expect("utf8");
        let doc = roxmltree::Document::parse(&text).expect("xml");
        let text_of = |name: &str| {
            doc.descendants()
                .find(|n| n.tag_name().name() == name)
                .and_then(|n| n.text())
                .map(str::to_owned)
        };
        assert_eq!(text_of("sync-token").as_deref(), Some("t&<1>"));
        assert_eq!(text_of("sync-level").as_deref(), Some("infinite"));
        for prop in ["getetag", "getcontentlength", "resourcetype"] {
            assert!(
                doc.descendants().any(|n| n.tag_name().name() == prop),
                "{prop}"
            );
        }
    }
}
