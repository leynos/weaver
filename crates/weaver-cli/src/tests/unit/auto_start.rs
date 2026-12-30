//! Tests for `execute_daemon_command` auto-start decision logic.
//!
//! Verifies that the CLI automatically starts the daemon when it detects
//! connection-refused errors, and that spawn failures are reported appropriately.

#[cfg(unix)]
use std::os::unix::net::UnixListener;
#[cfg(unix)]
use std::thread;
#[cfg(unix)]
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use std::{ffi::OsStr, io::Cursor, process::ExitCode};

use rstest::rstest;
#[cfg(unix)]
use tempfile::TempDir;
use weaver_config::{Config, RuntimePaths, SocketEndpoint};

use crate::{
    CommandInvocation,
    IoStreams,
    RenderPlan,
    ResolvedOutputFormat,
    cli::HumanRenderArgs,
    execute_daemon_command,
    lifecycle::LifecycleContext,
    tests::support::{decode_utf8, default_daemon_lines, respond_to_request, write_health_json},
};

/// Creates a minimal test invocation for daemon command tests.
fn make_invocation() -> CommandInvocation {
    CommandInvocation {
        domain: String::from("observe"),
        operation: String::from("test"),
        arguments: Vec::new(),
        render: HumanRenderArgs::default(),
    }
}

/// Exercises distinct auto-start failure paths:
/// - Spawn failure: binary doesn't exist → `LaunchDaemon` error
/// - Startup failure: binary exits with non-zero status → `StartupFailed` error
#[cfg(unix)]
#[rstest]
#[case::spawn_failure("/nonexistent/weaverd", "failed to spawn")]
#[case::startup_failure("/bin/false", "daemon exited before reporting ready")]
fn auto_start_failure_paths(#[case] daemon_binary: &str, #[case] expected_substring: &str) {
    // Socket on loopback port 1 reliably refuses connections on Unix
    // (privileged port, no service listening), triggering auto-start without
    // requiring daemon setup or mock servers.
    let config = Config {
        daemon_socket: SocketEndpoint::tcp("127.0.0.1", 1),
        ..Config::default()
    };
    let context = LifecycleContext {
        config: &config,
        config_arguments: &[],
        daemon_binary: Some(OsStr::new(daemon_binary)),
    };
    let invocation = make_invocation();
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let mut stdin = Cursor::new(Vec::new());
    let mut io = IoStreams::new(
        &mut stdin,
        &mut stdout,
        &mut stderr,
        crate::HostFacts::non_interactive(),
    );

    let plan = RenderPlan {
        format: ResolvedOutputFormat::Json,
        localizer: &ortho_config::NoOpLocalizer,
        loader: &crate::OrthoConfigLoader,
        config_arguments: &[],
    };
    let exit = execute_daemon_command(invocation, context, &mut io, &plan).exit;

    assert_eq!(exit, ExitCode::FAILURE);
    let stderr_text = decode_utf8(stderr, "stderr").expect("stderr utf8");
    assert!(
        stderr_text.contains("Waiting for daemon start..."),
        "auto-start should write waiting message: {stderr_text:?}"
    );
    assert!(
        stderr_text.contains(expected_substring),
        "expected stderr to contain {expected_substring:?}, got: {stderr_text:?}"
    );
    if daemon_binary == "/bin/false" {
        let health_path = RuntimePaths::from_config_readonly(&config)
            .expect("runtime paths should derive")
            .health_path()
            .display()
            .to_string();
        assert!(
            stderr_text.contains(&format!("Check health snapshot at {health_path}")),
            concat!(
                "startup guidance should use endpoint health path ",
                "{0:?}; got: {1:?}"
            ),
            health_path,
            stderr_text
        );
    }
}

