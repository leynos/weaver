//! End-to-end checks that foreign text cannot reach a terminal.
//!
//! The renderer is exercised through the compiled `weaver` binary against a
//! fake daemon, so this suite covers the whole path a hostile byte travels:
//! the daemon's payload, the source file the payload names, and the daemon's
//! own diagnostics. Every case asserts the absence of an escape byte and the
//! presence of its `<U+XXXX>` spelling, so a suite that silently stopped
//! rendering could not pass by omission.
//!
//! The fake daemon binds a local TCP port, which keeps the suite independent of
//! `weaverd` and of a language server.

#[path = "support/fixture_io.rs"]
mod fixture_io;
#[path = "support/weaver_binary.rs"]
mod weaver_binary;

use std::{
    io::{BufRead, BufReader, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    process::Command,
    thread,
    time::{Duration, Instant},
};

use fixture_io::write_fixture_path;
use tempfile::TempDir;

/// How long the harness waits for the CLI to connect.
const ACCEPT_TIMEOUT: Duration = Duration::from_secs(20);

/// One scripted daemon reply.
#[derive(Clone)]
struct Reply {
    /// Stream the payload belongs to.
    stream: &'static str,
    /// Payload text, including any hostile bytes.
    data: String,
    /// Exit status reported after the payload.
    status: i32,
}

/// A fake daemon that serves one connection with fixed replies.
struct OneShotDaemon {
    /// Bound address the CLI is pointed at.
    address: SocketAddr,
    /// Thread serving the single connection.
    handle: Option<thread::JoinHandle<()>>,
}

impl OneShotDaemon {
    /// Binds an ephemeral port and prepares `replies`.
    fn start(replies: Vec<Reply>) -> std::io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        listener.set_nonblocking(true)?;
        let address = listener.local_addr()?;
        let handle = thread::spawn(move || serve(&listener, &replies));
        Ok(Self {
            address,
            handle: Some(handle),
        })
    }

    /// Returns the `tcp://` endpoint the CLI should use.
    fn endpoint(&self) -> String { format!("tcp://{}", self.address) }
}

impl Drop for OneShotDaemon {
    fn drop(&mut self) {
        if let Some(handle) = self.handle.take() {
            handle.join().ok();
        }
    }
}

/// Serves one connection, writing each reply as a JSON line.
fn serve(listener: &TcpListener, replies: &[Reply]) {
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

/// Runs `weaver` with `args` against `daemon`, returning stdout and stderr.
///
/// Configuration flags must precede the command tokens: the runtime splits
/// leading `--daemon-socket` off for the configuration loader and hands the
/// rest to `clap`, so a socket flag placed after `--output` is rejected. No
/// `--config-path` is passed; an isolated `HOME` and XDG directory keep
/// discovery away from the invoking user's real configuration.
fn run_weaver(daemon: &OneShotDaemon, args: &[&str]) -> Result<(String, String), String> {
    let binary = weaver_binary_path()?;
    let home = std::env::temp_dir().join(format!("weaver-hostile-{}", std::process::id()));
    let output = Command::new(binary)
        .args(["--daemon-socket", &daemon.endpoint()])
        .args(["--output", "human"])
        .args(args)
        .env_clear()
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", home.join("xdg-config"))
        .env("XDG_CACHE_HOME", home.join("xdg-cache"))
        .output()
        .map_err(|error| format!("failed to run weaver: {error}"))?;
    Ok((
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    ))
}

/// Returns the compiled `weaver` binary path.
fn weaver_binary_path() -> Result<&'static std::path::Path, String> {
    weaver_binary::resolve_or_build_weaver_binary_path().map_err(str::to_owned)
}

/// Asserts that `text` carries no escape byte and shows the neutralized form.
fn assert_neutralized(text: &str, expected: &str, context: &str) {
    assert!(
        !text.contains('\u{1b}'),
        "{context}: an escape byte reached the terminal: {text:?}"
    );
    assert!(
        text.contains(expected),
        "{context}: expected {expected:?} in {text:?}"
    );
}

