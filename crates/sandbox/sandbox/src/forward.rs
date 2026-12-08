//! The forwarder of the allow-list network mode, std only.
//!
//! Inside the sandbox the forwarder listens on a loopback port and hands each connection to one
//! unix socket, where the egress proxy listens outside. It only copies bytes; it neither reads,
//! logs nor keeps them, and it cannot be pointed anywhere else: its destination is a socket path.

use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// Connections served at once, per listener. A flood waits in the kernel's queue.
pub const MAX_LIVE: usize = 32;

/// A stream that can be copied in both directions at once.
pub trait Duplex: Read + Write + Send + Sized + 'static {
    /// A second handle on the same stream.
    ///
    /// # Errors
    /// Returns the I/O error when the stream cannot be duplicated.
    fn dup(&self) -> io::Result<Self>;
    /// Tells the peer no more bytes are coming.
    fn finish(&self);
    /// Reads fail with a timeout after `limit` (`None`: wait for ever).
    ///
    /// # Errors
    /// Returns the I/O error when the timeout cannot be set.
    fn limit_reads(&self, limit: Option<std::time::Duration>) -> io::Result<()>;
}

impl Duplex for TcpStream {
    fn dup(&self) -> io::Result<Self> {
        self.try_clone()
    }
    fn finish(&self) {
        let _ = self.shutdown(std::net::Shutdown::Write);
    }
    fn limit_reads(&self, limit: Option<std::time::Duration>) -> io::Result<()> {
        self.set_read_timeout(limit)
    }
}

impl Duplex for UnixStream {
    fn dup(&self) -> io::Result<Self> {
        self.try_clone()
    }
    fn finish(&self) {
        let _ = self.shutdown(std::net::Shutdown::Write);
    }
    fn limit_reads(&self, limit: Option<std::time::Duration>) -> io::Result<()> {
        self.set_read_timeout(limit)
    }
}

fn copy<A: Duplex, B: Duplex>(from: &mut A, to: &mut B) {
    let mut chunk = [0_u8; 16 * 1024];
    while let Ok(n) = from.read(&mut chunk) {
        if n == 0 || to.write_all(&chunk[..n]).is_err() {
            break;
        }
    }
    to.finish();
}

/// Copies `a` to `b` and `b` to `a` until both directions have ended.
pub fn splice<A: Duplex, B: Duplex>(a: A, b: B) {
    let (Ok(mut a_out), Ok(mut b_out)) = (a.dup(), b.dup()) else {
        return;
    };
    let (mut a_in, mut b_in) = (a, b);
    let back = std::thread::spawn(move || copy(&mut b_in, &mut a_out));
    copy(&mut a_in, &mut b_out);
    let _ = back.join();
}

/// A counter that keeps a listener from serving more than [`MAX_LIVE`] connections at once.
#[derive(Debug, Clone, Default)]
pub(crate) struct Live(Arc<AtomicUsize>);

impl Live {
    pub(crate) fn take(&self) -> Option<Held> {
        let before = self.0.fetch_add(1, Ordering::SeqCst);
        if before >= MAX_LIVE {
            self.0.fetch_sub(1, Ordering::SeqCst);
            return None;
        }
        Some(Held(Arc::clone(&self.0)))
    }
}

pub(crate) struct Held(Arc<AtomicUsize>);

impl Drop for Held {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Inside the sandbox: accepts on `listener` and splices each connection with a fresh connection
/// to the unix socket at `socket`. Runs until the listener fails (the process ends).
pub fn forward(listener: &TcpListener, socket: &Path) {
    let live = Live::default();
    for incoming in listener.incoming() {
        let Ok(client) = incoming else { continue };
        let Some(held) = live.take() else { continue };
        let Ok(upstream) = UnixStream::connect(socket) else {
            continue;
        };
        std::thread::spawn(move || {
            splice(client, upstream);
            drop(held);
        });
    }
}

/// A unix socket whose accepted connections are handed to `serve`, at most [`MAX_LIVE`] at once.
/// Dropping it stops accepting and removes the socket file. The one copy of that shutdown,
/// for the egress proxy.
#[derive(Debug)]
pub(crate) struct Listening {
    path: PathBuf,
    stop: Arc<AtomicBool>,
}

impl Listening {
    /// Listens on `path` (which must not exist). Each accepted connection comes with its slot
    /// in `serve`, which runs on the accepting thread and decides what runs on a thread of its own.
    pub(crate) fn start(
        path: &Path,
        serve: impl Fn(UnixStream, Held) + Send + 'static,
    ) -> io::Result<Self> {
        let listener = UnixListener::bind(path)?;
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        // Detached: dropping the listening end wakes the thread and does not wait for it, so one
        // dropped after its directory was removed cannot hang the caller.
        std::thread::spawn(move || {
            let live = Live::default();
            for incoming in listener.incoming() {
                if flag.load(Ordering::SeqCst) {
                    break;
                }
                let Ok(client) = incoming else { continue };
                let Some(held) = live.take() else { continue };
                serve(client, held);
            }
        });
        Ok(Self {
            path: path.to_owned(),
            stop,
        })
    }
}

impl Drop for Listening {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // A connection wakes the blocked accept so the thread sees the flag.
        let _ = UnixStream::connect(&self.path);
        let _ = std::fs::remove_file(&self.path);
    }
}
