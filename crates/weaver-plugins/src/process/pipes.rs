//! Concurrent request delivery, framed response decoding and diagnostic capture.

use std::{
    io::{self, BufReader, Read, Write},
    sync::mpsc::{self, RecvTimeoutError},
    thread::{Builder, Scope},
};

use super::{Invocation, PluginError, PluginResponse, diagnostics, progress::Progress};
use crate::protocol::codec::read_response;

/// Only stdout supplies the response.
type Completion = Result<Option<PluginResponse>, PluginError>;

/// Pipe handles move out of the child before cancellation can start.
pub(super) struct Pipes<I, O, E> {
    /// Request sink.
    pub(super) stdin: Option<I>,
    /// Response source.
    pub(super) stdout: Option<O>,
    /// Diagnostic source.
    pub(super) stderr: Option<E>,
}

impl Invocation<'_> {
    /// Arrange readers before starting the potentially blocking write.
    pub(super) fn exchange<'scope, 'env: 'scope>(
        &'scope self,
        scope: &'scope Scope<'scope, 'env>,
        pipes: Pipes<
            impl Write + Send + 'scope,
            impl Read + Send + 'scope,
            impl Read + Send + 'scope,
        >,
        request: &'scope [u8],
    ) -> Result<PluginResponse, PluginError> {
        let Pipes {
            stdin: Some(mut input),
            stdout: Some(output),
            stderr: Some(errors),
        } = pipes
        else {
            return Err(self.io(io::Error::other("missing plugin pipe")));
        };
        let (send, receive) = mpsc::channel();
        worker(scope, send.clone(), move || {
            diagnostics::drain(self.name, errors).map_err(|e| self.io(e))?;
            Ok(None)
        })
        .map_err(|e| self.io(e))?;
        worker(scope, send.clone(), move || {
            read_response(self.name, &mut BufReader::new(output)).map(Some)
        })
        .map_err(|e| self.io(e))?;
        worker(scope, send, move || {
            input.write_all(request).map_err(|e| self.io(e))?;
            Ok(None)
        })
        .map_err(|e| self.io(e))?;
        self.collect(&receive)
    }

    /// The first terminal outcome wins, even when cancellation breaks other pipes.
    fn collect(&self, receive: &mpsc::Receiver<Completion>) -> Result<PluginResponse, PluginError> {
        let mut response = None;
        let mut progress = Progress::Pending(3);
        while let Progress::Pending(_) = progress {
            response = self.next_completion(receive, &mut progress)?.or(response);
        }
        response.ok_or_else(|| self.io(io::Error::other("missing plugin response")))
    }

    /// Observe the clock again after waking so expiry wins a tie with a worker error.
    fn next_completion(
        &self,
        receive: &mpsc::Receiver<Completion>,
        progress: &mut Progress,
    ) -> Completion {
        let result =
            receive
                .recv_timeout(self.remaining("exchange")?)
                .map_err(|error| match error {
                    RecvTimeoutError::Timeout => self.timeout("exchange"),
                    RecvTimeoutError::Disconnected => {
                        self.io(io::Error::other("plugin worker disconnected"))
                    }
                })?;
        *progress = progress.observe(self.remaining("exchange").is_err(), result.is_err());
        if *progress == Progress::Expired {
            return Err(self.timeout("exchange"));
        }
        result
    }
}

/// A scoped join happens after the owner has reaped or cancelled the child.
fn worker<'scope, 'env: 'scope>(
    scope: &'scope Scope<'scope, 'env>,
    send: mpsc::Sender<Completion>,
    work: impl FnOnce() -> Completion + Send + 'scope,
) -> io::Result<()> {
    Builder::new().spawn_scoped(scope, move || {
        // Cancellation drops the receiver before the remaining pipes close.
        drop(send.send(work()));
    })?;
    Ok(())
}
