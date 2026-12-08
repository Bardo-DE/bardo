//! The service's side of a socket, by hand.

use input_broker_wire::{Reply, Request, decode_request, encode_reply};
use rustix::net::{AddressFamily, RecvFlags, SendFlags, SocketFlags, SocketType, recv, socketpair};
use std::os::fd::OwnedFd;

/// A blocking socket pair: the client's end (it only ever sends with `DONTWAIT`) and ours.
pub(crate) fn pair() -> (OwnedFd, Stand) {
    let (client, service) = socketpair(
        AddressFamily::UNIX,
        SocketType::SEQPACKET,
        SocketFlags::CLOEXEC,
        None,
    )
    .expect("socket pair");
    (client, Stand { sock: service })
}

#[derive(Debug)]
pub(crate) struct Stand {
    pub sock: OwnedFd,
}

impl Stand {
    /// The next datagram, decoded; `None` once the client has gone.
    pub(crate) fn next(&self) -> Option<Request> {
        let mut buf = [0u8; 4096];
        let (n, _) = recv(&self.sock, &mut buf[..], RecvFlags::empty()).expect("recv");
        (n > 0).then(|| decode_request(&buf[..n]).expect("a request that parses"))
    }

    pub(crate) fn reply(&self, reply: &Reply) {
        let bytes = encode_reply(reply).expect("encodes");
        rustix::net::send(&self.sock, &bytes, SendFlags::NOSIGNAL).expect("send");
    }
}
