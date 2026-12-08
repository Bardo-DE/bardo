//! The IO of the authenticated relay: [`RustlsConnect`], the `account_proxy::Connect` over TCP and
//! rustls (ring) with the platform's roots, its [`NetStream`], and [`TokioStream`], a tokio stream
//! as a `base_stream::ByteStream`. The machines and the relay are `account-proxy`'s and read
//! neither the network nor the clock.

mod tls;
mod tokio_stream;

pub use tls::{NetStream, RustlsConnect};
pub use tokio_stream::TokioStream;
