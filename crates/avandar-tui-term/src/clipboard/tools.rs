//! The system's clipboard tools: programs that read the text from their input.

use std::io::{self, ErrorKind, Write};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use super::{ClipboardRoute, RouteFailureKind};

/// How often a tool is looked at while it runs. The standard library has no
/// wait with a limit.
const LOOK_INTERVAL: Duration = Duration::from_millis(5);

/// A program that sets the clipboard to what it reads.
pub(super) struct Tool {
    command: Command,
    encode: fn(&str) -> Vec<u8>,
}

/// The tool of a route. `None` for OSC 52, which needs none.
pub(super) fn find_tool(route: ClipboardRoute) -> Option<Tool> {
    let mut command = Command::new(route.name());
    match route {
        // Without a locale it reads the text as Mac OS Roman.
        ClipboardRoute::Pbcopy => command.env("LC_ALL", "en_US.UTF-8"),
        ClipboardRoute::WlCopy | ClipboardRoute::ClipExe => &mut command,
        ClipboardRoute::Xclip => command.args(["-selection", "clipboard", "-in"]),
        ClipboardRoute::Xsel => command.args(["--clipboard", "--input"]),
        ClipboardRoute::Osc52(_) => return None,
    };
    let encode = if route == ClipboardRoute::ClipExe {
        encode_utf16
    } else {
        encode_utf8
    };
    Some(Tool::new(command, encode))
}

pub(super) fn encode_utf8(text: &str) -> Vec<u8> {
    text.as_bytes().to_vec()
}

/// UTF-16, low byte first, which is what Windows itself uses, after its byte
/// order mark. Without the mark `clip.exe` can take a short text for another
/// encoding.
pub(super) fn encode_utf16(text: &str) -> Vec<u8> {
    let mut bytes = vec![0xff, 0xfe];
    bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    bytes
}

impl Tool {
    pub const fn new(command: Command, encode: fn(&str) -> Vec<u8>) -> Self {
        Self { command, encode }
    }

    /// Gives the tool `text`, and waits until it has ended.
    pub fn copy(mut self, text: &str, timeout: Duration) -> Result<(), RouteFailureKind> {
        // xclip leaves a process behind that would keep these streams open.
        let spawned = self
            .command
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        let mut child = spawned.map_err(to_failure)?;
        let started_at = Instant::now();
        let written = write_on_thread(&mut child, (self.encode)(text))
            .inspect_err(|_| {
                // A tool that never gets its text is not left behind.
                let _ = child.kill();
                let _ = child.wait();
            })
            .map_err(to_failure)?;
        let status = wait_for_child(&mut child, timeout).map_err(to_failure)?;
        let status = status.ok_or(RouteFailureKind::TimedOut)?;
        if !status.success() {
            return Err(RouteFailureKind::Exit {
                code: status.code(),
            });
        }
        // A tool that ended well has to have taken all of it.
        written
            .recv_timeout(timeout.saturating_sub(started_at.elapsed()))
            .map_err(|_| RouteFailureKind::TimedOut)?
            .map_err(to_failure)
    }
}

fn to_failure(source: io::Error) -> RouteFailureKind {
    if source.kind() == ErrorKind::NotFound {
        RouteFailureKind::NotInstalled
    } else {
        RouteFailureKind::Failed { source }
    }
}

/// Writes from a thread of its own, because a tool that reads nothing would
/// hold the writer for as long as it runs.
fn write_on_thread(
    child: &mut Child,
    bytes: Vec<u8>,
) -> io::Result<mpsc::Receiver<io::Result<()>>> {
    let mut input = child
        .stdin
        .take()
        .ok_or_else(|| io::Error::other("the tool has no input"))?;
    let (sender, receiver) = mpsc::channel();
    thread::Builder::new()
        .name("clipboard".to_owned())
        .spawn(move || {
            let result = input.write_all(&bytes);
            // The end of the input is what tells the tool that this is all.
            drop(input);
            let _ = sender.send(result);
        })?;
    Ok(receiver)
}

/// Waits until `child` ends. After `timeout` it is ended and collected, and the
/// result is `None`.
pub(super) fn wait_for_child(
    child: &mut Child,
    timeout: Duration,
) -> io::Result<Option<ExitStatus>> {
    let started_at = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }
        let remaining = timeout.saturating_sub(started_at.elapsed());
        if remaining.is_zero() {
            child.kill()?;
            child.wait()?;
            return Ok(None);
        }
        thread::sleep(remaining.min(LOOK_INTERVAL));
    }
}
