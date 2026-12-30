//! Scripted daemon transport for the response tests.
//!
//! [`ScriptedReader`] replays a fixed sequence of byte chunks and retryable
//! read-timeout ticks, so the parent test module and its `edge_cases`,
//! `reader_writes`, and `flush_ordering` submodules can model a socket read
//! timeout without a real socket.

use std::{
    collections::VecDeque,
    io::{self, Read},
    time::Duration,
};

/// One scripted answer from the reader.
pub(crate) enum Script {
    /// A retryable error after a delay, modelling a socket read timeout.
    Tick(io::ErrorKind, Duration),
    /// Bytes handed to the reader.
    Bytes(Vec<u8>),
}

/// A reader that replays a fixed sequence of ticks and byte chunks.
pub(crate) struct ScriptedReader {
    /// Remaining steps.
    steps: VecDeque<Script>,
    /// Bytes of the current chunk not yet returned.
    current: Vec<u8>,
    /// Offset of the next unread byte in `current`.
    offset: usize,
}

impl ScriptedReader {
    /// Builds a reader that replays `steps`.
    pub(crate) fn new(steps: impl IntoIterator<Item = Script>) -> Self {
        Self {
            steps: steps.into_iter().collect(),
            current: Vec::new(),
            offset: 0,
        }
    }

    /// Copies the next slice of the current chunk into `buf`.
    fn read_current(&mut self, buf: &mut [u8]) -> usize {
        let remaining = self.current.get(self.offset..).unwrap_or_default();
        let count = buf.len().min(remaining.len());
        if count == 0 {
            return 0;
        }
        let Some(target) = buf.get_mut(..count) else {
            return 0;
        };
        let Some(source) = remaining.get(..count) else {
            return 0;
        };
        target.copy_from_slice(source);
        self.offset += count;
        if self.offset == self.current.len() {
            self.current.clear();
            self.offset = 0;
        }
        count
    }
}

impl Read for ScriptedReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.offset < self.current.len() {
            return Ok(self.read_current(buf));
        }
        match self.steps.pop_front() {
            Some(Script::Tick(kind, delay)) => {
                std::thread::sleep(delay);
                Err(io::Error::new(kind, "scripted tick"))
            }
            Some(Script::Bytes(bytes)) if bytes.is_empty() => Ok(0),
            Some(Script::Bytes(bytes)) => {
                self.current = bytes;
                self.offset = 0;
                Ok(self.read_current(buf))
            }
            None => Ok(0),
        }
    }
}
