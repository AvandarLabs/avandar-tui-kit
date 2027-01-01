//! The log of the process: flushed, numbered JSON lines.
//!
//! It is one value for the whole process because the panic hook and the app's
//! own step, which are plain functions, write to it too.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};

use serde_json::{Value, json};

static LOG: OnceLock<Log> = OnceLock::new();

/// A log that a supervisor and its child append to in turn.
#[derive(Debug)]
pub struct Log {
    process: &'static str,
    path: PathBuf,
    state: Mutex<LogState>,
}

#[derive(Debug)]
struct LogState {
    file: File,
    sequence: u64,
}

/// Opens the log of this process, which names itself in every record.
pub fn open(path: &Path, process: &'static str, should_clear: bool) -> io::Result<&'static Log> {
    if should_clear {
        File::create(path)?;
    }
    let log = Log {
        process,
        path: path.to_owned(),
        state: Mutex::new(LogState {
            file: OpenOptions::new().append(true).create(true).open(path)?,
            sequence: 0,
        }),
    };
    Ok(LOG.get_or_init(|| log))
}

/// Records `value` if the log was opened, for code that has no log at hand. A
/// log that cannot be written is not worth a second failure.
pub fn record_if_open(value: &Value) {
    if let Some(log) = LOG.get() {
        let _ = log.record(value.clone());
    }
}

impl Log {
    /// Appends one record and flushes it, so that a harness can follow along.
    pub fn record(&self, mut value: Value) -> io::Result<()> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.sequence += 1;
        value["process"] = json!(self.process);
        value["sequence"] = json!(state.sequence);
        let mut line = serde_json::to_vec(&value)?;
        line.push(b'\n');
        // One write, so that a record is never read in half.
        state.file.write_all(&line)
    }

    /// Records that every mode is on and the first frame is drawn, then makes
    /// the file a harness waits for before it sends any input.
    pub fn record_ready(&self) -> io::Result<()> {
        self.record(json!({"kind": "ready"}))?;
        std::fs::write(self.path_with(".ready"), b"ready\n")
    }

    /// The log's path with something added to its name.
    pub fn path_with(&self, suffix: &str) -> PathBuf {
        let mut path = self.path.clone().into_os_string();
        path.push(suffix);
        path.into()
    }
}