/// Verifies that missing daemon binary provides actionable guidance.
/// Per roadmap 2.3.3, startup failures must use the three-part template
/// and mention `WEAVERD_BIN` and installation checks.
#[cfg(unix)]
#[test]
fn auto_start_missing_binary_shows_actionable_guidance() {
    let config = Config {
        daemon_socket: SocketEndpoint::tcp("127.0.0.1", 1),
        ..Config::default()
    };
    let context = LifecycleContext {
        config: &config,
        config_arguments: &[],
        daemon_binary: Some(OsStr::new("/nonexistent/weaverd")),
    };
    let invocation = make_invocation();
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let mut stdin = Cursor::new(Vec::new());
    let mut io = IoStreams::new(
        &mut stdin,
        &mut stdout,
        &mut stderr,
        crate::HostFacts::non_interactive(),
    );

    let plan = RenderPlan {
        format: ResolvedOutputFormat::Json,
        localizer: &ortho_config::NoOpLocalizer,
        loader: &crate::OrthoConfigLoader,
        config_arguments: &[],
    };
    let exit = execute_daemon_command(invocation, context, &mut io, &plan).exit;

    assert_eq!(exit, ExitCode::FAILURE);
    let stderr_text = decode_utf8(stderr, "stderr").expect("stderr utf8");

    // Three-part template per roadmap 2.3.3
    // Part 1: error line
    assert!(
        stderr_text.contains("error:"),
        "startup failure must have explicit error line"
    );

    // Part 2: alternatives block with actionable guidance
    assert!(
        stderr_text.to_lowercase().contains("weaverd_bin") || stderr_text.contains("WEAVERD_BIN"),
        "must mention WEAVERD_BIN environment variable"
    );
    assert!(
        stderr_text.to_lowercase().contains("install")
            || stderr_text.to_lowercase().contains("path"),
        "must mention installation or PATH checking"
    );

    // Part 3: Next command line
    assert!(
        stderr_text.contains("Next command:"),
        "startup failure must include Next command line"
    );
    assert!(
        stderr_text.contains("Next command:\n  test -x '/nonexistent/weaverd'"),
        "Next command should help verify the configured daemon binary"
    );
}

/// Writes a health snapshot JSON file to the specified path.
#[cfg(unix)]
fn spawn_delayed_unix_listener(
    socket_path: std::path::PathBuf,
) -> thread::JoinHandle<Result<(), String>> {
    thread::spawn(move || -> Result<(), String> {
        thread::sleep(Duration::from_millis(100));
        let listener = UnixListener::bind(&socket_path)
            .map_err(|error| format!("bind unix socket: {error}"))?;
        listener
            .set_nonblocking(true)
            .map_err(|error| format!("set nonblocking: {error}"))?;
        let deadline = Instant::now()
            .checked_add(Duration::from_secs(5))
            .ok_or_else(|| String::from("listener deadline overflow"))?;

        loop {
            match listener.accept() {
                Ok((stream, _)) => {
                    respond_to_request(stream, &default_daemon_lines())
                        .map_err(|error| format!("respond to request: {error}"))?;
                    return Ok(());
                }
                Err(error)
                    if error.kind() == std::io::ErrorKind::WouldBlock
                        && Instant::now() < deadline =>
                {
                    thread::sleep(Duration::from_millis(25));
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    return Err(String::from(
                        "timed out waiting for CLI retry connection on Unix socket",
                    ));
                }
                Err(error) => return Err(format!("accept connection: {error}")),
            }
        }
    })
}

/// Pure predicate: does the auto-start attempt match the expected success
/// shape (exit 17, waiting message, no failure text, daemon stdout relayed)?
#[cfg(unix)]
fn auto_start_success_matches(exit: ExitCode, stderr_text: &str, stdout_text: &str) -> bool {
    exit == ExitCode::from(17)
        && stderr_text.contains("Waiting for daemon start...")
        && !stderr_text.contains("failed to spawn")
        && !stderr_text.contains("exited before")
        && stdout_text.contains("daemon says hello")
}

#[cfg(unix)]
fn assert_auto_start_success(exit: ExitCode, stderr_text: &str, stdout_text: &str) {
    assert!(
        auto_start_success_matches(exit, stderr_text, stdout_text),
        "auto-start did not match expected success shape; exit: {exit:?}, stderr: \
         {stderr_text:?}, stdout: {stdout_text:?}"
    );
}

