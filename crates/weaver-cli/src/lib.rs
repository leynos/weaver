//! Command-line interface runtime for the Weaver toolchain.
//!
//! The module owns argument parsing, configuration bootstrapping, request
//! serialisation, and daemon transport negotiation. The interface is designed
//! to be exercised both from the binary entrypoint and from tests where
//! configuration loading and IO streams can be substituted.

use std::{
    ffi::{OsStr, OsString},
    io::{Read, Write},
    process::ExitCode,
};

use clap::Parser;
use ortho_config::Localizer;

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
use config::prepare_cli_arguments;
pub(crate) use config::{ConfigLoader, OrthoConfigLoader, split_config_arguments};
#[cfg(test)]
pub(crate) use daemon_output::{OutputMode, OutputSettings, read_daemon_messages};
pub(crate) use errors::{AppError, is_daemon_not_running};
use lifecycle::{
    LifecycleContext,
    LifecycleError,
    LifecycleInvocation,
    LifecycleOutput,
    SystemLifecycle,
};
use localizer::build_localizer;
pub(crate) use output::{OutputContext, RenderPlan, ResolvedOutputFormat, render_human_output};
pub(crate) use preflight::handle_preflight;
pub use presentation::HostFacts;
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

/// Drives one CLI invocation against injected streams and configuration.
struct CliRunner<'a, R: Read, W: Write, E: Write, L: ConfigLoader> {
    /// Standard streams used for input, output, and diagnostics.
    io: &'a mut IoStreams<'a, R, W, E>,
    /// Configuration loader for this invocation.
    loader: &'a L,
    /// Optional daemon binary override used by lifecycle commands.
    daemon_binary: Option<&'a OsStr>,
}

