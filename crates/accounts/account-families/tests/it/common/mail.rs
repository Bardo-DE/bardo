//! The mail servers a generic sign-in tries its password at: a fake IMAP server
//! per connection security, one planted login, and a connector that sends whatever the account
//! names (`imap.fake.test:993`, `mail.fake.test:1143`) to the fake of the same protocol and
//! security on this computer.
#![allow(
    dead_code,
    reason = "each test file uses a part of the shared helpers, so some are unused in each"
)]

use account_core::Tls;
use account_fake_servers::net::{Bind, port_of};
use account_fake_servers::{Accounts, FakeImap, MailHandle, Running, mailbox, tls};
use account_proxy::{Connect, RelayFault};
use account_proxy_io::{NetStream, RustlsConnect};
use base_url::Origin;

/// The fakes, kept running for as long as this is held.
pub struct MailWorld {
    wire: Wire,
    _servers: Vec<Running<MailHandle>>,
}

/// The ports of the fakes by connection security: implicit TLS, STARTTLS, plain.
#[derive(Debug, Clone, Copy)]
struct Ports {
    implicit: u16,
    starttls: u16,
    plain: u16,
}

impl Ports {
    fn of(self, tls: Tls) -> u16 {
        match tls {
            Tls::Implicit => self.implicit,
            Tls::StartTls => self.starttls,
            Tls::Plain => self.plain,
        }
    }
}

/// A connector that reaches the fakes and trusts their scratch CA and nothing else.
#[derive(Debug, Clone)]
pub struct Wire {
    inner: RustlsConnect,
    imap: Ports,
}

impl MailWorld {
    /// An IMAP fake per security, each letting `user` in with `password`.
    pub async fn start(user: &str, password: &str) -> Self {
        let accounts = Accounts::password(user, password);
        let mut servers = Vec::new();
        let mut ports = Vec::new();
        for tls in [Tls::Implicit, Tls::StartTls, Tls::Plain] {
            let running = FakeImap::start(&Bind::Port(0), tls, accounts.clone(), mailbox(1))
                .await
                .expect("fake mail server");
            ports.push(port_of(running.address()));
            servers.push(running);
        }
        Self {
            wire: Wire {
                inner: RustlsConnect::trusting([tls::ca_der()]),
                imap: Ports {
                    implicit: ports[0],
                    starttls: ports[1],
                    plain: ports[2],
                },
            },
            _servers: servers,
        }
    }

    /// The connector to give the provider.
    pub fn wire(&self) -> Wire {
        self.wire.clone()
    }
}

impl Wire {
    /// A connector whose every port is closed: the servers cannot be reached.
    pub fn nowhere() -> Self {
        let closed = || {
            let held = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
            held.local_addr().expect("addr").port()
        };
        let ports = Ports {
            implicit: closed(),
            starttls: closed(),
            plain: closed(),
        };
        Self {
            inner: RustlsConnect::trusting([tls::ca_der()]),
            imap: ports,
        }
    }

    fn here(&self, origin: &Origin, tls: Tls) -> Origin {
        Origin {
            scheme: origin.scheme,
            host: "127.0.0.1".to_owned(),
            port: self.imap.of(tls),
        }
    }
}

impl Connect for Wire {
    type Stream = NetStream;

    async fn dial(&self, origin: &Origin, tls: Tls) -> Result<NetStream, RelayFault> {
        self.inner.dial(&self.here(origin, tls), tls).await
    }

    async fn upgrade(&self, stream: NetStream, _host: &str) -> Result<NetStream, RelayFault> {
        self.inner.upgrade(stream, "127.0.0.1").await
    }
}
