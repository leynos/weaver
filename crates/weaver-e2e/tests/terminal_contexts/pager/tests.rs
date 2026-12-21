//! Pager end-to-end tests for Table 5 and the D6 outcome cases.

use std::{
    io,
    time::{Duration, Instant},
};

use cap_std::{ambient_authority, fs::Dir};
use rustix::termios::LocalModes;

use super::{
    COPY_FILE,
    COPY_PROBE,
    DOCUMENT_MARKER,
    FAILED_FLAG,
    INTERRUPT_PROBE,
    MARKER_FILE,
    NOT_STARTED_NOTICE,
    ProbeEnv,
    ProbeOptions,
    READY_FILE,
    ROWS,
    marker_probe,
    run_probe,
};
use crate::{
    pty::Outcome,
    support::{Context, Fixture, RUN_TIMEOUT, RunOptions, spawn_command},
};

/// Asserts that no pager ran and the document was written directly.
fn assert_no_paging(outcome: &Outcome, marker_exists: bool, label: &str) {
    assert!(
        outcome.status.success(),
        "{label}: weaver must succeed: {:?}",
        outcome.status
    );
    assert!(!marker_exists, "{label}: the pager must not run");
    let terminal = outcome.terminal_text();
    assert!(
        terminal.contains(DOCUMENT_MARKER),
        "{label}: the document must be written directly: {terminal:?}"
    );
}

/// Polls until `name` exists beneath the fixture directory.
fn wait_for_file(fixture: &Fixture, name: &str) -> io::Result<()> {
    let directory = Dir::open_ambient_dir(fixture.directory(), ambient_authority())?;
    let deadline = Instant::now() + RUN_TIMEOUT;
    while !directory.try_exists(name)? {
        if Instant::now() >= deadline {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                format!("timed out waiting for {name}"),
            ));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}

#[test]
fn paging_runs_with_three_terminals() {
    let fixture = Fixture::start_long().expect("start fixture");
    fixture
        .write_executable("pager.sh", COPY_PROBE)
        .expect("write probe");
    let options = ProbeOptions {
        environment: &[("TERM", "xterm")],
        ..ProbeOptions::default()
    };
    let outcome = run_probe(&fixture, "pager.sh", Context::Terminal, options).expect("run probe");
    assert!(
        outcome.status.success(),
        "weaver must succeed: {:?}",
        outcome.status
    );
    assert_eq!(
        fixture.read_file(MARKER_FILE).expect("read marker"),
        "ran",
        "the pager program ran"
    );
    assert!(
        fixture
            .read_file(COPY_FILE)
            .expect("read copy")
            .contains(DOCUMENT_MARKER),
        "the pager must receive the rendered document"
    );
}

#[test]
fn each_piped_stream_disables_paging() {
    let cases = [
        (Context::PipedInput, "stdin"),
        (Context::PipedStdout, "stdout"),
        (Context::PipedError, "stderr"),
    ];
    for (context, label) in cases {
        let fixture = Fixture::start_long().expect("start fixture");
        fixture
            .write_executable("pager.sh", COPY_PROBE)
            .expect("write probe");
        let outcome =
            run_probe(&fixture, "pager.sh", context, ProbeOptions::default()).expect("run probe");
        assert!(
            outcome.status.success(),
            "{label} piped: weaver must succeed: {:?}",
            outcome.status
        );
        let marker_exists = fixture.try_exists(MARKER_FILE).expect("check pager marker");
        assert!(!marker_exists, "{label} piped: the pager must not run");
        let direct = match context {
            Context::PipedStdout => outcome.stdout_text(),
            _ => outcome.terminal_text(),
        };
        assert!(
            direct.contains(DOCUMENT_MARKER),
            "{label} piped: the document must be written directly: {direct:?}"
        );
    }
}

#[test]
fn no_pager_and_plain_disable_paging() {
    for flag in ["--no-pager", "--plain"] {
        let fixture = Fixture::start_long().expect("start fixture");
        fixture
            .write_executable("pager.sh", COPY_PROBE)
            .expect("write probe");
        let options = ProbeOptions {
            arguments: &[flag],
            ..ProbeOptions::default()
        };
        let outcome =
            run_probe(&fixture, "pager.sh", Context::Terminal, options).expect("run probe");
        let marker_exists = fixture.try_exists(MARKER_FILE).expect("check pager marker");
        assert_no_paging(&outcome, marker_exists, flag);
    }
}

