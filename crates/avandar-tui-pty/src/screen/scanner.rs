//! Cuts a child's output into pieces the emulator can take whole.
//!
//! Output arrives cut anywhere, and the app may write text or change the size
//! between two reads. So half a character and half a sequence wait here, and
//! the emulator only ever sees complete ones. Titles, clipboard requests,
//! images and hyperlinks stop here too: they are not for the pane's screen.

use avandar_tui_widgets::style::cell_width;

use crate::queries::Question;

/// Longer sequences than this are malformed: the emulator reads at most 32
/// parameters of 5 digits.
const MAX_HELD_BYTES: usize = 256;

/// Fills the last column where a wide character did not fit. Unicode reserves
/// it as never being text.
pub const FILLER: char = '\u{10fffe}';

/// One printable cell inside vt100. Readers see U+FFFD.
pub(super) const REPLACEMENT: char = '\u{fdd0}';

const ESCAPE: u8 = 0x1b;
const CANCEL: u8 = 0x18;
const SUBSTITUTE: u8 = 0x1a;
const BELL: u8 = 0x07;

/// Something whole from a child's output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Piece {
    /// Narrow text, control characters and sequences.
    Output(Vec<u8>),
    /// A character of two cells, which may not fit in its row.
    WideCharacter(char),
    /// A `CSI` sequence that makes the emulator repeat a step `count` times,
    /// however large: `@`, `L` or `T`. Zero stands for no count, which means
    /// one.
    Counted { command: u8, count: u16 },
    /// The child asked something. Everything before it was already given.
    Question(Question),
}

/// Where in the output the scanner is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum ScanState {
    /// Between sequences. Holds the first bytes of a character.
    #[default]
    Text,
    /// After `ESC`. Holds the sequence.
    Escape,
    /// After `CSI`. Holds the sequence.
    Control,
    /// After `OSC`. Holds the content.
    SystemCommand,
    /// After `OSC` and `ESC`. Holds the content.
    SystemCommandEnd,
    /// In a string nobody here reads. Holds nothing.
    Ignored,
}

/// Keeps its place between two reads.
#[derive(Default)]
pub(super) struct OutputScanner {
    state: ScanState,
    held: Vec<u8>,
    is_too_long: bool,
    pieces: Vec<Piece>,
    output: Vec<u8>,
}

impl OutputScanner {
    /// The whole pieces that end in `output`, in order.
    pub(super) fn scan(&mut self, output: &[u8]) -> Vec<Piece> {
        for &byte in output {
            self.take_byte(byte);
        }
        self.finish_output();
        std::mem::take(&mut self.pieces)
    }

    fn take_byte(&mut self, byte: u8) {
        match self.state {
            ScanState::Text => self.take_text(byte),
            ScanState::Escape => self.take_escape(byte),
            ScanState::Control => self.take_control(byte),
            ScanState::SystemCommand => self.take_system_command(byte),
            ScanState::SystemCommandEnd if byte == b'\\' => self.finish_system_command(),
            ScanState::SystemCommandEnd => {
                self.start_escape();
                self.take_byte(byte);
            }
            ScanState::Ignored => match byte {
                ESCAPE => self.start_escape(),
                CANCEL | SUBSTITUTE => self.enter(ScanState::Text),
                _ => {}
            },
        }
    }

    fn take_text(&mut self, byte: u8) {
        if self.held.is_empty() && byte.is_ascii() {
            if byte == ESCAPE {
                self.start_escape();
            } else {
                self.output.push(byte);
            }
            return;
        }
        self.held.push(byte);
        match str::from_utf8(&self.held) {
            Ok(text) => {
                let character = text.chars().next();
                self.held.clear();
                if let Some(character) = character {
                    self.put(character);
                }
            }
            Err(error) if error.error_len().is_none() => {}
            Err(_) => self.take_invalid(byte),
        }
    }

    /// The held bytes are no character. The last one may start something new.
    fn take_invalid(&mut self, last_byte: u8) {
        let is_continued = self.held.len() > 1;
        self.held.clear();
        if is_continued {
            self.put(char::REPLACEMENT_CHARACTER);
            self.take_byte(last_byte);
        } else if last_byte > 0x9f {
            // Bytes 0x80 to 0x9f are the old eight-bit control characters.
            self.put(char::REPLACEMENT_CHARACTER);
        }
    }

    fn put(&mut self, character: char) {
        if character == FILLER || character.is_control() {
            return;
        }
        let character = if character == char::REPLACEMENT_CHARACTER {
            REPLACEMENT
        } else {
            character
        };
        match count_columns(character) {
            0 | 1 => {
                let mut buffer = [0; 4];
                self.output
                    .extend_from_slice(character.encode_utf8(&mut buffer).as_bytes());
            }
            2 => {
                self.finish_output();
                self.pieces.push(Piece::WideCharacter(character));
            }
            // One character, a Khmer sign, has three. The emulator has cells
            // for two.
            _ => self.put(char::REPLACEMENT_CHARACTER),
        }
    }

