//! The system's clipboard tools: programs that read the text from their input.

use std::io::{self, ErrorKind, Write};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use super::osc52::encode_base64;
use super::{ClipboardRoute, RouteFailureKind};

/// How often a tool is looked at while it runs. The standard library has no
/// wait with a limit.
const LOOK_INTERVAL: Duration = Duration::from_millis(5);

/// Reads the base64 of UTF-8 text from its input, and makes that text, as one
/// value, the clipboard's. The text is never part of the command.
const POWERSHELL_SCRIPT: &str = "$ErrorActionPreference = 'Stop'; try { Set-Clipboard -Value \
    ([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String([Console]::In.ReadToEnd()))) \
    } catch { exit 1 }";

/// A program that sets the clipboard to what it reads.
pub(super) struct Tool {
    command: Command,
    encoding: Encoding,
}

/// The tool of a route. `None` for OSC 52, which needs none.
pub(super) fn find_tool(route: ClipboardRoute) -> Option<Tool> {
    let mut command = Command::new(route.name());
    match route {
        // Without a locale it reads the text as Mac OS Roman.
        ClipboardRoute::Pbcopy => command.env("LC_ALL", "en_US.UTF-8"),
        ClipboardRoute::WlCopy => &mut command,
        // Under PowerShell 7, its module path would keep 5.1 from loading
        // Set-Clipboard.
        ClipboardRoute::PowerShell => command
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                POWERSHELL_SCRIPT,
            ])
            .env_remove("PSModulePath"),
        ClipboardRoute::Xclip => command.args(["-selection", "clipboard", "-in"]),
        ClipboardRoute::Xsel => command.args(["--clipboard", "--input"]),
        ClipboardRoute::Osc52(_) => return None,
    };
    let encoding = if route == ClipboardRoute::PowerShell {
        Encoding::Base64
    } else {
        Encoding::Utf8
    };
    Some(Tool::new(command, encoding))
}

/// How a tool wants its text.
#[derive(Debug, Clone, Copy)]
pub(super) enum Encoding {
    Utf8,
    /// Base64, so that no code page between the app and PowerShell reads the
    /// text, which becomes one Windows text value.
    Base64,
}

impl Encoding {
    /// The bytes for the tool's input. A Windows text value ends at its first
    /// NUL, so a text with one is refused rather than cut short.
    fn encode(self, text: &str) -> io::Result<Vec<u8>> {
        match self {
            Self::Utf8 => Ok(text.as_bytes().to_vec()),
            Self::Base64 if text.contains('\0') => Err(io::Error::new(
                ErrorKind::InvalidData,
                "a Windows text value cannot hold a NUL character",
            )),
            Self::Base64 => Ok(encode_base64(text.as_bytes()).into_bytes()),
        }
    }
}

impl Tool {
    pub const fn new(command: Command, encoding: Encoding) -> Self {
        Self { command, encoding }
    }

    #[cfg(test)]
    pub const fn command(&self) -> &Command {
        &self.command
    }

    /// The same tool with another program in the place of its own.
    #[cfg(test)]
    pub fn with_command(mut self, command: Command) -> Self {
        self.command = command;
        self
    }

    /// Gives the tool `text`, and waits until it has ended.
    pub fn copy(mut self, text: &str, timeout: Duration) -> Result<(), RouteFailureKind> {
        // Before anything starts: a text that cannot be carried starts nothing.
        let input = self.encoding.encode(text).map_err(to_failure)?;
        // xclip leaves a process behind that would keep these streams open.
        let spawned = self
            .command
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        let mut child = spawned.map_err(to_failure)?;
        let started_at = Instant::now();
        let written = write_on_thread(&mut child, input)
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
