//! Unit tests for Weaver CLI core functionality.
//!
//! Exercises command serialisation, daemon message parsing, configuration
//! loading, and socket connection establishment (TCP and Unix domain sockets).

use std::{
    cell::RefCell,
    ffi::OsString,
    io::{self, Cursor},
    net::TcpListener,
    process::ExitCode,
    thread,
};

use anyhow::{Result, ensure};
use clap::Parser;
use rstest::rstest;
use weaver_config::{Config, SocketEndpoint};

#[cfg(unix)]
use super::support::accept_unix_connection;
use super::support::{accept_tcp_connection, decode_utf8, default_daemon_lines, read_fixture};
use crate::{
    AppError,
    Cli,
    CliCommand,
    CommandDescriptor,
    CommandInvocation,
    CommandRequest,
    ConfigLoader,
    DaemonAction,
    EMPTY_LINE_LIMIT,
    IoStreams,
    OutputContext,
    OutputFormat,
    OutputMode,
    OutputSettings,
    build_request,
    cli::HumanRenderArgs,
    connect,
    exit_code_from_status,
    is_daemon_not_running,
    read_daemon_messages,
    run_with_loader,
};

#[test]
fn serialises_command_request_matches_golden() {
    let invocation = CommandInvocation {
        domain: String::from("observe"),
        operation: String::from("get-definition"),
        arguments: vec![String::from("--symbol"), String::from("main")],
        render: HumanRenderArgs::default(),
    };
    let request = CommandRequest::from(invocation);
    let mut buffer: Vec<u8> = Vec::new();
    request
        .write_jsonl(&mut buffer)
        .expect("serialises request");
    let actual = decode_utf8(buffer, "request").expect("decode request to utf8");
    let expected =
        read_fixture("request_observe_get_definition.jsonl").expect("load golden request");
    assert_eq!(actual, expected);
}

#[test]
fn serialises_apply_patch_request_with_patch_payload() {
    let invocation = CommandInvocation {
        domain: String::from("act"),
        operation: String::from("apply-patch"),
        arguments: Vec::new(),
        render: HumanRenderArgs::default(),
    };
    let patch = concat!(
        "diff --git a/src/main.rs b/src/main.rs\n",
        "<<<<<<< SEARCH\n",
        "fn main() {\n",
        "    println!(\"Old Message\");\n",
        "}\n",
        "=======\n",
        "fn main() {\n",
        "    println!(\"New Message\");\n",
        "}\n",
        ">>>>>>> REPLACE\n",
    );
    let request = CommandRequest::with_patch(invocation, patch.to_owned());
    let mut buffer: Vec<u8> = Vec::new();
    request
        .write_jsonl(&mut buffer)
        .expect("serialises request");
    let actual = decode_utf8(buffer, "request").expect("decode request to utf8");
    let expected = read_fixture("request_act_apply_patch.jsonl").expect("load golden request");
    assert_eq!(actual, expected);
}

#[test]
fn build_request_rejects_missing_patch_input() {
    let invocation = CommandInvocation {
        domain: String::from("act"),
        operation: String::from("apply-patch"),
        arguments: Vec::new(),
        render: HumanRenderArgs::default(),
    };
    let mut stdin = Cursor::new(Vec::new());
    let error = build_request(invocation, &mut stdin).expect_err("missing patch should fail");
    assert!(matches!(error, AppError::MissingPatchInput));
}

#[rstest]
#[case(None, Some(String::from("op")), "MissingDomain", "requires domain")]
#[case(
    Some(String::from("   ")),
    Some(String::from("op")),
    "MissingDomain",
    "rejects blank domain"
)]
#[case(
    Some(String::from("observe")),
    None,
    "MissingOperation",
    "requires operation"
)]
#[case(
    Some(String::from("observe")),
    Some(String::from("   ")),
    "MissingOperation",
    "rejects blank operation"
)]
fn command_invocation_validation(
    #[case] domain: Option<String>,
    #[case] operation: Option<String>,
    #[case] expected_error: &str,
    #[case] description: &str,
) {
    let cli = Cli {
        capabilities: false,
        output: OutputFormat::Auto,
        command: None,
        domain,
        operation,
        arguments: Vec::new(),
    };

    let error = CommandInvocation::try_from(cli).expect_err("validation must fail");

    match expected_error {
        "MissingDomain" => assert!(matches!(error, AppError::MissingDomain), "{description}"),
        "MissingOperation" => {
            assert!(matches!(error, AppError::MissingOperation), "{description}");
        }
        other => panic!("unexpected expected_error marker: {other}"),
    }
}

