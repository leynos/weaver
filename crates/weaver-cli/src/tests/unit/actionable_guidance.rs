//! Unit tests for actionable guidance formatting and startup recovery hints.

use std::{ffi::OsStr, io, path::Path};

use anyhow::{Result, ensure};
use ortho_config::NoOpLocalizer;
use rstest::rstest;
use weaver_config::{Config, SocketEndpoint};

use crate::{
    actionable_guidance::{
        ActionableGuidance,
        has_configured_binary_path,
        write_actionable_guidance,
        write_bare_invocation_guidance,
        write_startup_guidance,
    },
    lifecycle::LifecycleError,
};

/// Asserts that `output` contains the three-part error template in the
/// correct order: `error_text`, then `alternatives_text`, then
/// `"Next command:"` followed by `next_command_text`.
#[track_caller]
fn assert_three_part_output(
    output: &str,
    error_text: &str,
    alternatives_text: &str,
    next_command_text: &str,
) -> Result<()> {
    let Some(error_pos) = output.find(error_text) else {
        anyhow::bail!("error text should be present: {error_text:?}\noutput:\n{output}");
    };
    let Some(alt_pos) = output.find(alternatives_text) else {
        anyhow::bail!(
            "alternatives text should be present: {alternatives_text:?}\noutput:\n{output}"
        );
    };
    let Some(next_pos) = output.find("Next command:") else {
        anyhow::bail!("next command header should be present\noutput:\n{output}");
    };
    ensure!(
        output.contains(next_command_text),
        "next-command text not found: {next_command_text:?}\noutput:\n{output}"
    );
    ensure!(
        error_pos < alt_pos,
        "error line must precede alternatives block\noutput:\n{output}"
    );
    ensure!(
        alt_pos < next_pos,
        "alternatives block must precede Next command\noutput:\n{output}"
    );
    Ok(())
}

struct StartupGuidanceExpectation {
    problem: &'static str,
    alternatives: &'static str,
    advice: &'static str,
    socket_hint: Option<&'static str>,
}

fn assert_startup_guidance_template(
    error: &LifecycleError,
    expected: &StartupGuidanceExpectation,
) -> Result<()> {
    let mut buf = Vec::new();
    write_startup_guidance(&mut buf, error, None)?;
    let output = String::from_utf8(buf)?;
    let expected_socket_hint = expected.socket_hint.map_or_else(
        || {
            if cfg!(unix) {
                String::from(concat!(
                    "  - Check whether the daemon is listening on ",
                    "$XDG_RUNTIME_DIR/weaver/weaverd.sock",
                ))
            } else {
                String::from("  - Check whether the daemon is listening on 127.0.0.1:9779")
            }
        },
        ToOwned::to_owned,
    );
    let expected_next_command = if cfg!(unix) {
        "WEAVER_FOREGROUND=1 weaver daemon start"
    } else {
        "weaver daemon start"
    };

    ensure!(
        output.contains(&format!("error: {}", expected.problem)),
        "expected problem not found in output:\n{output}"
    );
    ensure!(
        output.contains("Next command:"),
        "`Next command:` not found in output:\n{output}"
    );
    ensure!(
        output.contains(expected.alternatives),
        "expected alternatives text '{}' not found in output:\n{output}",
        expected.alternatives
    );
    ensure!(
        output.contains(expected.advice),
        "expected startup advice '{}' not found in output:\n{output}",
        expected.advice
    );
    ensure!(
        output.contains(&expected_socket_hint),
        "expected socket hint '{expected_socket_hint}' not found in output:\n{output}"
    );
    ensure!(
        output.contains(expected_next_command),
        "expected next command '{expected_next_command}' not found in output:\n{output}"
    );
    Ok(())
}

#[test]
fn write_actionable_guidance_produces_three_part_template() {
    let guidance = ActionableGuidance::new(
        "unknown domain 'foo'",
        vec!["Valid domains: observe, act, verify".to_owned()],
        "weaver --help",
    );

    let mut buf = Vec::new();
    write_actionable_guidance(&mut buf, &guidance).expect("write");
    let output = String::from_utf8(buf).expect("utf8");

    assert_three_part_output(
        &output,
        "error: unknown domain 'foo'",
        "Valid domains: observe, act, verify",
        "  weaver --help",
    )
    .expect("actionable guidance must follow the three-part template");
}

#[test]
fn write_bare_invocation_guidance_includes_all_domains() {
    let mut buf = Vec::new();
    write_bare_invocation_guidance(&mut buf, &NoOpLocalizer).expect("write");
    let output = String::from_utf8(buf).expect("utf8");

    for domain in ["observe", "act", "verify"] {
        assert!(
            output.contains(domain),
            "missing domain {domain:?}\noutput:\n{output}"
        );
    }
    assert_three_part_output(&output, "error:", "Usage:", "weaver --help")
        .expect("bare invocation guidance must follow the three-part template");
}