    fn take_escape(&mut self, byte: u8) {
        let is_first = self.held.len() == 1;
        match byte {
            ESCAPE => self.start_escape(),
            CANCEL | SUBSTITUTE => self.enter(ScanState::Text),
            b'[' if is_first => {
                self.hold(byte);
                self.state = ScanState::Control;
            }
            b']' if is_first => self.enter(ScanState::SystemCommand),
            b'P' | b'X' | b'^' | b'_' if is_first => self.enter(ScanState::Ignored),
            0x20..=0x2f => self.hold(byte),
            0x30..=0x7e => self.finish_sequence(byte),
            _ => self.put_control(byte),
        }
    }

    fn take_control(&mut self, byte: u8) {
        match byte {
            ESCAPE => self.start_escape(),
            CANCEL | SUBSTITUTE => self.enter(ScanState::Text),
            0x20..=0x3f => self.hold(byte),
            0x40..=0x7e => {
                let parameters = self.held.get(2..).unwrap_or_default();
                match Question::from_control_sequence(parameters, byte) {
                    Some(question) => self.ask(question),
                    None => self.finish_control(byte),
                }
            }
            _ => self.put_control(byte),
        }
    }

    fn take_system_command(&mut self, byte: u8) {
        match byte {
            BELL => self.finish_system_command(),
            ESCAPE => self.state = ScanState::SystemCommandEnd,
            CANCEL | SUBSTITUTE => self.enter(ScanState::Text),
            _ => self.hold(byte),
        }
    }

    fn finish_system_command(&mut self) {
        match Question::from_system_command(&self.held) {
            Some(question) if !self.is_too_long => self.ask(question),
            _ => self.enter(ScanState::Text),
        }
    }

    fn ask(&mut self, question: Question) {
        self.finish_output();
        self.pieces.push(Piece::Question(question));
        self.enter(ScanState::Text);
    }

    /// Control characters inside a sequence act at once, as in any terminal.
    fn put_control(&mut self, byte: u8) {
        if byte < 0x20 {
            self.output.push(byte);
        }
    }

    fn hold(&mut self, byte: u8) {
        if self.held.len() < MAX_HELD_BYTES {
            self.held.push(byte);
        } else {
            self.is_too_long = true;
        }
    }

    fn start_escape(&mut self) {
        self.enter(ScanState::Escape);
        self.hold(ESCAPE);
    }

    /// Sets a counted sequence apart, because only the emulator's owner knows
    /// how large a count can matter.
    fn finish_control(&mut self, final_byte: u8) {
        let parameters = self.held.get(2..).unwrap_or_default();
        match read_count(parameters) {
            Some(count) if !self.is_too_long && matches!(final_byte, b'@' | b'L' | b'T') => {
                self.finish_output();
                self.pieces.push(Piece::Counted {
                    command: final_byte,
                    count,
                });
                self.enter(ScanState::Text);
            }
            _ => self.finish_sequence(final_byte),
        }
    }

    fn finish_sequence(&mut self, final_byte: u8) {
        if !self.is_too_long {
            self.output.append(&mut self.held);
            self.output.push(final_byte);
        }
        self.enter(ScanState::Text);
    }

    fn enter(&mut self, state: ScanState) {
        self.state = state;
        self.held.clear();
        self.is_too_long = false;
    }

    fn finish_output(&mut self) {
        if !self.output.is_empty() {
            self.pieces
                .push(Piece::Output(std::mem::take(&mut self.output)));
        }
    }
}

/// The first parameter, read as the emulator reads it: the only one a count
/// comes from, never above `u16::MAX`. `None` when the sequence has a private
/// marker or an intermediate byte, which makes it another command.
fn read_count(parameters: &[u8]) -> Option<u16> {
    if !parameters.iter().all(|byte| (b'0'..=b';').contains(byte)) {
        return None;
    }
    let first = parameters.split(|byte| matches!(byte, b':' | b';')).next();
    Some(
        first
            .unwrap_or_default()
            .iter()
            .fold(0, |count: u16, digit| {
                count
                    .saturating_mul(10)
                    .saturating_add(u16::from(digit - b'0'))
            }),
    )
}

/// The columns the emulator gives `character`. The width ratatui counts for a
/// half-width sound mark includes a letter before it, and here there is none.
fn count_columns(character: char) -> usize {
    match character {
        '\u{ff9e}' | '\u{ff9f}' => 1,
        _ => cell_width(character.encode_utf8(&mut [0; 4])),
    }
}

#[cfg(test)]
mod tests;
