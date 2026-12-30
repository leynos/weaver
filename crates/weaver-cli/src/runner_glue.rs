//! Runtime glue for daemon command execution.
//!
//! Connects to the daemon socket, builds JSON Lines requests, selects the
//! response-line bound for the output mode, and hands the connection to
//! `daemon_output::forward_response_into_streams` with the progress writer
//! built by `daemon_output::progress_writer`; `runner.rs` delivers the
//! collected outcome.
//!
//! The CLI runner keeps argument parsing and configuration orchestration in
//! `lib.rs`; this module owns the daemon transport path and request building so
//! the top-level runtime stays small enough to scan.

use std::{
    io::{Read, Write},
    process::ExitCode,
};

use weaver_config::{PresentationConfig, PresentationOverrides};
use weaver_daemon_types::JSONL_REQUEST_MAX_LINE_BYTES;

use crate::{
    AppError,
    CommandInvocation,
    CommandRequest,
    HostFacts,
    IoStreams,
    OutputContext,
    ResolvedOutputFormat,
    actionable_guidance,
    daemon_output::{
        DefinitionsRenderer,
        ForwardControls,
        MAX_RESPONSE_LINE_BYTES,
        OutputMode,
        OutputSettings,
        ResponseRead,
        collected_document,
        forward_response_into_streams,
        progress_writer,
    },
    errors::is_daemon_not_running,
    exit_code_from_status,
    lifecycle::{LifecycleContext, try_auto_start_daemon},
    output::{RenderPlan, definitions::source::FileSourceProvider, delivery::CollectedDocument},
    presentation::{ProgressMode, READ_TIMEOUT, RenderSettings, resolve},
    transport::{self, Connection, connect, connect_with_retry},
};

/// Maximum patch size accepted from stdin.
///
/// Mirrors the JSON Lines request line-size budget so apply-patch requests do
/// not exceed the daemon transport limit. Patches or serialised requests that
/// exceed this limit return [`AppError::RequestTooLarge`].
const MAX_PATCH_BYTES: u64 = JSONL_REQUEST_MAX_LINE_BYTES as u64;

/// The result of executing one daemon-backed command.
///
/// Collected definitions text is handed back to the caller for delivery, so
/// the pager adapter stays out of the transport path (EP-M7).
pub(crate) struct DaemonOutcome {
    /// Process exit code when no deferred error is present.
    pub(crate) exit: ExitCode,
    /// Whether the daemon reported exit status zero.
    pub(crate) status_is_zero: bool,
    /// Collected definitions document awaiting delivery, if any.
    pub(crate) document: Option<CollectedDocument>,
    /// Response error to report after delivery, if any.
    pub(crate) error: Option<AppError>,
}

impl DaemonOutcome {
    /// Builds an early failure whose diagnostics were already written.
    const fn failed(exit: ExitCode) -> Self {
        Self {
            exit,
            status_is_zero: false,
            document: None,
            error: None,
        }
    }
}

/// Executes a daemon-backed command end-to-end.
///
/// Builds a [`CommandRequest`] from `invocation`, connects to the daemon socket
/// (auto-starting the daemon if it is not running), writes the request as JSON
/// Lines over the connection, and consumes daemon response messages.
///
/// Transport failures before the response write a human-readable error to
/// `io.stderr` and return [`ExitCode::FAILURE`]. A response error and any
/// collected definitions document are returned for the caller to deliver.
pub(crate) fn execute_daemon_command<R, W, E, L>(
    invocation: CommandInvocation,
    context: LifecycleContext<'_>,
    io: &mut IoStreams<'_, R, W, E>,
    output: &RenderPlan<'_, L>,
) -> DaemonOutcome
where
    R: Read,
    W: Write,
    E: Write,
    L: crate::ConfigLoader,
{
    let output_format = output.format;
    let presentation = match load_presentation(&invocation, output_format, output, &mut *io.stderr)
    {
        Ok(presentation) => presentation,
        Err(exit) => return DaemonOutcome::failed(exit),
    };
    let host_facts = io.host_facts();
    let mut definitions_renderer =
        build_renderer(presentation.as_ref(), &invocation, output, host_facts);
    tracing::debug!(
        domain = %invocation.domain,
        operation = %invocation.operation,
        "executing daemon command"
    );
    let output_context = OutputContext::new(
        invocation.domain.clone(),
        invocation.operation.clone(),
        invocation.arguments.clone(),
    );
    let mut connection = match connect_or_start_daemon(context, &mut *io.stderr) {
        Ok(connection) => connection,
        Err(exit_code) => return DaemonOutcome::failed(exit_code),
    };
    tracing::debug!("connected to daemon socket");
    // D19: the read timeout is set before the request is sent, never cleared,
    // and omitted entirely when progress cannot appear (including machine mode).
    // When the socket refuses the option, Weaver waits without progress.
    apply_read_timeout(&mut definitions_renderer, &mut connection);
    if let Err(exit) = send_request(invocation, &mut *io.stdin, &mut connection, &mut *io.stderr) {
        return DaemonOutcome::failed(exit);
    }
    let mode = match (output_format, definitions_renderer.as_ref()) {
        (ResolvedOutputFormat::Human, Some(renderer)) => OutputMode::Definitions(renderer),
        _ => output_mode(output_format),
    };
    // The single response-line bound is a transport policy chosen by the caller
    // rather than inside the reader: human definitions output may collect a
    // large payload, while machine and other human modes stay unbounded (C1).
    let daemon_line_limit = match mode {
        OutputMode::Definitions(_) => MAX_RESPONSE_LINE_BYTES,
        OutputMode::Json | OutputMode::Human => usize::MAX,
    };
    let settings = OutputSettings {
        mode,
        context: &output_context,
    };
    let progress = progress_writer(settings, io.host_facts().stderr_columns());
    let response = forward_response_into_streams(
        &mut connection,
        io,
        settings,
        ForwardControls {
            line_limit: daemon_line_limit,
            progress,
        },
    );
    outcome_from_response(response, settings)
}

