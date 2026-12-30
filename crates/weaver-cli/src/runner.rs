//! The CLI runner: parsing, configuration orchestration, and delivery.
//!
//! `CliRunner` parses arguments, resolves presentation settings, dispatches
//! read-only operations or daemon commands through `runner_glue`, delivers
//! collected documents through `output::delivery::Deliverer`, and writes
//! neutralized errors to standard error.
//!
//! `CliRunner` drives one invocation from arguments to the final exit code. It
//! is generic over the injected IO streams, configuration loader, lifecycle
//! handler, and pager so every branch can be exercised in process without a
//! real terminal.

use std::{
    ffi::{OsStr, OsString},
    io::{Read, Write},
    process::ExitCode,
};

use clap::Parser;
use ortho_config::Localizer;

use crate::{
    AppError,
    Cli,
    CliCommand,
    CommandInvocation,
    ConfigLoader,
    IoStreams,
    RenderPlan,
    actionable_guidance,
    config::{self, prepare_cli_arguments, split_config_arguments},
    execute_daemon_command,
    handle_capabilities_mode,
    help,
    lifecycle::{
        LifecycleContext,
        LifecycleError,
        LifecycleInvocation,
        LifecycleOutput,
        SystemLifecycle,
    },
    localizer::build_localizer,
    output::delivery::{Deliverer, Pager},
    preflight::handle_preflight,
    runner_glue::DaemonOutcome,
};

/// Drives one CLI invocation against injected streams and configuration.
struct CliRunner<'a, 'p, R: Read, W: Write, E: Write, L: ConfigLoader> {
    /// Standard streams used for input, output, and diagnostics.
    io: &'a mut IoStreams<'a, R, W, E>,
    /// Configuration loader for this invocation.
    loader: &'a L,
    /// Optional daemon binary override used by lifecycle commands.
    daemon_binary: Option<&'a OsStr>,
    /// Pager used for collected definitions output.
    pager: &'p mut dyn Pager,
}

impl<'a, 'p, R, W, E, L> CliRunner<'a, 'p, R, W, E, L>
where
    R: Read,
    W: Write,
    E: Write,
    L: ConfigLoader,
{
    /// Builds a runner from streams, a configuration loader, and a pager.
    const fn new(
        io: &'a mut IoStreams<'a, R, W, E>,
        loader: &'a L,
        pager: &'p mut dyn Pager,
    ) -> Self {
        Self {
            io,
            loader,
            daemon_binary: None,
            pager,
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
                let outcome = execute_daemon_command(invocation, context, &mut *self.io, &plan);
                Self::deliver_outcome(&mut *self.io, &mut *self.pager, outcome, localizer)
            });

        self.map_result_to_exit_code(result)
    }

    /// Delivers a collected document and reports any deferred response error.
    fn deliver_outcome(
        io: &mut IoStreams<'_, R, W, E>,
        pager: &mut dyn Pager,
        outcome: DaemonOutcome,
        localizer: &dyn Localizer,
    ) -> Result<ExitCode, AppError> {
        let delivery = match outcome.document {
            Some(document) => Deliverer::new(pager, &mut *io.stdout, &mut *io.stderr, localizer)
                .deliver(&document, outcome.status_is_zero),
            None => Ok(()),
        };
        match (delivery, outcome.error) {
            (_, Some(error)) | (Err(error), None) => Err(error),
            (Ok(()), None) => Ok(outcome.exit),
        }
    }

    /// Writes `error` to standard error, preserving usage-error line breaks.
    fn write_error(&mut self, error: &AppError) {
        if let AppError::CliUsage(clap_error) = error {
            for message in crate::output::text::neutralize_lines(&clap_error.to_string()) {
                writeln!(self.io.stderr, "{}", message.as_str()).ok();
            }
            return;
        }
        let message = crate::output::text::neutralize(&error.to_string());
        writeln!(self.io.stderr, "{}", message.as_str()).ok();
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
                // is neutralized before it reaches the terminal. Clap usage
                // errors keep their line layout: neutralize each line so line
                // feeds are not escaped as visible text. Other errors stay a
                // single neutralized line.
                self.write_error(&error);
                ExitCode::FAILURE
            }
        }
    }
}

/// Runs the CLI with a custom configuration loader and pager.
pub(crate) fn run_with_loader<'a, I, R, W, E, L>(
    args: I,
    io: &'a mut IoStreams<'a, R, W, E>,
    loader: &'a L,
    pager: &mut dyn Pager,
) -> ExitCode
where
    I: IntoIterator<Item = OsString>,
    R: Read,
    W: Write,
    E: Write,
    L: ConfigLoader,
{
    CliRunner::new(io, loader, pager).run(args)
}

/// Dependencies injected into the test-only CLI runner.
#[cfg(test)]
pub(crate) struct TestRunnerConfig<'a, 'p, 'l, L> {
    /// Configuration loader for this invocation.
    pub(crate) loader: &'a L,
    /// Optional daemon binary override used by lifecycle commands.
    pub(crate) daemon_binary: Option<&'a OsStr>,
    /// Pager used for collected definitions output.
    pub(crate) pager: &'p mut dyn Pager,
    /// Localizer for human-readable output.
    pub(crate) localizer: &'l dyn Localizer,
}

/// Runs the CLI with injected dependencies for tests.
#[cfg(test)]
pub(crate) fn run_with_daemon_binary<'a, I, R, W, E, L, F>(
    args: I,
    io: &'a mut IoStreams<'a, R, W, E>,
    config: TestRunnerConfig<'a, '_, '_, L>,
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
    let TestRunnerConfig {
        loader,
        daemon_binary,
        pager,
        localizer,
    } = config;
    CliRunner::new(io, loader, pager)
        .with_daemon_binary(daemon_binary)
        .run_with_handler(args, localizer, handler)
}
