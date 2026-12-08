//! The autoconfig and DNS fakes driven with a minimal client.

use account_discover::{Dns, DnsError, MxRecord, SrvRecord};
use account_fake_servers::browser::split_loopback;
use account_fake_servers::http::{Request, Scheme, send};
use account_fake_servers::{FakeAutoconfig, FakeDns, autoconfig_xml};
use account_provider::DomainName;

async fn get(base: &str, path: &str, bearer: Option<&str>) -> account_fake_servers::Response {
    let (address, _) = split_loopback(base).expect("address");
    let mut request = Request::new("GET", path);
    if let Some(token) = bearer {
        request = request.with_header("Authorization", &format!("Bearer {token}"));
    }
    send(&address, Scheme::Http, &request).await.expect("get")
}

#[tokio::test]
async fn autoconfig_and_well_known_routes_are_a_table() {
    let server = FakeAutoconfig::start().await.expect("server");
    server.serve_autoconfig(&autoconfig_xml(
        "fake.test",
        ("imap.fake.test", 993),
        ("smtp.fake.test", 587),
    ));
    server.serve_redirect("/.well-known/caldav", "/dav/");
    server.serve_body("/.well-known/jmap", "application/json", "{}");

    let xml = get(
        server.base_url(),
        "/mail/config-v1.1.xml?emailaddress=a@fake.test",
        None,
    )
    .await;
    assert_eq!(
        (xml.status, xml.header("content-type")),
        (200, Some("text/xml"))
    );
    assert!(
        xml.text().contains("<hostname>imap.fake.test</hostname>")
            && xml.text().contains("<port>993</port>")
    );
    assert_eq!(
        get(
            server.base_url(),
            "/.well-known/autoconfig/mail/config-v1.1.xml",
            None
        )
        .await
        .status,
        200
    );
    let moved = get(server.base_url(), "/.well-known/caldav", None).await;
    assert_eq!(
        (moved.status, moved.header("location")),
        (301, Some("/dav/"))
    );
    assert_eq!(
        get(server.base_url(), "/.well-known/jmap", None)
            .await
            .text(),
        "{}"
    );
    assert_eq!(
        get(server.base_url(), "/.well-known/carddav", None)
            .await
            .status,
        404
    );
    assert_eq!(server.hits().len(), 5);
}

#[tokio::test]
async fn dns_answers_from_its_table_and_records_what_was_asked() {
    let imaps = SrvRecord {
        priority: 0,
        weight: 1,
        port: 993,
        target: DomainName::parse("imap.fake.test").expect("name"),
    };
    let mx = MxRecord {
        preference: 10,
        host: DomainName::parse("mx.fake.test").expect("name"),
    };
    let dns = FakeDns::new()
        .with_srv("_imaps._tcp.fake.test", vec![imaps.clone()])
        .with_mx("fake.test", vec![mx.clone()]);

    assert_eq!(dns.srv("_imaps._tcp.fake.test").await, Ok(vec![imaps]));
    assert_eq!(
        dns.srv("_imap._tcp.fake.test").await,
        Err(DnsError::NoRecords)
    );
    let domain = DomainName::parse("FAKE.test").expect("name");
    assert_eq!(dns.mx(&domain).await, Ok(vec![mx]));
    assert_eq!(
        dns.mx(&DomainName::parse("other.test").expect("name"))
            .await,
        Err(DnsError::NoRecords)
    );
    assert_eq!(
        dns.asked(),
        vec![
            "SRV _imaps._tcp.fake.test",
            "SRV _imap._tcp.fake.test",
            "MX fake.test",
            "MX other.test"
        ]
    );

    let dead = FakeDns::new().with_mx("fake.test", vec![]).unreachable();
    assert_eq!(dead.mx(&domain).await, Err(DnsError::Unreachable));
}
