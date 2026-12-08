//! The forwarder: bytes in, the same bytes out, to one destination only. Tested on unix socket
//! pairs.

use sandbox::forward::splice;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;

#[test]
fn splice_copies_both_ways_and_passes_the_end() {
    let (mut near, a) = UnixStream::pair().expect("pair");
    let (b, mut far) = UnixStream::pair().expect("pair");
    let worker = std::thread::spawn(move || splice(a, b));
    near.write_all(b"request").expect("write");
    near.shutdown(std::net::Shutdown::Write).expect("shutdown");
    let mut got = String::new();
    far.read_to_string(&mut got).expect("read");
    assert_eq!(got, "request");
    far.write_all(b"reply").expect("write");
    far.shutdown(std::net::Shutdown::Write).expect("shutdown");
    let mut back = String::new();
    near.read_to_string(&mut back).expect("read");
    assert_eq!(back, "reply");
    worker.join().expect("splice ends");
}
