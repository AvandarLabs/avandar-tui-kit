//! The answer to a background query, key by key.
//!
//! crossterm turns the answer into Alt+`]`, or Esc and `]` when the bytes came
//! apart, then `11;rgb:` and three channels, then Ctrl+G, or Alt+`\`, or Esc and
//! `\`.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::BackgroundColor;

const PREFIX: &[u8] = b"11;rgb:";

/// The longest channels are `ffff/ffff/ffff`. What is longer is no color, and
/// need not be kept.
const MAX_CHANNELS_LENGTH: usize = 32;

/// How much of an answer has arrived.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Progress {
    /// Nothing.
    Nothing,
    /// Esc, which may be a person's.
    Escape,
    /// The start and this many characters of [`PREFIX`].
    Prefix(usize),
    /// The whole prefix, so that this is an answer, and what came of the
    /// channels. `is_ending` after an Esc.
    Channels { text: String, is_ending: bool },
    /// All of it.
    Complete(Option<BackgroundColor>),
}

impl Progress {
    /// Whether the keys so far cannot be a person's.
    pub const fn is_answer(&self) -> bool {
        matches!(self, Self::Channels { .. } | Self::Complete(_))
    }

    /// The progress after a pressed key, or `None` for a key that is no part of
    /// an answer.
    pub fn advance(self, key: &KeyEvent) -> Option<Self> {
        let character = key_to_plain_character(key);
        match self {
            Self::Nothing if is_escape(key) => Some(Self::Escape),
            Self::Nothing if is_alt_with(key, ']') => Some(Self::Prefix(0)),
            Self::Escape if character == Some(']') => Some(Self::Prefix(0)),
            Self::Prefix(length) if character == Some(char::from(PREFIX[length])) => {
                Some(if length + 1 == PREFIX.len() {
                    Self::Channels {
                        text: String::new(),
                        is_ending: false,
                    }
                } else {
                    Self::Prefix(length + 1)
                })
            }
            Self::Channels { text, is_ending } => advance_channels(text, is_ending, key),
            _ => None,
        }
    }
}

fn advance_channels(mut text: String, is_ending: bool, key: &KeyEvent) -> Option<Progress> {
    let character = key_to_plain_character(key);
    let is_bell = key.code == KeyCode::Char('g') && key.modifiers == KeyModifiers::CONTROL;
    let is_end = if is_ending {
        character == Some('\\')
    } else {
        is_bell || is_alt_with(key, '\\')
    };
    if is_end {
        return Some(Progress::Complete(parse_channels(&text)));
    }
    let is_ending = !is_ending && is_escape(key);
    if !is_ending {
        let character = character?;
        if text.len() < MAX_CHANNELS_LENGTH {
            text.push(character);
        }
    }
    Some(Progress::Channels { text, is_ending })
}

/// The character of a key. Some keyboards need Shift for one.
fn key_to_plain_character(key: &KeyEvent) -> Option<char> {
    match key.code {
        KeyCode::Char(character) if (key.modifiers - KeyModifiers::SHIFT).is_empty() => {
            Some(character)
        }
        _ => None,
    }
}

fn is_escape(key: &KeyEvent) -> bool {
    key.code == KeyCode::Esc && key.modifiers.is_empty()
}

fn is_alt_with(key: &KeyEvent, character: char) -> bool {
    key.code == KeyCode::Char(character) && key.modifiers == KeyModifiers::ALT
}

/// Reads `rr/gg/bb` with one to four hex digits for each channel.
fn parse_channels(text: &str) -> Option<BackgroundColor> {
    let mut channels = text.split('/').map(parse_channel);
    let color = BackgroundColor {
        red: channels.next()??,
        green: channels.next()??,
        blue: channels.next()??,
    };
    channels.next().is_none().then_some(color)
}

/// A channel in 8 bits, scaled by its own width: `f` is as full as `ffff`.
fn parse_channel(digits: &str) -> Option<u8> {
    let num_digits = u32::try_from(digits.len()).ok()?;
    if !(1..=4).contains(&num_digits) || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(digits, 16).ok()?;
    let max_value = (1 << (4 * num_digits)) - 1;
    u8::try_from((value * 255 + max_value / 2) / max_value).ok()
}