/// Success path: daemon starts, becomes ready, and CLI proceeds with command.
///
/// This test exercises the complete auto-start success flow:
/// 1. Initial connection fails (Unix socket not yet bound)
/// 2. CLI spawns daemon binary (/bin/true exits immediately, simulating daemonization)
/// 3. Health snapshot indicates ready status (pre-written with recent timestamp)
/// 4. CLI retries connection to the now-listening socket
/// 5. Daemon responds with valid messages
#[cfg(unix)]
#[test]
fn auto_start_succeeds_and_proceeds() {
    let dir = TempDir::new().expect("tempdir");
    let socket_path = dir.path().join("daemon.sock");
    let socket_str = socket_path.to_string_lossy().into_owned();
    let config = Config {
        daemon_socket: SocketEndpoint::unix(socket_str),
        ..Config::default()
    };
    let health_path = RuntimePaths::from_config_readonly(&config)
        .expect("derive runtime paths")
        .health_path()
        .to_path_buf();

    // Pre-write health snapshot with ready status and recent timestamp.
    // The PID check is skipped when daemonized=true (child exits with 0).
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_secs();
    write_health_json(&health_path, "ready", 12345, timestamp).expect("write health snapshot");

    // Bind the socket on a short delay so the first connect fails and the retry
    // succeeds once auto-start wait handling completes. See
    // `spawn_delayed_unix_listener` for the timing rationale.
    let listener_handle = spawn_delayed_unix_listener(socket_path);

    let context = LifecycleContext {
        config: &config,
        config_arguments: &[],
        // /bin/true exits immediately with success, simulating daemonization.
        daemon_binary: Some(OsStr::new("/bin/true")),
    };
    let invocation = make_invocation();
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let mut stdin = Cursor::new(Vec::new());
    let mut io = IoStreams::new(
        &mut stdin,
        &mut stdout,
        &mut stderr,
        crate::HostFacts::non_interactive(),
    );

    let plan = RenderPlan {
        format: ResolvedOutputFormat::Json,
        localizer: &ortho_config::NoOpLocalizer,
        loader: &crate::OrthoConfigLoader,
        config_arguments: &[],
    };
    let exit = execute_daemon_command(invocation, context, &mut io, &plan).exit;

    listener_handle
        .join()
        .expect("listener thread")
        .expect("listener should accept connection");
    let stderr_text = decode_utf8(stderr, "stderr").expect("stderr utf8");
    let stdout_text = decode_utf8(stdout, "stdout").expect("stdout utf8");

    assert_auto_start_success(exit, &stderr_text, &stdout_text);
}

/// Timeout path: daemon spawns but never becomes ready within `AUTO_START_TIMEOUT`.
///
/// This test exercises the timeout scenario where the daemon binary runs but
/// fails to write a ready health snapshot before the 30-second timeout elapses.
/// Marked with `#[ignore]` because `AUTO_START_TIMEOUT` is 30 seconds.
#[cfg(unix)]
#[ignore = "takes 30 seconds due to AUTO_START_TIMEOUT"]
#[test]
fn auto_start_times_out_when_daemon_slow() {
    let dir = TempDir::new().expect("tempdir");
    let socket_path = dir.path().join("daemon.sock");
    let socket_str = socket_path.to_string_lossy().into_owned();

    // No health snapshot written - daemon "hangs" without becoming ready.
    let config = Config {
        daemon_socket: SocketEndpoint::unix(socket_str),
        ..Config::default()
    };
    let context = LifecycleContext {
        config: &config,
        config_arguments: &[],
        // /bin/cat blocks indefinitely waiting for stdin, simulating a slow daemon.
        daemon_binary: Some(OsStr::new("/bin/cat")),
    };
    let invocation = make_invocation();
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let mut stdin = Cursor::new(Vec::new());
    let mut io = IoStreams::new(
        &mut stdin,
        &mut stdout,
        &mut stderr,
        crate::HostFacts::non_interactive(),
    );

    let plan = RenderPlan {
        format: ResolvedOutputFormat::Json,
        localizer: &ortho_config::NoOpLocalizer,
        loader: &crate::OrthoConfigLoader,
        config_arguments: &[],
    };
    let exit = execute_daemon_command(invocation, context, &mut io, &plan).exit;

    let stderr_text = decode_utf8(stderr, "stderr").expect("stderr utf8");
    assert_eq!(exit, ExitCode::FAILURE);
    assert!(
        stderr_text.contains("Waiting for daemon start..."),
        "auto-start should write waiting message: {stderr_text:?}"
    );
    assert!(
        stderr_text.contains("timed out"),
        "expected timeout error in stderr: {stderr_text:?}"
    );
}