/// Runs `definitions get` for a missing file against a daemon serving `reply`.
fn run_definitions_get(reply: Reply) -> Result<(String, String), String> {
    let daemon =
        OneShotDaemon::start(vec![reply]).map_err(|error| format!("start fake daemon: {error}"))?;
    run_weaver(
        &daemon,
        &[
            "definitions",
            "get",
            "--uri",
            "file:///nonexistent.rs",
            "--position",
            "1:1",
        ],
    )
}

#[test]
fn a_hostile_source_line_is_shown_as_code_points() {
    let temp = TempDir::new().expect("temporary directory");
    let path = write_fixture_path(
        &temp,
        "hostile.rs",
        "let title = \"\u{1b}]0;pwned\u{7}\";\n",
    )
    .expect("write hostile source");
    let uri = url::Url::from_file_path(&path)
        .map_err(|()| "temporary path must convert to a file URI")
        .expect("temporary path must convert to a file URI")
        .to_string();

    let payload = serde_json::json!([{
        "uri": uri,
        "line": 1,
        "column": 1,
    }])
    .to_string();
    let daemon = OneShotDaemon::start(vec![Reply {
        stream: "stdout",
        data: payload,
        status: 0,
    }])
    .expect("start fake daemon");

    let (stdout, _stderr) = run_weaver(
        &daemon,
        &["definitions", "get", "--uri", &uri, "--position", "1:1"],
    )
    .expect("run weaver");

    assert_neutralized(&stdout, "<U+001B>]", "stdout");
    assert_neutralized(&stdout, "<U+0007>", "stdout");
}

#[test]
fn a_hostile_daemon_diagnostic_is_neutralized_on_stderr() {
    let (stdout, stderr) = run_definitions_get(Reply {
        stream: "stderr",
        data: String::from("\u{1b}[2J\u{1b}[Hdaemon says hi"),
        status: 1,
    })
    .expect("run definitions get");

    assert!(stdout.is_empty() || !stdout.contains('\u{1b}'));
    assert_neutralized(&stderr, "<U+001B>[2J", "stderr");
}

#[test]
fn a_hostile_unknown_operation_is_neutralized() {
    let daemon = OneShotDaemon::start(vec![Reply {
        stream: "stdout",
        data: serde_json::json!({
            "status": "error",
            "type": "UnknownOperation",
            "details": {
                "domain": "observe",
                "operation": "\u{1b}[31mboom",
                "known_operations": ["\u{1b}[0mget-definition"],
            },
        })
        .to_string(),
        status: 1,
    }])
    .expect("start fake daemon");

    let (stdout, _stderr) =
        run_weaver(&daemon, &["observe", "\u{1b}[31mboom"]).expect("run weaver");

    assert_neutralized(&stdout, "<U+001B>[31m", "unknown operation");
}

#[test]
fn a_malformed_response_is_neutralized_and_reported() {
    let (stdout, stderr) = run_definitions_get(Reply {
        stream: "stdout",
        data: String::from("not json \u{1b}[2J"),
        status: 0,
    })
    .expect("run definitions get");

    assert_neutralized(&stdout, "<U+001B>[2J", "malformed response stdout");
    assert_neutralized(
        &stderr,
        "Could not parse the definitions payload",
        "malformed response stderr",
    );
}

#[test]
fn a_hostile_weaver_toml_is_neutralized() {
    let temp = TempDir::new().expect("temporary directory");
    write_fixture_path(&temp, "weaver.toml", "plain = \"maybe\\u001B[31m\"\n")
        .expect("write hostile configuration");
    let binary = weaver_binary_path().expect("resolve weaver binary");
    let home = std::env::temp_dir().join(format!("weaver-hostile-{}", std::process::id()));
    let output = Command::new(binary)
        .args(["--daemon-socket", "tcp://127.0.0.1:1"])
        .args(["--output", "human"])
        .args([
            "definitions",
            "get",
            "--uri",
            "file:///nonexistent.rs",
            "--position",
            "1:1",
        ])
        .current_dir(temp.path())
        .env_clear()
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", home.join("xdg-config"))
        .env("XDG_CACHE_HOME", home.join("xdg-cache"))
        .output()
        .expect("run weaver");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(!stdout.contains('\u{1b}'));
    assert_neutralized(&stderr, "<U+001B>[31m", "hostile configuration stderr");
}
