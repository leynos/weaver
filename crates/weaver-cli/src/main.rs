//! CLI entrypoint for the Weaver semantic code tool.
//!
//! The binary now delegates to [`weaver_cli::run`], which loads configuration,
//! processes command-line arguments, negotiates capability output, and streams
//! JSONL requests to the configured daemon transport.

use std::{
    io::{self, StderrLock, StdinLock, StdoutLock},
    process::ExitCode,
};

fn main() -> ExitCode {
    let facts = weaver_cli::HostFacts::probe(&mockable::DefaultEnv, &weaver_cli::ProcessStreams);
    let mut stdin: StdinLock<'_> = io::stdin().lock();
    let mut stdout: StdoutLock<'_> = io::stdout().lock();
    let mut stderr: StderrLock<'_> = io::stderr().lock();
    let mut io = weaver_cli::IoStreams::new(&mut stdin, &mut stdout, &mut stderr, facts);
    weaver_cli::run(std::env::args_os(), &mut io)
}
