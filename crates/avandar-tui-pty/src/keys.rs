//! What a terminal sends for a key.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::PaneModes;

const ESCAPE: u8 = 0x1b;

/// The bytes a terminal sends for `key`. `None` for a key release and for a
/// key that has no bytes. The app can then handle the key itself.
#[must_use]
pub fn key_to_bytes(key: &KeyEvent, modes: PaneModes) -> Option<Vec<u8>> {
    encode_key(key, modes, cfg!(windows))
}

/// `is_altgr_reported` says that the platform reports AltGr as Control with
/// Alt, as Windows does.
fn encode_key(key: &KeyEvent, modes: PaneModes, is_altgr_reported: bool) -> Option<Vec<u8>> {
    let app_modifiers = KeyModifiers::SUPER | KeyModifiers::HYPER | KeyModifiers::META;
    if key.kind == KeyEventKind::Release || key.modifiers.intersects(app_modifiers) {
        return None;
    }
    let held_modifiers = key.modifiers;
    let has_alt = held_modifiers.contains(KeyModifiers::ALT);
    match key.code {
        KeyCode::Char(character) => encode_character(character, held_modifiers, is_altgr_reported),
        KeyCode::Enter => Some(with_alt(has_alt, b"\r")),
        KeyCode::Tab if held_modifiers.contains(KeyModifiers::SHIFT) => {
            Some(with_alt(has_alt, b"\x1b[Z"))
        }
        KeyCode::Tab => Some(with_alt(has_alt, b"\t")),
        KeyCode::BackTab => Some(with_alt(has_alt, b"\x1b[Z")),
        KeyCode::Backspace if held_modifiers.contains(KeyModifiers::CONTROL) => {
            Some(with_alt(has_alt, b"\x08"))
        }
        KeyCode::Backspace => Some(with_alt(has_alt, b"\x7f")),
        KeyCode::Esc => Some(with_alt(has_alt, b"\x1b")),
        KeyCode::Null => Some(vec![0]),
        code => {
            let shape = to_sequence_shape(code)?;
            Some(shape.encode(
                to_modifier_parameter(held_modifiers),
                modes.is_application_cursor,
            ))
        }
    }
}

fn encode_character(
    character: char,
    held_modifiers: KeyModifiers,
    is_altgr_reported: bool,
) -> Option<Vec<u8>> {
    let has_alt = held_modifiers.contains(KeyModifiers::ALT);
    let has_control = held_modifiers.contains(KeyModifiers::CONTROL);
    let is_shortcut_character = character.is_ascii_alphanumeric() || character == ' ';
    if is_altgr_reported && has_control && has_alt && !is_shortcut_character {
        return Some(character.to_string().into_bytes());
    }
    if has_control {
        return Some(with_alt(has_alt, &[to_control_byte(character)?]));
    }
    let typed = if held_modifiers.contains(KeyModifiers::SHIFT) {
        character.to_ascii_uppercase()
    } else {
        character
    };
    Some(with_alt(has_alt, typed.to_string().as_bytes()))
}

/// The byte of Control with `character`. The digits are here because crossterm
/// reads bytes 28 to 31 as Control with `4` to `7`.
const fn to_control_byte(character: char) -> Option<u8> {
    Some(match character {
        'a'..='z' | 'A'..='Z' => character as u8 & 0x1f,
        ' ' | '@' | '2' => 0,
        '[' | '3' => 27,
        '\\' | '4' => 28,
        ']' | '5' => 29,
        '^' | '~' | '6' => 30,
        '_' | '/' | '7' => 31,
        '?' | '8' => 127,
        _ => return None,
    })
}

fn with_alt(has_alt: bool, bytes: &[u8]) -> Vec<u8> {
    let mut encoded = Vec::with_capacity(bytes.len() + 1);
    if has_alt {
        encoded.push(ESCAPE);
    }
    encoded.extend_from_slice(bytes);
    encoded
}

/// 1, plus 1 for Shift, 2 for Alt and 4 for Control.
fn to_modifier_parameter(held_modifiers: KeyModifiers) -> u8 {
    1 + u8::from(held_modifiers.contains(KeyModifiers::SHIFT))
        + 2 * u8::from(held_modifiers.contains(KeyModifiers::ALT))
        + 4 * u8::from(held_modifiers.contains(KeyModifiers::CONTROL))
}

/// The three shapes a key without a character has.
enum SequenceShape {
    /// `CSI` and a letter, or `SS3` in application cursor mode.
    Cursor(char),
    /// `SS3` and a letter, in every mode.
    Function(char),
    /// `CSI`, a number and `~`.
    Numbered(u8),
}

impl SequenceShape {
    fn encode(&self, modifiers: u8, is_application_cursor: bool) -> Vec<u8> {
        let is_plain = modifiers == 1;
        let text = match self {
            Self::Cursor(letter) if is_plain && is_application_cursor => format!("\x1bO{letter}"),
            Self::Cursor(letter) if is_plain => format!("\x1b[{letter}"),
            Self::Function(letter) if is_plain => format!("\x1bO{letter}"),
            Self::Cursor(letter) | Self::Function(letter) => format!("\x1b[1;{modifiers}{letter}"),
            Self::Numbered(number) if is_plain => format!("\x1b[{number}~"),
            Self::Numbered(number) => format!("\x1b[{number};{modifiers}~"),
        };
        text.into_bytes()
    }
}

const fn to_sequence_shape(code: KeyCode) -> Option<SequenceShape> {
    use SequenceShape::{Cursor, Function, Numbered};
    Some(match code {
        KeyCode::Up => Cursor('A'),
        KeyCode::Down => Cursor('B'),
        KeyCode::Right => Cursor('C'),
        KeyCode::Left => Cursor('D'),
        KeyCode::KeypadBegin => Cursor('E'),
        KeyCode::End => Cursor('F'),
        KeyCode::Home => Cursor('H'),
        KeyCode::Insert => Numbered(2),
        KeyCode::Delete => Numbered(3),
        KeyCode::PageUp => Numbered(5),
        KeyCode::PageDown => Numbered(6),
        KeyCode::F(1) => Function('P'),
        KeyCode::F(2) => Function('Q'),
        KeyCode::F(3) => Function('R'),
        KeyCode::F(4) => Function('S'),
        KeyCode::F(5) => Numbered(15),
        KeyCode::F(number @ 6..=10) => Numbered(number + 11),
        KeyCode::F(number @ 11..=14) => Numbered(number + 12),
        KeyCode::F(number @ 15..=16) => Numbered(number + 13),
        KeyCode::F(number @ 17..=20) => Numbered(number + 14),
        _ => return None,
    })
}

#[cfg(test)]
mod tests;
