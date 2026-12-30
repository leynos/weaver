//! End-to-end tests that `--plain` selects the labelled layout.
//!
//! The renderer is exercised through the compiled binary against a fake daemon
//! that answers one request, so the test covers the whole path: the flag is
//! parsed, the presentation settings are loaded, the layout is selected, and
//! the rendered text reaches standard output. A test that only called the
//! renderer would not prove the flag is connected.

use std::{
    io::{BufRead, BufReader, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    thread,
    time::{Duration, Instant},
};

use assert_cmd::cargo::cargo_bin_cmd;
use tempfile::TempDir;

/// How long the harness waits for the CLI to connect.
const ACCEPT_TIMEOUT: Duration = Duration::from_secs(20);

/// A fake daemon that serves one connection with fixed replies.
struct OneShotDaemon {
    /// Bound address the CLI is pointed at.
    address: SocketAddr,
    /// Thread serving the single connection.
    handle: Option<thread::JoinHandle<()>>,
}

impl OneShotDaemon {
    /// Binds an ephemeral port and serves `payload` on standard output.
    fn start(payload: String) -> std::io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        listener.set_nonblocking(true)?;
        let address = listener.local_addr()?;
        let handle = thread::spawn(move || serve(&listener, &payload));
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

/// Serves one connection, writing `payload` then an exit record.
fn serve(listener: &TcpListener, payload: &str) {
    let Some(mut stream) = accept_before_deadline(listener) else {
        return;
    };
    let Ok(clone) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(clone);
    let mut request = String::new();
    reader.read_line(&mut request).ok();

    let line = serde_json::json!({
        "kind": "stream",
        "stream": "stdout",
        "data": payload,
    });
    if writeln!(stream, "{line}").is_err() {
        return;
    }
    let exit = serde_json::json!({ "kind": "exit", "status": 0 });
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

/// The captured output of one `weaver` invocation.
struct RunOutput {
    /// Standard output decoded as UTF-8.
    stdout: String,
}

/// Runs `weaver` with `extra` flags against `daemon`, asserting success.
fn run(daemon: &OneShotDaemon, extra: &[&str], home: &TempDir) -> RunOutput {
    run_with_env(daemon, extra, home, &[])
}

/// Runs `weaver` with `extra` flags and environment pairs, asserting success.
fn run_with_env(
    daemon: &OneShotDaemon,
    extra: &[&str],
    home: &TempDir,
    environment: &[(&str, &str)],
) -> RunOutput {
    let mut command = cargo_bin_cmd!("weaver");
    command
        .arg("--daemon-socket")
        .arg(daemon.endpoint())
        .arg("--output")
        .arg("human")
        .args([
            "definitions",
            "get",
            "--uri",
            "file:///nonexistent.rs",
            "--position",
            "1:1",
        ])
        // Presentation flags are command arguments, so they follow the
        // operation; a flag before the command would be a configuration flag
        // and the runtime rejects an unknown one there.
        .args(extra)
        .env_clear()
        .env("HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path().join("xdg"));
    for (key, value) in environment {
        command.env(key, value);
    }
    // The test must fail loudly if the binary cannot be run at all, so the
    // error is promoted to a panic with its own message.
    let output = match command.output() {
        Ok(output) => output,
        Err(error) => panic!("failed to run the weaver binary: {error}"),
    };
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(
        output.status.success(),
        "weaver must exit successfully, status {:?}, stderr: {stderr:?}",
        output.status
    );
    RunOutput {
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
    }
}

/// One definition naming a file that does not exist, so the layout is visible
/// without a source fixture.
fn payload() -> String { String::from(r#"[{"uri":"file:///nonexistent.rs","line":1,"column":1}]"#) }

#[test]
fn plain_selects_the_labelled_layout() {
    let home = TempDir::new().expect("temporary directory");
    let daemon = OneShotDaemon::start(payload()).expect("start fake daemon");

    let stdout = run(&daemon, &["--plain"], &home).stdout;

    assert!(
        stdout.contains("Definition 1 of 1"),
        "plain output carries the labelled heading: {stdout:?}"
    );
    assert!(
        stdout.contains("File: /nonexistent.rs"),
        "plain output labels the resolved path: {stdout:?}"
    );
    assert!(
        stdout.contains("Line: 1") && stdout.contains("Column: 1"),
        "plain output labels the position: {stdout:?}"
    );
    assert!(
        !stdout.contains('^'),
        "plain output carries no caret: {stdout:?}"
    );
}

#[test]
fn the_default_layout_is_the_decorated_one() {
    let home = TempDir::new().expect("temporary directory");
    let daemon = OneShotDaemon::start(payload()).expect("start fake daemon");

    let stdout = run(&daemon, &[], &home).stdout;

    assert!(
        !stdout.contains("Definition 1 of 1"),
        "without --plain no labelled heading appears: {stdout:?}"
    );
    assert!(
        stdout.contains("--> 1:1"),
        "the decorated header is present: {stdout:?}"
    );
}

/// Runs one invocation for a plain-mode case and returns its standard output.
fn run_plain_case(
    extra: &[&str],
    environment: &[(&str, &str)],
) -> Result<String, Box<dyn std::error::Error>> {
    let home = TempDir::new()?;
    let daemon = OneShotDaemon::start(payload())?;
    Ok(run_with_env(&daemon, extra, &home, environment).stdout)
}

#[test]
fn plain_false_overrides_a_plain_default() {
    let stdout = run_plain_case(&["--plain=false"], &[("WEAVER_PLAIN", "true")])
        .expect("run the plain-mode case");
    assert!(
        !stdout.contains("Definition 1 of 1"),
        "--plain=false selects the decorated layout: {stdout:?}"
    );
}

#[test]
fn plain_layers_from_the_environment() {
    let stdout = run_plain_case(&[], &[("WEAVER_PLAIN", "true")]).expect("run the plain-mode case");
    assert!(
        stdout.contains("Definition 1 of 1"),
        "WEAVER_PLAIN selects the labelled layout: {stdout:?}"
    );
}

#[test]
fn colour_flag_accepts_the_same_spellings_as_other_layers() {
    for value in ["NEVER", " never ", "Always"] {
        let home = TempDir::new().expect("temporary directory");
        let daemon = OneShotDaemon::start(payload()).expect("start fake daemon");
        let stdout = run(&daemon, &["--color", value], &home).stdout;
        assert!(
            !stdout.is_empty(),
            "--color {value:?} must be accepted and render output"
        );
    }
}
