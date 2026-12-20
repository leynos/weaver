//! `INV-JSON`: machine output is independent of presentation settings and
//! terminal facts.
//!
//! The matrix pairs every presentation-settings case with every stream
//! attachment in [`Context`], comparing the emitted bytes with the daemon
//! payload. The human-mode run over the same matrix proves the assertion is not
//! vacuous: those settings and facts do change human output.

use std::{collections::HashSet, io};

use rstest::rstest;

use super::{
    pty::Outcome,
    support::{Context, Fixture, RunOptions, run_command},
};

/// One presentation-settings case in the matrix.
#[derive(Clone, Copy)]
struct SettingsCase {
    /// Label used in assertion messages.
    name: &'static str,
    /// Extra command-line flags passed after the operation.
    arguments: &'static [&'static str],
    /// Extra environment entries for the child.
    environment: &'static [(&'static str, &'static str)],
}

/// Presentation settings cases paired with every context.
const SETTINGS: [SettingsCase; 6] = [
    SettingsCase {
        name: "defaults",
        arguments: &[],
        environment: &[],
    },
    SettingsCase {
        name: "plain flag",
        arguments: &["--plain"],
        environment: &[],
    },
    SettingsCase {
        name: "forced colour and width",
        arguments: &["--color", "always", "--width", "40"],
        environment: &[],
    },
    SettingsCase {
        name: "no colour and no pager",
        arguments: &["--color", "never", "--no-pager"],
        environment: &[],
    },
    SettingsCase {
        name: "environment settings",
        arguments: &[],
        environment: &[
            ("WEAVER_PLAIN", "true"),
            ("WEAVER_COLOR", "always"),
            ("WEAVER_WIDTH", "40"),
            ("WEAVER_NO_PAGER", "true"),
        ],
    },
    SettingsCase {
        name: "no colour environment and cat pager",
        arguments: &[],
        environment: &[("NO_COLOR", "1"), ("PAGER", "cat")],
    },
];

/// Every stream attachment covered as a host-facts case.
const CONTEXTS: [(Context, &str); 7] = [
    (Context::Terminal, "all terminal"),
    (Context::Piped, "all piped"),
    (Context::PipedStderr, "stdout terminal"),
    (Context::TerminalStderr, "stderr terminal"),
    (Context::PipedInput, "input piped"),
    (Context::PipedStdout, "stdout piped"),
    (Context::PipedError, "stderr piped"),
];

/// Reports whether standard output is attached to the PTY in `context`.
const fn stdout_is_terminal(context: Context) -> bool {
    matches!(
        context,
        Context::Terminal | Context::PipedStderr | Context::PipedInput | Context::PipedError
    )
}

/// Returns the bytes written to standard output for `context`.
fn stdout_bytes(outcome: &Outcome, context: Context) -> Vec<u8> {
    if stdout_is_terminal(context) {
        outcome.terminal.clone()
    } else {
        outcome.stdout.clone()
    }
}

/// Runs one matrix invocation with `output` and returns its stdout bytes.
fn run_case(
    settings: &SettingsCase,
    context: Context,
    output: &str,
) -> io::Result<(Fixture, Outcome)> {
    let fixture = Fixture::start()?;
    let outcome = run_command(
        &fixture,
        context,
        RunOptions {
            output,
            arguments: settings.arguments,
            environment: settings.environment,
            unset_environment: &[],
            rows: 30,
        },
    )?;
    Ok((fixture, outcome))
}

#[rstest]
fn machine_output_is_byte_invariant_across_settings_and_facts(
    #[values(0, 1, 2, 3, 4, 5)] settings_index: usize,
) -> Result<(), String> {
    let settings = SETTINGS
        .get(settings_index)
        .ok_or_else(|| format!("settings case index {settings_index} is out of bounds"))?;
    for (context, label) in CONTEXTS {
        let (fixture, outcome) = run_case(settings, context, "json")
            .map_err(|error| format!("{} / {label}: {error}", settings.name))?;
        if !outcome.status.success() {
            return Err(format!(
                "{} / {label}: weaver must succeed: {:?}",
                settings.name, outcome.status
            ));
        }
        if stdout_bytes(&outcome, context).as_slice() != fixture.payload.as_bytes() {
            return Err(format!(
                "{} / {label}: JSON stdout must forward the daemon payload unchanged",
                settings.name
            ));
        }
    }
    Ok(())
}

#[test]
fn human_mode_matrix_is_not_vacuous() -> Result<(), String> {
    let mut outputs = Vec::new();
    for settings in &SETTINGS {
        for (context, label) in CONTEXTS {
            let (fixture, outcome) = run_case(settings, context, "human")
                .map_err(|error| format!("{} / {label}: {error}", settings.name))?;
            if !outcome.status.success() {
                return Err(format!(
                    "{} / {label}: weaver must succeed: {:?}",
                    settings.name, outcome.status
                ));
            }
            let bytes = stdout_bytes(&outcome, context);
            let text = String::from_utf8_lossy(&bytes);
            let directory = fixture.directory().display().to_string();
            outputs.push(
                text.replace(&fixture.uri(), "<URI>")
                    .replace(&directory, "<DIR>"),
            );
        }
    }
    let distinct: HashSet<&str> = outputs.iter().map(String::as_str).collect();
    if distinct.len() <= 1 {
        return Err(format!(
            "human output must differ across settings and facts; observed only {distinct:?}"
        ));
    }
    Ok(())
}
