//! Questions to the controlling terminal, with nothing else reading it.

use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::time::{Duration, Instant};

use rustix::termios::{
    LocalModes, OptionalActions, SpecialCodeIndex, Termios, tcgetattr, tcsetattr,
};

use super::{LineSettings, TerminalAnswers};

/// Everything the guard sets, and the mouse mode that nothing here sets.
const MODES: [u16; 8] = [25, 1000, 1002, 1003, 1004, 1006, 1049, 2004];
/// Every terminal answers this one, so its answer ends the wait.
const LAST_QUESTION: &str = "\x1b[c";
const LONGEST_WAIT: Duration = Duration::from_secs(10);

/// The line settings of the controlling terminal, to compare before and after.
pub fn read_line_settings() -> io::Result<LineSettings> {
    let settings = tcgetattr(open_terminal()?)?;
    // The system's own mark for input it still has to look at again.
    let local_modes = settings.local_modes - LocalModes::PENDIN;
    Ok(LineSettings {
        is_echo: local_modes.contains(LocalModes::ECHO),
        is_line_mode: local_modes.contains(LocalModes::ICANON),
        every_setting: format!(
            "{:?} {:?} {:?} {:?}",
            settings.input_modes, settings.output_modes, settings.control_modes, local_modes
        ),
    })
}

/// Counts bytes. A key can be more than one: with keyboard flags on, Ctrl+Q is
/// eight.
pub fn count_typed_keys() -> io::Result<u64> {
    Ok(rustix::io::ioctl_fionread(open_terminal()?)?)
}

/// Asks the controlling terminal which modes and keyboard flags are on.
pub fn ask_terminal() -> io::Result<TerminalAnswers> {
    let mut terminal = open_terminal()?;
    let previous_settings = tcgetattr(&terminal)?;
    tcsetattr(
        &terminal,
        OptionalActions::Now,
        &create_reply_settings(&previous_settings),
    )?;
    let reply = ask_and_read(&mut terminal);
    tcsetattr(&terminal, OptionalActions::Now, &previous_settings)?;
    Ok(parse_reply(&reply?))
}

fn open_terminal() -> io::Result<File> {
    OpenOptions::new().read(true).write(true).open("/dev/tty")
}

/// Raw, and a read returns after a tenth of a second with nothing to read.
fn create_reply_settings(settings: &Termios) -> Termios {
    let mut settings = settings.clone();
    settings.make_raw();
    settings.special_codes[SpecialCodeIndex::VMIN] = 0;
    settings.special_codes[SpecialCodeIndex::VTIME] = 1;
    settings
}

fn ask_and_read(terminal: &mut File) -> io::Result<String> {
    let questions = MODES.map(|mode| format!("\x1b[?{mode}$p")).concat();
    terminal.write_all(format!("{questions}\x1b[?u{LAST_QUESTION}").as_bytes())?;
    let deadline = Instant::now() + LONGEST_WAIT;
    let mut reply = Vec::new();
    while Instant::now() < deadline {
        let mut buffer = [0; 1024];
        let num_read = terminal.read(&mut buffer)?;
        reply.extend_from_slice(&buffer[..num_read]);
        let text = String::from_utf8_lossy(&reply);
        if list_answers(&text).any(|answer| answer.ends_with('c')) {
            return Ok(text.into_owned());
        }
    }
    Err(io::Error::other("the terminal did not say what it is"))
}

/// The answers in `reply`, each without its `ESC [ ?`.
fn list_answers(reply: &str) -> impl Iterator<Item = &str> {
    reply.split("\x1b[?").skip(1)
}

fn parse_reply(reply: &str) -> TerminalAnswers {
    list_answers(reply).fold(TerminalAnswers::default(), |mut answers, answer| {
        if let Some((mode, state)) = answer
            .strip_suffix("$y")
            .and_then(|numbers| numbers.split_once(';'))
        {
            let mode = mode.parse().ok().filter(|mode| MODES.contains(mode));
            answers.modes.extend(mode.zip(state.parse().ok()));
        } else if let Some(flags) = answer.strip_suffix('u') {
            answers.keyboard_flags = flags.parse().ok();
        }
        answers
    })
}
