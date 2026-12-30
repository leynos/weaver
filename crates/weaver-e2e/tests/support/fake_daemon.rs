//! A scripted one-shot daemon for end-to-end CLI tests.
//!
//! It binds a loopback port, accepts one connection, reads the JSON Lines
//! request, and writes scripted stream and exit messages. Tests use it to put
//! the compiled `weaver` binary in a precise terminal context without starting
//! `weaverd` or a language server.

use std::{
    io::{BufRead, BufReader, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

/// How long the daemon waits for the CLI to connect.
const ACCEPT_TIMEOUT: Duration = Duration::from_secs(20);

/// One scripted daemon reply.
#[derive(Clone, Debug)]
pub(crate) struct Reply {
    /// Stream the payload belongs to.
    pub(crate) stream: &'static str,
    /// Payload text, including any hostile bytes.
    pub(crate) data: String,
    /// Exit status reported after the payload.
    pub(crate) status: i32,
}

/// A fake daemon that serves one connection with fixed replies.
pub(crate) struct FakeDaemon {
    /// Bound address the CLI is pointed at.
    address: SocketAddr,
    /// Thread serving the single connection.
    handle: Option<thread::JoinHandle<()>>,
    /// Delay in milliseconds before the first reply is written.
    delay: Arc<AtomicU64>,
}

impl FakeDaemon {
    /// Binds an ephemeral port and prepares `replies`.
    ///
    /// # Errors
    ///
    /// Returns an I/O error when the loopback listener cannot be bound.
    pub(crate) fn start(replies: Vec<Reply>) -> std::io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        listener.set_nonblocking(true)?;
        let address = listener.local_addr()?;
        let delay = Arc::new(AtomicU64::new(0));
        let served_delay = Arc::clone(&delay);
        let handle = thread::spawn(move || serve(&listener, &replies, &served_delay));
        Ok(Self {
            address,
            handle: Some(handle),
            delay,
        })
    }

    /// Waits `delay` after reading the request before writing any reply.
    ///
    /// Tests call this before spawning the CLI, so the response wait is
    /// deterministic and long enough for progress to appear.
    pub(crate) fn respond_after(&self, delay: Duration) {
        let millis = u64::try_from(delay.as_millis()).unwrap_or(u64::MAX);
        self.delay.store(millis, Ordering::Release);
    }

    /// Returns the `tcp://` endpoint the CLI should use.
    pub(crate) fn endpoint(&self) -> String { format!("tcp://{}", self.address) }
}

impl Drop for FakeDaemon {
    fn drop(&mut self) {
        if let Some(handle) = self.handle.take() {
            handle.join().ok();
        }
    }
}

/// Serves one connection, writing each reply as a JSON line.
fn serve(listener: &TcpListener, replies: &[Reply], delay: &AtomicU64) {
    let Some(mut stream) = accept_before_deadline(listener) else {
        return;
    };
    // Drain the request line so the CLI is not blocked writing it.
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(clone) => clone,
        Err(_) => return,
    });
    let mut request = String::new();
    reader.read_line(&mut request).ok();
    let millis = delay.load(Ordering::Acquire);
    if millis > 0 {
        thread::sleep(Duration::from_millis(millis));
    }

    for reply in replies {
        let line = serde_json::json!({
            "kind": "stream",
            "stream": reply.stream,
            "data": reply.data,
        });
        if writeln!(stream, "{line}").is_err() {
            return;
        }
        stream.flush().ok();
    }
    let exit = serde_json::json!({
        "kind": "exit",
        "status": replies.last().map_or(0, |reply| reply.status),
    });
    writeln!(stream, "{exit}").ok();
    stream.flush().ok();
}

/// Polls for a connection until the deadline.
fn accept_before_deadline(listener: &TcpListener) -> Option<TcpStream> {
    let deadline = Instant::now() + ACCEPT_TIMEOUT;
    while Instant::now() < deadline {
        match listener.accept() {
            Ok((stream, _)) => return Some(stream),
            Err(_) => thread::sleep(Duration::from_millis(10)),
        }
    }
    None
}
