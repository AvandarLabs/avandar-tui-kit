//! The console's input mode, which stands in for both the line settings and the
//! modes of a terminal.

use std::io;

use crossterm_winapi::{Console, ConsoleMode, Handle};

use super::{LineSettings, TerminalAnswers};

const ENABLE_LINE_INPUT: u32 = 0x0002;
const ENABLE_ECHO_INPUT: u32 = 0x0004;

/// The console's input mode, to compare before and after.
pub fn read_line_settings() -> io::Result<LineSettings> {
    let mode = ConsoleMode::from(Handle::current_in_handle()?).mode()?;
    Ok(LineSettings {
        is_echo: mode & ENABLE_ECHO_INPUT != 0,
        is_line_mode: mode & ENABLE_LINE_INPUT != 0,
        every_setting: format!("{mode:#06x}"),
    })
}

/// Counts half the input records. A plain key has two, a press and a release,
/// and Ctrl+Q has two more for Ctrl.
pub fn count_typed_keys() -> io::Result<u64> {
    let console = Console::from(Handle::current_in_handle()?);
    Ok(u64::from(console.number_of_console_input_events()? / 2))
}

/// Answers nothing: the console has no modes to be asked about.
#[expect(
    clippy::unnecessary_wraps,
    reason = "matches the other platforms, where asking can fail"
)]
pub fn ask_terminal() -> io::Result<TerminalAnswers> {
    Ok(TerminalAnswers::default())
}
