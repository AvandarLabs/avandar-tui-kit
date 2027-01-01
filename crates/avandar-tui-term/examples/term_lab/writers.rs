//! Writers that watch or disturb what goes to the terminal.

use std::io::{self, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::json;

use super::log::record_if_open;

/// Logs what it passes on, one record for everything up to a flush.
pub struct LoggedWriter<W> {
    inner: W,
    /// Who writes, or nothing to log nothing.
    name: Option<&'static str>,
    unlogged_bytes: Vec<u8>,
}

impl<W: Write> LoggedWriter<W> {
    /// Logs `inner`'s output under `name`.
    pub const fn new(inner: W, name: Option<&'static str>) -> Self {
        Self {
            inner,
            name,
            unlogged_bytes: Vec::new(),
        }
    }
}

impl<W: Write> Write for LoggedWriter<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let num_written = self.inner.write(bytes)?;
        if self.name.is_some() {
            self.unlogged_bytes.extend_from_slice(&bytes[..num_written]);
        }
        Ok(num_written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()?;
        if !self.unlogged_bytes.is_empty() {
            let bytes = std::mem::take(&mut self.unlogged_bytes);
            let text = String::from_utf8_lossy(&bytes);
            record_if_open(&json!({"kind": "output", "writer": self.name, "text": text}));
        }
        Ok(())
    }
}

/// Fails exactly one write: the first one after some bytes were written.
pub struct FailingWriter<W> {
    inner: W,
    /// The bytes it waits for, or nothing once it has failed.
    awaited_bytes: Option<&'static [u8]>,
    written_bytes: Vec<u8>,
}

impl<W: Write> FailingWriter<W> {
    /// Fails the write that follows `awaited_bytes`, if any are given.
    pub const fn new(inner: W, awaited_bytes: Option<&'static [u8]>) -> Self {
        Self {
            inner,
            awaited_bytes,
            written_bytes: Vec::new(),
        }
    }
}

impl<W: Write> Write for FailingWriter<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self
            .awaited_bytes
            .is_some_and(|awaited_bytes| self.written_bytes.ends_with(awaited_bytes))
        {
            self.awaited_bytes = None;
            return Err(io::Error::other("the writer was told to fail"));
        }
        let num_written = self.inner.write(bytes)?;
        if self.awaited_bytes.is_some() {
            self.written_bytes.extend_from_slice(&bytes[..num_written]);
        }
        Ok(num_written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

/// Runs a function in the middle of an escape sequence, once for each time it
/// is asked to: the worst place for another thread to print.
pub struct InterruptedWriter<W> {
    inner: W,
    interrupt: fn(),
    is_interrupt_due: Arc<AtomicBool>,
}

impl<W: Write> InterruptedWriter<W> {
    /// Runs `interrupt` in a sequence whenever `is_interrupt_due` is set.
    pub const fn new(inner: W, interrupt: fn(), is_interrupt_due: Arc<AtomicBool>) -> Self {
        Self {
            inner,
            interrupt,
            is_interrupt_due,
        }
    }
}

impl<W: Write> Write for InterruptedWriter<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let num_written = self.inner.write(bytes)?;
        if bytes[..num_written].ends_with(b"\x1b[")
            && self.is_interrupt_due.swap(false, Ordering::SeqCst)
        {
            self.inner.flush()?;
            (self.interrupt)();
        }
        Ok(num_written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}