/// Loads the presentation settings for human definitions output.
///
/// Settings are read only for human output (D3): machine output and the
/// request must not depend on presentation settings (C1, `INV-JSON`).
fn load_presentation<L: crate::ConfigLoader, E: Write>(
    invocation: &CommandInvocation,
    output_format: ResolvedOutputFormat,
    plan: &RenderPlan<'_, L>,
    stderr: &mut E,
) -> Result<Option<PresentationConfig>, ExitCode> {
    if output_format != ResolvedOutputFormat::Human
        || !crate::output::is_definitions_operation(&invocation.domain, &invocation.operation)
    {
        return Ok(None);
    }
    let overrides = PresentationOverrides::from(invocation.render);
    plan.loader
        .load_presentation(plan.config_arguments, overrides)
        .map(Some)
        .map_err(|error| write_error_and_fail(stderr, error))
}

/// Applies the D19 read timeout, disabling progress when it cannot be set.
///
/// The timeout is requested only when progress would otherwise be shown; a
/// socket that refuses it leaves Weaver waiting without progress rather than
/// failing the command.
fn apply_read_timeout(
    definitions_renderer: &mut Option<DefinitionsRenderer<'_>>,
    connection: &mut Connection,
) {
    let Some(renderer) = definitions_renderer.as_mut() else {
        return;
    };
    if renderer.policy.progress == ProgressMode::None {
        return;
    }
    if connection.set_read_timeout(Some(READ_TIMEOUT)).is_err() {
        renderer.policy.progress = ProgressMode::None;
    }
}

/// Builds the definitions renderer when presentation settings were loaded.
///
/// The renderer is built here, where the loader and localizer are already
/// borrowed, so no lower function gains a parameter.
fn build_renderer<'a, L>(
    presentation: Option<&'a PresentationConfig>,
    invocation: &CommandInvocation,
    plan: &RenderPlan<'a, L>,
    host_facts: HostFacts,
) -> Option<DefinitionsRenderer<'a>> {
    let config = presentation?;
    let overrides = PresentationOverrides::from(invocation.render);
    let settings = RenderSettings::new(config, overrides);
    Some(DefinitionsRenderer {
        policy: resolve(settings, &host_facts, plan.format),
        localizer: plan.localizer,
        sources: &FileSourceProvider,
    })
}

/// Builds and writes the command request, reporting any failure on `stderr`.
fn send_request<R: Read, E: Write>(
    invocation: CommandInvocation,
    stdin: &mut R,
    connection: &mut Connection,
    stderr: &mut E,
) -> Result<(), ExitCode> {
    let request = build_request(invocation, stdin)
        .map_err(|error| write_error_and_fail(&mut *stderr, error))?;
    request
        .write_jsonl(connection)
        .map_err(|error| write_error_and_fail(&mut *stderr, error))
}

/// Converts a read response into the outcome delivered to the caller.
fn outcome_from_response(response: ResponseRead, settings: OutputSettings<'_>) -> DaemonOutcome {
    let document = collected_document(settings, response.payload, response.rows);
    match response.status {
        Ok(0) => DaemonOutcome {
            exit: ExitCode::SUCCESS,
            status_is_zero: true,
            document,
            error: None,
        },
        Ok(status) => DaemonOutcome {
            exit: exit_code_from_status(status),
            status_is_zero: false,
            document,
            error: None,
        },
        Err(error) => DaemonOutcome {
            exit: ExitCode::FAILURE,
            status_is_zero: false,
            document,
            error: Some(error),
        },
    }
}

