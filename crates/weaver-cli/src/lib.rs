//! Command-line interface runtime for the Weaver toolchain.
//!
//! The module owns argument parsing, configuration bootstrapping, request
//! serialisation, and daemon transport negotiation. The interface is designed
//! to be exercised both from the binary entrypoint and from tests where
//! configuration loading and IO streams can be substituted.

use std::{
    ffi::OsString,
    io::{Read, Write},
    process::ExitCode,
};

mod actionable_guidance;
mod cli;
mod command;
mod command_ir;
#[cfg(test)]
mod command_ir_tests;
mod command_surface;
#[path = "command_surface/tree.rs"]
mod command_tree;
#[cfg(test)]
mod compact_metadata;
mod config;
mod daemon_output;
mod discoverability;
mod errors;
mod help;
mod lifecycle;
mod localizer;
pub mod output;
mod preflight;
mod presentation;
mod runner;
mod runner_glue;
mod runtime_utils;
mod terminal;
mod transport;
/// Shared configuration flag renderings expected in clap help output.
///
/// MAINTENANCE: This list must be kept in sync with the `cli_long` attributes
/// defined on `weaver_config::Config`. When adding new configuration options,
/// update this array and `CONFIG_CLI_FLAGS` accordingly.
pub const SHARED_CONFIG_HELP_FLAGS: &[&str] = &[
    "--config-path <PATH>",
    "--daemon-socket <ENDPOINT>",
    "--log-filter <FILTER>",
    "--log-format <FORMAT>",
    "--capability-overrides <DIRECTIVE>",
    "--locale <LOCALE>",
];

pub use cli::OutputFormat;
pub(crate) use cli::{Cli, CliCommand, DaemonAction, DefinitionsAction};
#[cfg(test)]
pub(crate) use command::CommandDescriptor;
pub(crate) use command::{CommandInvocation, CommandRequest};
#[cfg(test)]
pub(crate) use command_surface::READ_ONLY_COMMANDS;
pub use command_tree::{DomainOperations, domain_operations};
pub(crate) use config::{ConfigLoader, OrthoConfigLoader};
#[cfg(test)]
pub(crate) use daemon_output::{OutputMode, OutputSettings, forward_response_into_streams};
pub(crate) use errors::{AppError, is_daemon_not_running};
pub(crate) use output::{OutputContext, RenderPlan, ResolvedOutputFormat, render_human_output};
pub use presentation::HostFacts;
#[cfg(test)]
pub(crate) use runner::{TestRunnerConfig, run_with_daemon_binary, run_with_loader};
#[cfg(test)]
pub(crate) use runner_glue::build_request;
pub(crate) use runner_glue::execute_daemon_command;
pub(crate) use runtime_utils::{exit_code_from_status, handle_capabilities_mode};
pub use terminal::{ProcessStreams, StandardStream, StreamProbe};
#[cfg(test)]
pub(crate) use transport::connect;

/// CLI flags recognised by the configuration loader.
///
/// MAINTENANCE: This list must be kept in sync with the configuration flags
/// defined in `weaver-config`. When adding new configuration options, update
/// this array accordingly.
const CONFIG_CLI_FLAGS: &[&str] = &[
    "--config-path",
    "--daemon-socket",
    "--log-filter",
    "--log-format",
    "--capability-overrides",
    "--locale",
];
/// Maximum consecutive empty daemon lines tolerated before the stream aborts.
pub(crate) const EMPTY_LINE_LIMIT: usize = 10;
/// Bundles the IO streams provided to the CLI runtime.
///
/// `IoStreams` owns the long-lived writers used while parsing CLI arguments.
/// Lifecycle commands receive a short-lived output wrapper that borrows these
/// streams so helpers can flush individual messages without
/// threading the CLI runtime through every call.
pub struct IoStreams<'a, R: Read, W: Write, E: Write> {
    /// Reader supplying patch content and other standard input.
    pub(crate) stdin: &'a mut R,
    /// Writer receiving command output.
    pub(crate) stdout: &'a mut W,
    /// Writer receiving diagnostics and guidance.
    pub(crate) stderr: &'a mut E,
    /// Terminal facts probed for this invocation.
    host_facts: HostFacts,
}
impl<'a, R: Read, W: Write, E: Write> IoStreams<'a, R, W, E> {
    /// Bundles the standard streams with the facts probed for the process.
    ///
    /// The facts are opaque to callers outside this crate; production code
    /// obtains them from [`HostFacts::probe`], and tests that need no terminal
    /// use [`HostFacts::non_interactive`].
    ///
    /// # Examples
    ///
    /// ```
    /// use std::io::Cursor;
    ///
    /// use weaver_cli::{HostFacts, IoStreams};
    ///
    /// let mut stdin = Cursor::new(Vec::<u8>::new());
    /// let mut stdout = Vec::new();
    /// let mut stderr = Vec::new();
    /// let facts = HostFacts::non_interactive();
    /// let _streams = IoStreams::new(&mut stdin, &mut stdout, &mut stderr, facts);
    /// ```
    pub const fn new(
        stdin: &'a mut R,
        stdout: &'a mut W,
        stderr: &'a mut E,
        host_facts: HostFacts,
    ) -> Self {
        Self {
            stdin,
            stdout,
            stderr,
            host_facts,
        }
    }

    /// Returns the terminal facts for this invocation.
    pub(crate) const fn host_facts(&self) -> HostFacts { self.host_facts }

    /// Reports whether standard output is attached to a terminal.
    pub(crate) const fn stdout_is_terminal(&self) -> bool { self.host_facts.stdout_is_terminal() }
}
impl Cli {
    /// Returns true when no domain, subcommand, or probe flag was supplied,
    /// indicating the operator needs short help guidance.
    const fn is_bare_invocation(&self) -> bool {
        self.domain.is_none() && self.command.is_none() && !self.capabilities
    }
}

/// Runs the CLI using the provided arguments and IO handles.
pub fn run<'a, I, R, W, E>(args: I, io: &'a mut IoStreams<'a, R, W, E>) -> ExitCode
where
    I: IntoIterator<Item = OsString>,
    R: Read,
    W: Write,
    E: Write,
{
    let mut pager = terminal::pager::ProcessPager::from_environment(&mockable::DefaultEnv);
    runner::run_with_loader(args, io, &OrthoConfigLoader, &mut pager)
}

#[cfg(test)]
mod tests;
