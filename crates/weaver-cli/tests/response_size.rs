//! Check bounded daemon records through the installed CLI entry point and TCP.
//!
//! A legacy peer can send an oversized record. The CLI must reject it without
//! publishing a prefix, while a record at the ceiling remains intact.

use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    thread,
    time::Duration,
};

use assert_cmd::cargo::cargo_bin_cmd;
use rstest::rstest;
use weaver_daemon_types::{DaemonMessage, JSONL_RESPONSE_MAX_LINE_BYTES};

#[rstest]
#[case(false)]
#[case(true)]
fn cli_checks_complete_response_size(#[case] oversized: bool) {
    let overhead = serde_json::to_vec(&DaemonMessage::stdout(""))
        .expect("envelope")
        .len()
        + 1;
    let payload = "x".repeat(JSONL_RESPONSE_MAX_LINE_BYTES - overhead + usize::from(oversized));
    let mut record = serde_json::to_vec(&DaemonMessage::stdout(&payload)).expect("record");
    record.push(b'\n');
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("listener");
    let address = listener.local_addr().expect("address");
    let peer = thread::spawn(move || {
        let mut socket = accept_peer(&listener);
        socket
            .set_read_timeout(Some(Duration::from_secs(30)))
            .expect("read deadline");
        socket
            .set_write_timeout(Some(Duration::from_secs(30)))
            .expect("write deadline");
        let mut request = Vec::new();
        BufReader::new(&mut socket)
            .read_until(b'\n', &mut request)
            .expect("request");
        // A rejecting CLI may close before the final bytes reach its socket.
        let _result = socket.write_all(&record);
        if !oversized {
            socket
                .write_all(b"{\"kind\":\"exit\",\"status\":0}\n")
                .expect("exit");
        }
    });
    let home = tempfile::tempdir().expect("home");
    let output = cargo_bin_cmd!("weaver")
        .env_clear()
        .env("HOME", home.path())
        .args([
            "--daemon-socket",
            &format!("tcp://{address}"),
            "observe",
            "get-definition",
        ])
        .timeout(Duration::from_secs(30))
        .output()
        .expect("CLI");
    peer.join().expect("peer");
    if oversized {
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("failed to read response from daemon")
        );
    } else {
        assert!(output.status.success());
        assert_eq!(output.stdout, payload.as_bytes());
    }
}

/// Bound peer startup so a CLI failure before connection cannot hang the suite.
#[cfg(test)]
fn accept_peer(listener: &TcpListener) -> std::net::TcpStream {
    listener
        .set_nonblocking(true)
        .expect("nonblocking listener");
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    loop {
        match listener.accept() {
            Ok((socket, _)) => break socket,
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                assert!(std::time::Instant::now() < deadline, "CLI did not connect");
                thread::sleep(Duration::from_millis(10));
            }
            Err(error) => panic!("accept CLI: {error}"),
        }
    }
}
