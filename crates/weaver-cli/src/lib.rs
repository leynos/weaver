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
mod runner_glue;
mod runtime_utils;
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
pub(crate) use daemon_output::{OutputSettings, read_daemon_messages};
pub(crate) use errors::{AppError, is_daemon_not_running};
use lifecycle::{
    LifecycleContext,
    LifecycleError,
    LifecycleInvocation,
    LifecycleOutput,
    SystemLifecycle,
};
use localizer::build_localizer;
pub use output::{OutputContext, ResolvedOutputFormat, render_human_output};
pub(crate) use preflight::handle_preflight;
#[cfg(test)]
pub(crate) use runner_glue::build_request;
pub(crate) use runner_glue::execute_daemon_command;
pub(crate) use runtime_utils::{exit_code_from_status, handle_capabilities_mode};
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
    /// Whether standard output is attached to a terminal.
    stdout_is_terminal: bool,
}
impl<'a, R: Read, W: Write, E: Write> IoStreams<'a, R, W, E> {
    /// Bundles the standard streams.
    ///
    /// `stdout_is_terminal` records whether standard output is attached to a
    /// terminal, which callers use to decide how to render output.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::io::Cursor;
    ///
    /// use weaver_cli::IoStreams;
    ///
    /// let mut stdin = Cursor::new(Vec::<u8>::new());
    /// let mut stdout = Vec::new();
    /// let mut stderr = Vec::new();
    /// let _streams = IoStreams::new(&mut stdin, &mut stdout, &mut stderr, false);
    /// ```
    pub const fn new(
        stdin: &'a mut R,
        stdout: &'a mut W,
        stderr: &'a mut E,
        stdout_is_terminal: bool,
    ) -> Self {
        Self {
            stdin,
            stdout,
            stderr,
            stdout_is_terminal,
        }
    }

    /// Reports whether standard output is attached to a terminal.
    pub(crate) const fn stdout_is_terminal(&self) -> bool { self.stdout_is_terminal }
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

        let cli = match self.parse_or_render_help(&raw_args, &split) {
            Ok(Some(cli)) => cli,
            Ok(None) => return ExitCode::SUCCESS,
            Err(error) => return self.map_result_to_exit_code(Err(error)),
        };

        let config = match handle_preflight(&cli, &mut *self.io.stderr, localizer)
            .and_then(|()| self.loader.load(&split.config_arguments))
        {
            Ok(config) => config,
            Err(error) => return self.map_result_to_exit_code(Err(error)),
        };
        if let Some(exit_code) = handle_capabilities_mode(&cli, &config, self.io) {
            return exit_code;
        }

        let context = LifecycleContext {
            config: &config,
            config_arguments: &split.config_arguments,
            daemon_binary: self.daemon_binary,
        };
        if let Some(CliCommand::Daemon { action }) = cli.command.as_ref() {
            let invocation = LifecycleInvocation {
                command: (*action).into(),
                arguments: Vec::new(),
            };
            let mut output = LifecycleOutput::new(&mut *self.io.stdout, &mut *self.io.stderr);
            return handler(invocation, context, &mut output).unwrap_or_else(|error| {
                report_startup_failure(output.stderr, &error, &config).ok();
                ExitCode::FAILURE
            });
        }

        let output_format = cli.output.resolve(self.io.stdout_is_terminal());
        let result = CommandInvocation::try_from(cli)
            .map(|invocation| execute_daemon_command(invocation, context, self.io, output_format));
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
            Err(error) => {
                writeln!(self.io.stderr, "{error}").ok();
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

/// Resolves optional startup context at the CLI boundary before rendering.
///
/// Used only by explicit daemon commands and automatic startup. Retains the
/// primary lifecycle error when deriving its supplementary runtime hint fails.
///
/// # Errors
///
/// Returns an I/O error when writing either diagnostic fails.
pub(crate) fn report_startup_failure<W: Write>(
    stderr: &mut W,
    error: &LifecycleError,
    config: &weaver_config::Config,
) -> std::io::Result<()> {
    if !matches!(error, LifecycleError::LaunchDaemon { .. }) {
        return actionable_guidance::write_startup_guidance(stderr, error, None);
    }
    match weaver_config::RuntimePaths::from_config_readonly(config) {
        Ok(paths) => {
            actionable_guidance::write_startup_guidance(stderr, error, Some(paths.runtime_dir()))
        }
        Err(source) => {
            actionable_guidance::write_startup_guidance(stderr, error, None)?;
            writeln!(
                stderr,
                "could not derive daemon runtime directory: {source}"
            )
        }
    }
}