/// Maps a resolved output format to the mode that does not use a definitions
/// renderer.
const fn output_mode(format: ResolvedOutputFormat) -> OutputMode<'static> {
    match format {
        ResolvedOutputFormat::Json => OutputMode::Json,
        ResolvedOutputFormat::Human => OutputMode::Human,
    }
}

/// Connects to the daemon, starting it once when it is not running.
///
/// # Errors
///
/// Returns the failure [`ExitCode`] when the connection cannot be established,
/// including when auto-start or the retry after startup fails.
fn connect_or_start_daemon<E: Write>(
    context: LifecycleContext<'_>,
    stderr: &mut E,
) -> Result<Connection, ExitCode> {
    match connect(context.config.daemon_socket()) {
        Ok(connection) => Ok(connection),
        Err(error) if is_daemon_not_running(&error) => {
            tracing::debug!("daemon not running; attempting auto-start");
            start_and_retry_daemon(context, stderr)
        }
        Err(error) => Err(write_error_and_fail(stderr, error)),
    }
}

/// Builds a [`CommandRequest`] from `invocation`.
///
/// For `apply-patch` operations, reads patch content from `stdin` and returns
/// [`AppError::MissingPatchInput`] if the content is empty after trimming. For
/// all other operations, constructs the request directly from the invocation
/// without reading stdin.
pub(crate) fn build_request<R: Read>(
    invocation: CommandInvocation,
    stdin: &mut R,
) -> Result<CommandRequest, AppError> {
    if invocation.is_apply_patch() {
        let mut patch = String::new();
        stdin
            .take(MAX_PATCH_BYTES + 1)
            .read_to_string(&mut patch)
            .map_err(AppError::ReadPatch)?;
        if patch.len() as u64 > MAX_PATCH_BYTES {
            return Err(AppError::RequestTooLarge {
                size: patch.len(),
                limit: JSONL_REQUEST_MAX_LINE_BYTES,
            });
        }
        if patch.trim().is_empty() {
            return Err(AppError::MissingPatchInput);
        }
        let request = CommandRequest::with_patch(invocation, patch);
        enforce_request_line_limit(&request)?;
        Ok(request)
    } else {
        let request = CommandRequest::from(invocation);
        enforce_request_line_limit(&request)?;
        Ok(request)
    }
}

/// Rejects requests whose JSON Lines encoding exceeds the transport limit.
///
/// # Errors
///
/// Returns [`AppError::SerialiseRequest`] when the request cannot be encoded,
/// and [`AppError::RequestTooLarge`] when the encoded line, including the
/// newline terminator, exceeds [`JSONL_REQUEST_MAX_LINE_BYTES`].
fn enforce_request_line_limit(request: &CommandRequest) -> Result<(), AppError> {
    let json_len = serde_json::to_vec(request)
        .map_err(AppError::SerialiseRequest)?
        .len();
    let request_line_len = json_len + 1;
    if request_line_len > JSONL_REQUEST_MAX_LINE_BYTES {
        return Err(AppError::RequestTooLarge {
            size: request_line_len,
            limit: JSONL_REQUEST_MAX_LINE_BYTES,
        });
    }
    Ok(())
}

/// Writes `error` to `stderr` as a human-readable line and returns
/// [`ExitCode::FAILURE`].
///
/// The message is neutralized first: an error can wrap a daemon payload, a
/// TOML offending line, or a filesystem path, all of which are foreign text.
/// Write failures are deliberately ignored via `.ok()`: by the time this
/// function is called the process has already encountered a fatal error.
/// Surfacing a secondary write failure would obscure the original error
/// context, and there is no meaningful recovery path available.
fn write_error_and_fail<W: Write>(stderr: &mut W, error: impl std::fmt::Display) -> ExitCode {
    let message = crate::output::text::neutralize(&error.to_string());
    writeln!(stderr, "{}", message.as_str()).ok();
    ExitCode::FAILURE
}

/// Starts the daemon and retries the socket connection once.
///
/// Emits startup guidance to `stderr` when the daemon cannot be started.
///
/// # Errors
///
/// Returns the failure [`ExitCode`] when startup or the retry fails.
fn start_and_retry_daemon<E: Write>(
    context: LifecycleContext<'_>,
    stderr: &mut E,
) -> Result<Connection, ExitCode> {
    if let Err(error) = try_auto_start_daemon(context, stderr) {
        actionable_guidance::write_startup_guidance(stderr, &error).ok();
        return Err(ExitCode::FAILURE);
    }

    // Retry briefly after daemon startup to tolerate socket-bind lag.
    tracing::debug!("retrying socket connection after daemon startup");
    connect_with_retry(
        context.config.daemon_socket(),
        transport::CONNECTION_TIMEOUT,
    )
    .map_err(|error| {
        tracing::warn!(error = %error, "failed to connect after daemon startup");
        write_error_and_fail(stderr, error)
    })
}

#[cfg(test)]
#[path = "runner_glue/tests.rs"]
mod tests;
