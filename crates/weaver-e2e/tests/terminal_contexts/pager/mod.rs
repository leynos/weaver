//! Pager rows of Table 5 and the D6 outcome cases.
//!
//! Each presence claim runs a probe script through `PAGER` in a real
//! pseudo-terminal; each absence claim repeats the long document with one
//! paging precondition removed. The probe records that it ran and copies its
//! input, so a test can prove the pager was the only sink.

use std::io;

use super::{
    pty::Outcome,
    support::{Context, Fixture, RunOptions, run_command},
};

/// Terminal height used by the paging table.
const ROWS: u16 = 24;
/// A tooltip rendered from the long fixture beyond its terminal height.
const DOCUMENT_MARKER: &str = "VALUE_4";
/// English prefix of the fallback notice.
const NOT_STARTED_NOTICE: &str = "Could not start the pager";
/// Fragment of the failure notice naming the disabling flag.
const FAILED_FLAG: &str = "--no-pager";
/// Probe files shared by every script.
const MARKER_FILE: &str = "probe-marker";
const COPY_FILE: &str = "probe-copy";
const SAVED_FILE: &str = "probe-saved";
const READY_FILE: &str = "probe-ready";

/// Probe that records that it ran and copies its input unchanged.
const COPY_PROBE: &str = concat!(
    "#!/bin/sh\n",
    "PATH=/usr/bin:/bin\n",
    "printf 'ran' > \"$PROBE_MARKER\"\n",
    "/bin/cat > \"$PROBE_COPY\"\n",
);

/// Probe that writes `text` to the marker and exits without reading.
fn marker_probe(text: &str) -> String {
    format!("#!/bin/sh\nPATH=/usr/bin:/bin\nprintf '{text}' > \"$PROBE_MARKER\"\n")
}

/// Probe that disables canonical mode and echo, traps interrupt, and waits.
const INTERRUPT_PROBE: &str = concat!(
    "#!/bin/sh\n",
    "PATH=/usr/bin:/bin\n",
    "printf 'started' > \"$PROBE_MARKER\"\n",
    "/bin/stty -F /dev/tty -g > \"$PROBE_SAVED\"\n",
    "/bin/stty -F /dev/tty -icanon -echo\n",
    "trap 'printf \"interrupted\" > \"$PROBE_MARKER\"; ",
    "/bin/stty -F /dev/tty \"$(/bin/cat \"$PROBE_SAVED\")\"; exit 0' INT\n",
    "printf 'ready' > \"$PROBE_READY\"\n",
    "while :; do /bin/sleep 0.05; done\n",
);

/// Probe that records it ran and exits with status 127.
const EXIT_127_PROBE: &str = concat!(
    "#!/bin/sh\n",
    "PATH=/usr/bin:/bin\n",
    "printf 'ran' > \"$PROBE_MARKER\"\n",
    "exit 127\n",
);

/// Probe that records it ran and exits with status 1.
const EXIT_1_PROBE: &str = concat!(
    "#!/bin/sh\n",
    "PATH=/usr/bin:/bin\n",
    "printf 'ran' > \"$PROBE_MARKER\"\n",
    "exit 1\n",
);

/// Probe that consumes one byte and exits successfully.
const EARLY_CLOSE_PROBE: &str = concat!(
    "#!/bin/sh\n",
    "PATH=/usr/bin:/bin\n",
    "printf 'ran' > \"$PROBE_MARKER\"\n",
    "/bin/head -c 1 > /dev/null\n",
    "exit 0\n",
);

/// Probe that records the `LESS` value it received and drains its input.
const LESS_PROBE: &str = concat!(
    "#!/bin/sh\n",
    "PATH=/usr/bin:/bin\n",
    "printf '%s' \"${LESS-}\" > \"$PROBE_MARKER\"\n",
    "/bin/cat > /dev/null\n",
);

/// Options for a probe invocation beyond its terminal context.
#[derive(Clone, Copy)]
struct ProbeOptions<'a> {
    /// Extra command-line arguments.
    arguments: &'a [&'a str],
    /// Extra environment entries.
    environment: &'a [(&'a str, &'a str)],
    /// Environment keys removed from the child.
    unset_environment: &'a [&'a str],
    /// Terminal height in rows.
    rows: u16,
}

impl Default for ProbeOptions<'_> {
    fn default() -> Self {
        Self {
            arguments: &[],
            environment: &[],
            unset_environment: &[],
            rows: ROWS,
        }
    }
}

/// Owned environment values for a probe script and its output files.
struct ProbeEnv {
    /// The `PAGER` value.
    pager: String,
    /// Marker file path.
    marker: String,
    /// Copy file path.
    copy: String,
    /// Saved terminal settings path.
    saved: String,
    /// Readiness notification path.
    ready: String,
}

impl ProbeEnv {
    /// Builds the environment for `script` and names of probe files.
    fn new(fixture: &Fixture, script: &str) -> Self {
        let directory = fixture.directory();
        let path = |name: &str| directory.join(name).display().to_string();
        Self {
            pager: path(script),
            marker: path(MARKER_FILE),
            copy: path(COPY_FILE),
            saved: path(SAVED_FILE),
            ready: path(READY_FILE),
        }
    }

    /// Returns the environment as borrowed pairs with `extra` appended.
    fn pairs<'a>(&'a self, extra: &'a [(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
        let mut pairs = vec![
            ("PAGER", self.pager.as_str()),
            ("PROBE_MARKER", self.marker.as_str()),
            ("PROBE_COPY", self.copy.as_str()),
            ("PROBE_SAVED", self.saved.as_str()),
            ("PROBE_READY", self.ready.as_str()),
        ];
        pairs.extend_from_slice(extra);
        pairs
    }
}

/// Runs the long fixture with `script` configured as the environment pager.
fn run_probe(
    fixture: &Fixture,
    script: &str,
    context: Context,
    options: ProbeOptions<'_>,
) -> io::Result<Outcome> {
    let probe_env = ProbeEnv::new(fixture, script);
    let environment = probe_env.pairs(options.environment);
    let run_options = RunOptions {
        output: "human",
        arguments: options.arguments,
        environment: &environment,
        unset_environment: options.unset_environment,
        rows: options.rows,
    };
    run_command(fixture, context, run_options)
}

mod outcomes;
mod tests;