#[test]
fn cli_parses_daemon_subcommand() {
    let cli = Cli::try_parse_from(["weaver", "daemon", "status"]).expect("parse daemon");
    match cli.command {
        Some(CliCommand::Daemon {
            action: DaemonAction::Status,
        }) => {}
        other => panic!("expected daemon status command, got {other:?}"),
    }
}

#[rstest]
#[case(0, ExitCode::SUCCESS)]
#[case(17, ExitCode::from(17))]
#[case(255, ExitCode::from(255))]
fn exit_code_from_status_within_range(#[case] status: i32, #[case] expected: ExitCode) {
    assert_eq!(exit_code_from_status(status), expected);
}

#[test]
fn exit_code_from_status_out_of_range_defaults_to_failure() {
    assert_eq!(exit_code_from_status(300), ExitCode::FAILURE);
}

fn test_read_daemon_messages(input: Vec<u8>) -> (Result<i32, AppError>, Vec<u8>, Vec<u8>) {
    let mut cursor = Cursor::new(input);
    let mut stdin = Cursor::new(Vec::new());
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let mut io = IoStreams::new(
        &mut stdin,
        &mut stdout,
        &mut stderr,
        crate::HostFacts::non_interactive(),
    );
    let context = OutputContext::new("observe", "get-definition", Vec::new());
    let result = read_daemon_messages(
        &mut cursor,
        &mut io,
        OutputSettings {
            mode: OutputMode::Json,
            context: &context,
        },
    );
    (result, stdout, stderr)
}

#[test]
fn read_daemon_messages_errors_without_exit() {
    let input = b"{\"kind\":\"stream\",\"stream\":\"stdout\",\"data\":\"hi\"}\n".to_vec();
    let (error, stdout, _stderr) = test_read_daemon_messages(input);
    let missing_exit = error.expect_err("expected missing-exit error");
    assert!(matches!(missing_exit, AppError::MissingExit));
    let stdout_text = decode_utf8(stdout, "stdout").expect("decode stdout");
    assert_eq!(stdout_text, "hi");
}

#[test]
fn read_daemon_messages_warns_after_empty_lines() {
    let mut payload = Vec::new();
    for _ in 0..EMPTY_LINE_LIMIT {
        payload.extend_from_slice(b"\n");
    }
    let (error, _stdout, stderr) = test_read_daemon_messages(payload);
    let missing_exit = error.expect_err("expected missing-exit error");
    assert!(matches!(missing_exit, AppError::MissingExit));
    let warning = decode_utf8(stderr, "stderr").expect("decode stderr");
    assert!(warning.contains("Warning: received"));
}

#[test]
fn read_daemon_messages_fails_on_malformed_json() {
    let (error, _stdout, _stderr) = test_read_daemon_messages(Vec::from("this is not json\n"));
    let parse_error = error.expect_err("expected parse-message error");
    assert!(matches!(parse_error, AppError::ParseMessage(_)));
}

#[test]
fn run_with_loader_filters_configuration_arguments() {
    struct RecordingLoader {
        recorded: RefCell<Vec<OsString>>,
    }

    impl RecordingLoader {
        fn new() -> Self {
            Self {
                recorded: RefCell::new(Vec::new()),
            }
        }
    }

    impl ConfigLoader for RecordingLoader {
        fn load(&self, args: &[OsString]) -> Result<Config, AppError> {
            self.recorded.borrow_mut().extend(args.iter().cloned());
            Err(AppError::MissingDomain)
        }
    }

    let loader = RecordingLoader::new();
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let mut stdin = Cursor::new(Vec::new());
    let mut io = IoStreams::new(
        &mut stdin,
        &mut stdout,
        &mut stderr,
        crate::HostFacts::non_interactive(),
    );
    let exit = run_with_loader(
        vec![
            OsString::from("weaver"),
            OsString::from("--config-path"),
            OsString::from("custom.toml"),
            OsString::from("--log-filter"),
            OsString::from("debug"),
            OsString::from("observe"),
            OsString::from("get-definition"),
            OsString::from("--"),
            OsString::from("--extra"),
        ],
        &mut io,
        &loader,
    );

    assert_eq!(exit, ExitCode::FAILURE);
    let recorded: Vec<String> = loader
        .recorded
        .borrow()
        .iter()
        .map(|value| value.to_string_lossy().into_owned())
        .collect();

    assert_eq!(
        recorded,
        vec![
            String::from("weaver"),
            String::from("--config-path"),
            String::from("custom.toml"),
            String::from("--log-filter"),
            String::from("debug"),
        ]
    );

    assert_ne!(stderr, Vec::<u8>::new());
    assert_eq!(stdout, Vec::<u8>::new());
}

