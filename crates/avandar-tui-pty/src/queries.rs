//! The questions a program asks its terminal, and their answers.

use ratatui::{layout::Position, style::Color};

/// The colors to report to a child. Only [`Color::Rgb`] can be reported: a
/// question about any other value goes unanswered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PaneColors {
    /// The answer to `OSC 10 ; ?`.
    pub foreground: Option<Color>,
    /// The answer to `OSC 11 ; ?`.
    pub background: Option<Color>,
}

/// A question the pane answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Question {
    CursorPosition,
    DeviceAttributes,
    Foreground,
    Background,
}

impl Question {
    /// The question a `CSI` sequence with these parameters asks.
    pub const fn from_control_sequence(parameters: &[u8], final_byte: u8) -> Option<Self> {
        match (parameters, final_byte) {
            (b"6", b'n') => Some(Self::CursorPosition),
            (b"" | b"0", b'c') => Some(Self::DeviceAttributes),
            _ => None,
        }
    }

    /// The question an `OSC` sequence with this content asks.
    pub const fn from_system_command(content: &[u8]) -> Option<Self> {
        match content {
            b"10;?" => Some(Self::Foreground),
            b"11;?" => Some(Self::Background),
            _ => None,
        }
    }

    /// The bytes that answer it. `None` when there is nothing true to say.
    pub fn to_reply(self, cursor: Position, colors: PaneColors) -> Option<Vec<u8>> {
        let reply = match self {
            Self::CursorPosition => format!(
                "\x1b[{};{}R",
                u32::from(cursor.y) + 1,
                u32::from(cursor.x) + 1
            ),
            Self::DeviceAttributes => "\x1b[?62;c".to_owned(),
            Self::Foreground => build_color_reply(10, colors.foreground)?,
            Self::Background => build_color_reply(11, colors.background)?,
        };
        Some(reply.into_bytes())
    }
}

fn build_color_reply(number: u8, color: Option<Color>) -> Option<String> {
    let Some(Color::Rgb(red, green, blue)) = color else {
        return None;
    };
    Some(format!(
        "\x1b]{number};rgb:{red:02x}{red:02x}/{green:02x}{green:02x}/{blue:02x}{blue:02x}\x1b\\"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORIGIN: Position = Position::ORIGIN;

    fn reply(question: Question, colors: PaneColors) -> Option<String> {
        let bytes = question.to_reply(Position::new(4, 2), colors)?;
        Some(String::from_utf8(bytes).expect("replies are text"))
    }

    #[test]
    fn position_and_device_are_always_answered() {
        let colors = PaneColors::default();

        assert_eq!(
            reply(Question::CursorPosition, colors).as_deref(),
            Some("\x1b[3;5R")
        );
        assert_eq!(
            reply(Question::DeviceAttributes, colors).as_deref(),
            Some("\x1b[?62;c")
        );
    }

    #[test]
    fn only_a_known_color_is_reported() {
        let colors = PaneColors {
            foreground: Some(Color::Rgb(255, 0, 171)),
            background: Some(Color::Black),
        };

        assert_eq!(
            reply(Question::Foreground, colors).as_deref(),
            Some("\x1b]10;rgb:ffff/0000/abab\x1b\\")
        );
        assert_eq!(reply(Question::Background, colors), None);
        assert_eq!(
            Question::Background.to_reply(ORIGIN, PaneColors::default()),
            None
        );
    }

    #[test]
    fn a_question_is_recognized_by_its_exact_form() {
        assert_eq!(
            Question::from_control_sequence(b"0", b'c'),
            Some(Question::DeviceAttributes)
        );
        assert_eq!(Question::from_control_sequence(b"?6", b'n'), None);
        assert_eq!(Question::from_control_sequence(b"5", b'n'), None);
        assert_eq!(Question::from_control_sequence(b">", b'c'), None);
        assert_eq!(Question::from_system_command(b"10;red"), None);
        assert_eq!(Question::from_system_command(b"12;?"), None);
    }
}