impl<'a, R, W, E, L> CliRunner<'a, R, W, E, L>
where
    R: Read,
    W: Write,
    E: Write,
    L: ConfigLoader,
{
    /// Builds a runner from streams and a configuration loader.
    const fn new(io: &'a mut IoStreams<'a, R, W, E>, loader: &'a L) -> Self {
        Self {
            io,
            loader,
            daemon_binary: None,
        }
    }

    /// Overrides the daemon binary used by lifecycle commands.
    #[cfg(test)]
    const fn with_daemon_binary(mut self, daemon_binary: Option<&'a OsStr>) -> Self {
        self.daemon_binary = daemon_binary;
        self
    }

    /// Parses CLI arguments, rendering help to stdout and returning `Ok(None)`
    /// if a `DisplayHelp` error is produced. Returns `Ok(Some(cli))` on
    /// success or `Err` on a genuine parse error or help-write failure.
    fn parse_or_render_help(
        &mut self,
        args: &[OsString],
        split: &config::ConfigArgumentSplit,
    ) -> Result<Option<Cli>, AppError> {
        let cli_arguments = prepare_cli_arguments(args, split);
        match Cli::try_parse_from(cli_arguments) {
            Ok(cli) => Ok(Some(cli)),
            Err(error) if error.kind() == clap::error::ErrorKind::DisplayHelp => {
                tracing::debug!("rendering clap help");
                match help::write_help_for_args(args, &mut *self.io.stdout) {
                    Ok(()) => Ok(None),
                    Err(help::HelpWriteError::Construction(construction_error)) => {
                        Err(AppError::ConstructHelp(construction_error))
                    }
                    Err(help::HelpWriteError::Write(write_error)) => {
                        tracing::warn!(
                            error_kind = ?write_error.kind(),
                            error = %write_error,
                            "failed to write clap help"
                        );
                        Err(AppError::EmitHelp(write_error))
                    }
                }
            }
            Err(error) => Err(AppError::CliUsage(error)),
        }
    }

    /// Runs the CLI using the system lifecycle handler.
    fn run<I>(&mut self, args: I) -> ExitCode
    where
        I: IntoIterator<Item = OsString>,
    {
        let localizer = build_localizer();
        self.run_with_handler(args, localizer.as_ref(), |invocation, context, output| {
            SystemLifecycle::handle(&invocation, context, output)
        })
    }

    /// Runs the CLI with an injected lifecycle `handler` and `localizer`.
    fn run_with_handler<I, F>(
        &mut self,
        args: I,
        localizer: &dyn Localizer,
        mut handler: F,
    ) -> ExitCode
    where
        I: IntoIterator<Item = OsString>,
        F: FnMut(
            LifecycleInvocation,
            LifecycleContext<'_>,
            &mut LifecycleOutput<&mut W, &mut E>,
        ) -> Result<ExitCode, LifecycleError>,
    {
        let raw_args: Vec<OsString> = args.into_iter().collect();
        let split = split_config_arguments(&raw_args);

        let parsed_cli = match self.parse_or_render_help(&raw_args, &split) {
            Ok(Some(cli)) => Ok(cli),
            Ok(None) => return ExitCode::SUCCESS,
            Err(e) => return self.map_result_to_exit_code(Err(e)),
        };

        let result = parsed_cli
            .and_then(|cli| {
                handle_preflight(&cli, &mut *self.io.stderr, localizer)?;
                self.loader
                    .load(&split.config_arguments)
                    .map(|config| (cli, config))
            })
            .and_then(|(cli, config)| {
                if let Some(exit_code) = handle_capabilities_mode(&cli, &config, self.io) {
                    return Ok(exit_code);
                }

                if let Some(CliCommand::Daemon { action }) = cli.command.as_ref() {
                    let invocation = LifecycleInvocation {
                        command: (*action).into(),
                        arguments: Vec::new(),
                    };
                    let context = LifecycleContext {
                        config: &config,
                        config_arguments: &split.config_arguments,
                        daemon_binary: self.daemon_binary,
                    };
                    let mut output =
                        LifecycleOutput::new(&mut *self.io.stdout, &mut *self.io.stderr);
                    return handler(invocation, context, &mut output).map_err(AppError::from);
                }

                let output_format = cli.output.resolve(self.io.stdout_is_terminal());
                let invocation = CommandInvocation::try_from(cli)?;
                let context = LifecycleContext {
                    config: &config,
                    config_arguments: &split.config_arguments,
                    daemon_binary: self.daemon_binary,
                };
                let plan = RenderPlan {
                    format: output_format,
                    localizer,
                    loader: self.loader,
                    config_arguments: &split.config_arguments,
                };
                Ok(execute_daemon_command(invocation, context, self.io, &plan))
            });

        self.map_result_to_exit_code(result)
    }

    /// Converts the outcome of an invocation into a process exit code.
    fn map_result_to_exit_code(&mut self, result: Result<ExitCode, AppError>) -> ExitCode {
        match result {
            Ok(exit_code) => exit_code,
            Err(AppError::BareInvocation | AppError::PreflightGuidance) => ExitCode::FAILURE,
            Err(AppError::CliUsage(ref clap_err)) if !clap_err.use_stderr() => {
                write!(self.io.stdout, "{clap_err}").ok();
                ExitCode::SUCCESS
            }
            Err(AppError::Lifecycle(ref lifecycle_err)) => {
                actionable_guidance::write_startup_guidance(&mut *self.io.stderr, lifecycle_err)
                    .ok();
                ExitCode::FAILURE
            }
            Err(error) => {
                // The message can carry a daemon payload or a file line, so it
                // is neutralized before it reaches the terminal.
                let message = output::text::neutralize(&error.to_string());
                writeln!(self.io.stderr, "{}", message.as_str()).ok();
                ExitCode::FAILURE
            }
        }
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
    run_with_loader(args, io, &OrthoConfigLoader)
}
/// Runs the CLI with a custom configuration loader.
pub(crate) fn run_with_loader<'a, I, R, W, E, L>(
    args: I,
    io: &'a mut IoStreams<'a, R, W, E>,
    loader: &'a L,
) -> ExitCode
where
    I: IntoIterator<Item = OsString>,
    R: Read,
    W: Write,
    E: Write,
    L: ConfigLoader,
{
    CliRunner::new(io, loader).run(args)
}

#[cfg(test)]
#[expect(
    clippy::too_many_arguments,
    reason = "test-only function requires full parameter set for dependency injection"
)]
pub(crate) fn run_with_daemon_binary<'a, I, R, W, E, L, F>(
    args: I,
    io: &'a mut IoStreams<'a, R, W, E>,
    loader: &'a L,
    daemon_binary: Option<&'a OsStr>,
    localizer: &dyn Localizer,
    handler: F,
) -> ExitCode
where
    I: IntoIterator<Item = OsString>,
    R: Read,
    W: Write,
    E: Write,
    L: ConfigLoader,
    F: FnMut(
        LifecycleInvocation,
        LifecycleContext<'_>,
        &mut LifecycleOutput<&mut W, &mut E>,
    ) -> Result<ExitCode, LifecycleError>,
{
    CliRunner::new(io, loader)
        .with_daemon_binary(daemon_binary)
        .run_with_handler(args, localizer, handler)
}

#[cfg(test)]
mod tests;
