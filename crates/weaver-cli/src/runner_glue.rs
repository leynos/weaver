//! Runtime glue for daemon command execution.
//!
//! The CLI runner keeps argument parsing and configuration orchestration in
//! `lib.rs`; this module owns the daemon transport path and request building so
//! the top-level runtime stays small enough to scan.

use std::{
    io::{Read, Write},
    process::ExitCode,
};

use weaver_daemon_types::JSONL_REQUEST_MAX_LINE_BYTES;

use crate::{
    AppError,
    CommandInvocation,
    CommandRequest,
    IoStreams,
    OutputContext,
    ResolvedOutputFormat,
    actionable_guidance,
    daemon_output::{DefinitionsRenderer, OutputMode, OutputSettings, read_daemon_messages},
    errors::is_daemon_not_running,
    exit_code_from_status,
    lifecycle::{LifecycleContext, try_auto_start_daemon},
    output::{RenderPlan, definitions::source::FileSourceProvider},
    presentation::{ProgressMode, READ_TIMEOUT, RenderSettings, resolve},
    transport::{self, Connection, connect, connect_with_retry},
};

/// Maximum patch size accepted from stdin.
///
/// Mirrors the JSON Lines request line-size budget so apply-patch requests do
/// not exceed the daemon transport limit. Patches or serialised requests that
/// exceed this limit return [`AppError::RequestTooLarge`].
const MAX_PATCH_BYTES: u64 = JSONL_REQUEST_MAX_LINE_BYTES as u64;

/// Executes a daemon-backed command end-to-end.
///
/// Builds a [`CommandRequest`] from `invocation`, connects to the daemon socket
/// (auto-starting the daemon if it is not running), writes the request as JSON
/// Lines over the connection, and consumes daemon response messages,
/// translating the final status into an [`ExitCode`].
///
/// Writes a human-readable error message to `io.stderr` and returns
/// [`ExitCode::FAILURE`] on any transport or IO error.
pub(crate) fn execute_daemon_command<R, W, E, L>(
    invocation: CommandInvocation,
    context: LifecycleContext<'_>,
    io: &mut IoStreams<'_, R, W, E>,
    output: &RenderPlan<'_, L>,
) -> ExitCode
where
    R: Read,
    W: Write,
    E: Write,
    L: crate::ConfigLoader,
{
    let output_format = output.format;
    // The definitions renderer is built here, where the loader and localizer
    // are already borrowed, so no lower function gains a parameter. Settings
    // are read only for human output (D3): machine output and the request must
    // not depend on presentation settings (C1, INV-JSON).
    let presentation = if output_format == ResolvedOutputFormat::Human
        && crate::output::is_definitions_operation(&invocation.domain, &invocation.operation)
    {
        let overrides = weaver_config::PresentationOverrides::from(invocation.render);
        match output
            .loader
            .load_presentation(output.config_arguments, overrides)
        {
            Ok(settings) => Some(settings),
            Err(error) => return write_error_and_fail(&mut *io.stderr, error),
        }
    } else {
        None
    };
    let host_facts = io.host_facts();
    let mut definitions_renderer = presentation.as_ref().map(|config| {
        let overrides = weaver_config::PresentationOverrides::from(invocation.render);
        let settings = RenderSettings::new(config, overrides);
        DefinitionsRenderer {
            policy: resolve(settings, &host_facts, output_format),
            localizer: output.localizer,
            sources: &FileSourceProvider,
        }
    });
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
        Err(exit_code) => return exit_code,
    };
    tracing::debug!("connected to daemon socket");
    // D19: the read timeout is set before the request is sent, never cleared,
    // and omitted entirely when progress cannot appear (including machine mode).
    // When the socket refuses the option, Weaver waits without progress.
    if let Some(renderer) = definitions_renderer.as_mut()
        && renderer.policy.progress != ProgressMode::None
        && connection.set_read_timeout(Some(READ_TIMEOUT)).is_err()
    {
        renderer.policy.progress = ProgressMode::None;
    }
    let request = match build_request(invocation, &mut *io.stdin) {
        Ok(request) => request,
        Err(error) => return write_error_and_fail(&mut *io.stderr, error),
    };

    if let Err(error) = request.write_jsonl(&mut connection) {
        return write_error_and_fail(&mut *io.stderr, error);
    }

    let mode = match (output_format, definitions_renderer.as_ref()) {
        (ResolvedOutputFormat::Human, Some(renderer)) => OutputMode::Definitions(renderer),
        _ => output_mode(output_format),
    };
    match read_daemon_messages(
        &mut connection,
        io,
        OutputSettings {
            mode,
            context: &output_context,
        },
    ) {
        Ok(status) => exit_code_from_status(status),
        Err(error) => write_error_and_fail(&mut *io.stderr, error),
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
