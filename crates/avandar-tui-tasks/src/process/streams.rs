//! The threads that read what a child writes, and the one that writes what it
//! reads.

use std::{
    io::{self, ErrorKind, Read, Write},
    sync::{Arc, mpsc},
};

use super::{
    board::Board,
    capture::LineSplitter,
    output::ProcessStream,
    settings::{ProcessSettings, StreamMode},
};
use crate::worker::Worker;

/// How much is read at once.
const CHUNK_LENGTH: usize = 8_192;

type Work = Box<dyn FnOnce() + Send>;

/// A thread that waits for its work. When it gets none, it ends.
///
/// Every thread of a run is started like this before the child is, so a child
/// is never left without one.
pub struct IdleThread(mpsc::Sender<Work>);

impl IdleThread {
    /// Starts a thread called `name` that waits for its work.
    pub fn start(name: &str) -> io::Result<Self> {
        let (sender, receiver) = mpsc::channel::<Work>();
        Worker::start(name, move |_| {
            if let Ok(work) = receiver.recv() {
                work();
            }
        })?;
        Ok(Self(sender))
    }

    /// Hands the thread its work.
    pub fn give(self, work: impl FnOnce() + Send + 'static) {
        drop(self.0.send(Box::new(work)));
    }
}

/// The thread that will read one output of a child.
pub struct Reader {
    thread: IdleThread,
    stream: ProcessStream,
    /// `None` for a captured stream, which is not split into lines.
    line_limit: Option<usize>,
}

impl Reader {
    /// `None` for an output that is not connected.
    pub fn start(stream: ProcessStream, settings: &ProcessSettings) -> io::Result<Option<Self>> {
        let (name, mode) = match stream {
            ProcessStream::Stdout => ("tasks-stdout", settings.stdout),
            ProcessStream::Stderr => ("tasks-stderr", settings.stderr),
        };
        let line_limit = match mode {
            StreamMode::Capture => None,
            StreamMode::Lines => Some(settings.line_limit),
            StreamMode::Discard => return Ok(None),
        };
        let thread = IdleThread::start(name)?;
        Ok(Some(Self {
            thread,
            stream,
            line_limit,
        }))
    }

    /// Reads `source` to its end, all the time and whatever is kept of it, so
    /// the child never waits for the app.
    pub fn read(self, source: Box<dyn Read + Send>, board: Arc<Board>) {
        let Self {
            thread,
            stream,
            line_limit,
        } = self;
        thread.give(move || {
            let result = match line_limit {
                Some(line_limit) => read_lines(source, stream, line_limit, &board),
                None => read_chunks(source, |chunk| board.keep_bytes(stream, chunk)),
            };
            board.end_stream(stream, result.err());
        });
    }
}

fn read_lines(
    source: Box<dyn Read + Send>,
    stream: ProcessStream,
    line_limit: usize,
    board: &Board,
) -> io::Result<()> {
    let mut splitter = LineSplitter::new(line_limit);
    let result = read_chunks(source, |chunk| {
        board.keep_lines(stream, splitter.push(chunk));
    });
    board.keep_lines(stream, splitter.finish().into_iter().collect());
    result
}

/// Writes the child's input and closes it. A child may close it early, and
/// that is no error.
pub fn write_input(mut input: Box<dyn Write + Send>, bytes: &[u8]) {
    drop(input.write_all(bytes));
}

fn read_chunks(mut source: Box<dyn Read + Send>, mut take: impl FnMut(&[u8])) -> io::Result<()> {
    let mut chunk = [0; CHUNK_LENGTH];
    loop {
        match source.read(&mut chunk) {
            Ok(0) => return Ok(()),
            Ok(length) => take(&chunk[..length]),
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
}
