//! Exercise JSONL admission through the real CLI and a TCP peer.
//!
//! The peer records bytes before answering, so refusal must leave the socket
//! empty while admitted boundary records retain their terminating LF.

use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    sync::mpsc,
    thread,
    time::Duration,
};

use assert_cmd::cargo::cargo_bin_cmd;
use rstest::rstest;
use weaver_daemon_types::JSONL_REQUEST_MAX_LINE_BYTES;

#[rstest]
#[case(-1)]
#[case(0)]
#[case(1)]
fn cli_admits_complete_records_before_writing(#[case] offset: isize) {
    let size = JSONL_REQUEST_MAX_LINE_BYTES
        .checked_add_signed(offset)
        .expect("boundary size");
    let prefix =
        br#"{"command":{"domain":"act","operation":"apply-patch"},"arguments":[],"patch":""#;
    let suffix = b"\"}\n";
    let patch = "a".repeat(size - prefix.len() - suffix.len());
    let expected = [prefix.as_slice(), patch.as_bytes(), suffix].concat();
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind peer");
    let endpoint = format!("tcp://{}", listener.local_addr().expect("peer address"));
    listener
        .set_nonblocking(true)
        .expect("poll peer until CLI exits");
    let (finished, completion) = mpsc::channel();
    let peer = thread::spawn(move || receive_request(listener, completion));
    let home = tempfile::tempdir().expect("isolated CLI home");
    let mut command = cargo_bin_cmd!("weaver");
    command
        .env_clear()
        .env("HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path())
        .args(["--daemon-socket", &endpoint, "act", "apply-patch"])
        .write_stdin(patch)
        .timeout(Duration::from_secs(30));
    let output = command.output().expect("run CLI");
    finished.send(()).ok();
    let actual = peer.join().expect("join peer");
    if offset > 0 {
        assert!(!output.status.success(), "oversized request must fail");
        assert!(actual.is_empty(), "refused request must publish no bytes");
        let diagnostic = format!(
            "command request is {size} bytes, exceeding the {} byte JSONL request limit",
            JSONL_REQUEST_MAX_LINE_BYTES
        );
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(&diagnostic),
            "exact wire length must appear on stderr"
        );
    } else {
        assert!(
            output.status.success(),
            "CLI stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            actual == expected,
            "peer must receive the complete admitted record"
        );
    }
}

/// Record one CLI connection, or finish once the CLI exits without connecting.
///
/// This helper belongs only to the request-size integration cases. Polling the
/// completion channel bounds accept without assuming when the CLI must connect.
fn receive_request(listener: TcpListener, completion: mpsc::Receiver<()>) -> Vec<u8> {
    let mut socket = loop {
        match listener.accept() {
            Ok((socket, _)) => break socket,
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                match completion.recv_timeout(Duration::from_millis(10)) {
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    _ => return Vec::new(),
                }
            }
            Err(error) => panic!("accept CLI: {error}"),
        }
    };
    socket.set_nonblocking(false).expect("read connected peer");
    socket
        .set_read_timeout(Some(Duration::from_secs(30)))
        .expect("bound peer read");
    let mut record = Vec::new();
    BufReader::new(&mut socket)
        .read_until(b'\n', &mut record)
        .expect("read CLI record");
    if !record.is_empty() {
        socket
            .write_all(b"{\"kind\":\"exit\",\"status\":0}\n")
            .expect("answer CLI");
    }
    record
}