fn test_daemon_connection<F>(setup_listener: F) -> Result<()>
where
    F: FnOnce() -> (SocketEndpoint, thread::JoinHandle<Result<()>>),
{
    let (endpoint, handle) = setup_listener();

    let mut connection = connect(&endpoint)?;
    let request = CommandRequest {
        command: CommandDescriptor {
            domain: "observe".into(),
            operation: "noop".into(),
        },
        arguments: Vec::new(),
        patch: None,
    };
    request.write_jsonl(&mut connection)?;

    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let mut stdin = Cursor::new(Vec::new());
    let mut io = IoStreams::new(
        &mut stdin,
        &mut stdout,
        &mut stderr,
        crate::HostFacts::non_interactive(),
    );
    let context = OutputContext::new("observe", "noop", Vec::new());
    let status = read_daemon_messages(
        &mut connection,
        &mut io,
        OutputSettings {
            mode: OutputMode::Json,
            context: &context,
        },
    )?;
    ensure!(status == 17, "daemon exit status was {status}, expected 17");

    handle
        .join()
        .map_err(|_| anyhow::anyhow!("listener thread panicked"))??;
    Ok(())
}
#[test]
fn connect_successfully_establishes_tcp_connection() {
    test_daemon_connection(|| {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind listener");
        let port = listener.local_addr().expect("listener local addr").port();

        let handle =
            thread::spawn(move || accept_tcp_connection(&listener, &default_daemon_lines()));

        (SocketEndpoint::tcp("127.0.0.1", port), handle)
    })
    .expect("TCP daemon connection must complete");
}
#[cfg(unix)]
#[test]
fn connect_supports_unix_sockets() {
    use std::os::unix::net::UnixListener;

    let dir = tempfile::tempdir().expect("tempdir");
    let socket_path = dir.path().join("daemon.sock");
    let socket_path_for_listener = socket_path.clone();
    let socket_display = socket_path
        .to_str()
        .expect("socket path is utf8")
        .to_owned();

    test_daemon_connection(move || {
        let listener = UnixListener::bind(&socket_path_for_listener).expect("bind unix socket");

        let handle =
            thread::spawn(move || accept_unix_connection(&listener, &default_daemon_lines()));

        (SocketEndpoint::unix(socket_display), handle)
    })
    .expect("Unix daemon connection must complete");
}
#[rstest]
#[case(io::ErrorKind::ConnectionRefused, true, "connection refused")]
#[case(io::ErrorKind::NotFound, true, "socket not found")]
#[case(io::ErrorKind::AddrNotAvailable, true, "address unavailable")]
#[case(io::ErrorKind::PermissionDenied, false, "permission denied")]
#[case(io::ErrorKind::TimedOut, false, "timed out")]
fn is_daemon_not_running_classifies_errors(
    #[case] kind: io::ErrorKind,
    #[case] expected: bool,
    #[case] description: &str,
) {
    let error = AppError::Connect {
        endpoint: String::from("test:1234"),
        source: io::Error::new(kind, "test error"),
    };
    assert_eq!(is_daemon_not_running(&error), expected, "{description}");
}
#[test]
fn is_daemon_not_running_rejects_non_connect_errors() {
    assert!(!is_daemon_not_running(&AppError::MissingDomain));
    assert!(!is_daemon_not_running(&AppError::MissingOperation));
    assert!(!is_daemon_not_running(&AppError::MissingExit));
    assert!(!is_daemon_not_running(&AppError::BareInvocation));
    assert!(!is_daemon_not_running(&AppError::PreflightGuidance));
    let ser_err = AppError::SerialiseRequest(serde_json::from_str::<()>("bad").expect_err("bad"));
    assert!(!is_daemon_not_running(&ser_err));
}
mod actionable_guidance;
mod after_help;
mod auto_start;
mod bare_invocation;
mod command_surface;
mod discoverability;
mod help_output;
mod help_surface;
mod missing_operation_guidance;
mod version_output;