#[test]
fn the_pager_command_comes_only_from_the_environment() {
    let fixture = Fixture::start_long().expect("start fixture");
    let path_a = fixture
        .write_executable("pager-a.sh", &marker_probe("A"))
        .expect("write pager A");
    fixture
        .write_executable("pager-b.sh", &marker_probe("B"))
        .expect("write pager B");
    let config = format!("pager = \"{}\"\n", path_a.display());
    fixture
        .write_file("xdg-config/weaver/config.toml", &config)
        .expect("write config");
    let outcome = run_probe(
        &fixture,
        "pager-b.sh",
        Context::Terminal,
        ProbeOptions::default(),
    )
    .expect("run probe");
    assert!(
        outcome.status.success(),
        "weaver must succeed: {:?}",
        outcome.status
    );
    assert_eq!(
        fixture.read_file(MARKER_FILE).expect("read marker"),
        "B",
        "PAGER from the environment must run and the file pager must not"
    );
}

#[test]
fn unusable_term_or_zero_rows_disables_paging() {
    let cases: [(&str, ProbeOptions<'_>); 3] = [
        (
            "unset TERM",
            ProbeOptions {
                unset_environment: &["TERM"],
                ..ProbeOptions::default()
            },
        ),
        (
            "dumb TERM",
            ProbeOptions {
                environment: &[("TERM", "dumb")],
                ..ProbeOptions::default()
            },
        ),
        (
            "zero rows",
            ProbeOptions {
                rows: 0,
                ..ProbeOptions::default()
            },
        ),
    ];
    for (label, options) in cases {
        let fixture = Fixture::start_long().expect("start fixture");
        fixture
            .write_executable("pager.sh", COPY_PROBE)
            .expect("write probe");
        let outcome =
            run_probe(&fixture, "pager.sh", Context::Terminal, options).expect("run probe");
        let marker_exists = fixture.try_exists(MARKER_FILE).expect("check pager marker");
        assert_no_paging(&outcome, marker_exists, label);
    }
}

#[test]
fn interrupt_is_survivable_and_restores_the_terminal() {
    let fixture = Fixture::start_long().expect("start fixture");
    fixture
        .write_executable("interrupt.sh", INTERRUPT_PROBE)
        .expect("write probe");
    let probe_env = ProbeEnv::new(&fixture, "interrupt.sh");
    let environment = probe_env.pairs(&[]);
    let options = RunOptions {
        output: "human",
        arguments: &[],
        environment: &environment,
        unset_environment: &[],
        rows: ROWS,
    };
    let mut session = spawn_command(&fixture, Context::Terminal, options).expect("spawn weaver");
    wait_for_file(&fixture, READY_FILE).expect("probe must announce readiness");
    let during = session
        .current_local_modes()
        .expect("query terminal modes")
        .expect("the terminal disappeared");
    assert!(
        !during.contains(LocalModes::ICANON),
        "the probe must disable canonical mode: {during:?}"
    );
    assert!(
        !during.contains(LocalModes::ECHO),
        "the probe must disable echo: {during:?}"
    );
    session.send_input(&[0x03]).expect("send interrupt");
    let outcome = session.wait(RUN_TIMEOUT).expect("wait for weaver");
    assert!(!outcome.timed_out, "weaver must survive the interrupt");
    assert!(
        outcome.status.success(),
        "weaver must still succeed: {:?}",
        outcome.status
    );
    assert_eq!(
        fixture.read_file(MARKER_FILE).expect("read marker"),
        "interrupted",
        "the probe handled the interrupt"
    );
    let initial = session
        .initial_local_modes()
        .expect("initial terminal modes were recorded");
    let after = session
        .current_local_modes()
        .expect("query terminal modes")
        .expect("the terminal disappeared");
    assert_eq!(
        after, initial,
        "terminal settings must match those recorded beforehand"
    );
    let terminal = outcome.terminal_text();
    assert!(
        !terminal.contains(NOT_STARTED_NOTICE) && !terminal.contains(FAILED_FLAG),
        "an interrupted pager is delivered without a notice: {terminal:?}"
    );
}