#[rstest]
#[case::configured(Some("/tmp/run"))]
#[case::unavailable(None)]
fn launch_daemon_guidance_uses_configured_binary_name(#[case] directory: Option<&str>) {
    let error = LifecycleError::LaunchDaemon {
        binary: "/tmp/tools/custom-weaverd".into(),
        source: io::Error::new(io::ErrorKind::NotFound, "missing"),
    };
    let mut buf = Vec::new();
    write_startup_guidance(&mut buf, &error, directory.map(Path::new)).expect("write");
    let output = String::from_utf8(buf).expect("utf8");
    let expected_next_command = if cfg!(unix) {
        "test -x '/tmp/tools/custom-weaverd'"
    } else if cfg!(windows) {
        "Test-Path '/tmp/tools/custom-weaverd'"
    } else {
        "Ensure '/tmp/tools/custom-weaverd' is installed and runnable"
    };

    assert_three_part_output(
        &output,
        "error: failed to spawn daemon binary '/tmp/tools/custom-weaverd'",
        "Verify custom-weaverd exists and is executable",
        expected_next_command,
    )
    .expect("launch guidance must follow the three-part template");
    let hint = output
        .lines()
        .find_map(|line| line.strip_prefix("  - Inspect runtime artefacts under "));
    assert_eq!(hint, directory, "unexpected runtime hint in {output}");
}

#[rstest]
#[case(
    LifecycleError::StartupFailed {
        exit_status: Some(17),
        health_path: "/tmp/test/runtime/weaverd-custom.health".into(),
    },
    StartupGuidanceExpectation {
        problem: "daemon exited before reporting ready (status: Some(17))",
        alternatives: "The daemon started but failed to become ready.",
        advice: "  - Check the daemon logs for errors",
        socket_hint: Some("  - Check health snapshot at /tmp/test/runtime/weaverd-custom.health"),
    }
)]
#[case(
    LifecycleError::StartupTimeout {
        health_path: "/tmp/test/weaverd.health".into(),
        timeout: std::time::Duration::from_secs(5),
    },
    StartupGuidanceExpectation {
        problem: "timed out waiting for daemon to become ready",
        alternatives: "The daemon did not report ready within the timeout period.",
        advice: "  - Check if the daemon is stuck or slow to start",
        socket_hint: Some("  - Check health snapshot at /tmp/test/weaverd.health"),
    }
)]
#[case(
    LifecycleError::StartupAborted {
        path: "/tmp/test/weaverd.health".into(),
    },
    StartupGuidanceExpectation {
        problem: "daemon reported 'stopping' before reaching ready",
        alternatives: "The daemon started but shut down before becoming ready.",
        advice: "  - Check the health snapshot for shutdown reason",
        socket_hint: Some("  - Check health snapshot at /tmp/test/weaverd.health"),
    }
)]
fn startup_guidance_surfaces_problem_and_next_command(
    #[case] error: LifecycleError,
    #[case] expected: StartupGuidanceExpectation,
) {
    assert_startup_guidance_template(&error, &expected)
        .expect("startup guidance must follow the expected template");
}

#[test]
fn fallback_guidance_strips_existing_error_prefix() {
    let error = LifecycleError::Io(io::Error::other("error: unit-test fallback"));

    let mut buf = Vec::new();
    write_startup_guidance(&mut buf, &error, None).expect("write");
    let output = String::from_utf8(buf).expect("utf8");

    assert!(
        !output.contains("error: error:"),
        "double error prefix must not appear\noutput:\n{output}"
    );
    assert_three_part_output(
        &output,
        "error: failed to write lifecycle output: error: unit-test fallback",
        "See error details above.",
        "weaver daemon status",
    )
    .expect("fallback guidance must follow the three-part template");
}

#[test]
fn bare_binary_name_is_not_treated_as_configured_path() {
    assert!(!has_configured_binary_path(OsStr::new("weaverd")));
    assert!(has_configured_binary_path(OsStr::new("./weaverd")));
}

#[test]
fn caller_reports_runtime_derivation_failure_alongside_launch_guidance() {
    let error = LifecycleError::LaunchDaemon {
        binary: "custom-weaverd".into(),
        source: io::Error::new(io::ErrorKind::NotFound, "missing"),
    };
    let config = Config {
        daemon_socket: SocketEndpoint::unix("daemon.sock"),
        ..Config::default()
    };
    let mut buffer = Vec::new();
    crate::report_startup_failure(&mut buffer, &error, &config).expect("render both diagnostics");
    let text = String::from_utf8(buffer).expect("UTF-8 diagnostics");
    assert!(text.contains("failed to spawn daemon binary"));
    assert!(text.contains("could not derive daemon runtime directory"));
    assert!(!text.contains("Inspect runtime artefacts under"));
}
