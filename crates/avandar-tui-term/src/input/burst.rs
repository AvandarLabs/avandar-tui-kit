//! Whether keys that arrived together were typed or pasted.
//!
//! The Windows console has no whole pastes: it types the text, a press and a
//! release for each character. What tells a paste from a person is that more
//! keys are already there than anyone types between two reads.

use std::collections::HashSet;

use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use super::PasteBurstSettings;

/// The keys that are down, as far as the events say.
#[derive(Default)]
pub(super) struct PressedKeys {
    codes: HashSet<KeyCode>,
}

impl PressedKeys {
    /// Notes an event that the reader passes on, joins or throws away.
    pub fn note(&mut self, event: &Event) {
        let Event::Key(key) = event else { return };
        let code = to_same_key(key.code);
        if key.kind == KeyEventKind::Release {
            if !self.codes.remove(&code) && matches!(code, KeyCode::Char(_)) {
                self.remove_one_character();
            }
        } else if !matches!(key.code, KeyCode::Char('\u{10000}'..)) {
            // A character above U+FFFF gets no release, so it is never down.
            self.codes.insert(code);
        }
    }

    fn remove_one_character(&mut self) {
        let down = self.codes.iter().copied().find(|&code| is_character(code));
        if let Some(code) = down {
            self.codes.remove(&code);
        }
    }

    /// Whether a release of `code` ends a key that is down. A symbol whose
    /// modifier is let go first is released as the key's other character, so
    /// any character that is down will do.
    fn is_ended_by(&self, code: KeyCode) -> bool {
        self.contains(code) || (is_character(code) && self.codes.iter().copied().any(is_character))
    }

    fn contains(&self, code: KeyCode) -> bool {
        self.codes.contains(&to_same_key(code))
    }
}

const fn is_character(code: KeyCode) -> bool {
    matches!(code, KeyCode::Char(_))
}

/// One value for a key with and without Shift, which may be let go first.
fn to_same_key(code: KeyCode) -> KeyCode {
    match code {
        KeyCode::Char(character) => {
            KeyCode::Char(character.to_lowercase().next().unwrap_or(character))
        }
        code => code,
    }
}

/// What an event is to a run of keys.
#[derive(PartialEq, Eq)]
pub(super) enum Part {
    /// This character of a paste.
    Character(char),
    /// The release that ends a key seen to be down. It adds nothing.
    Release,
    /// Not part of a run.
    Other,
}

/// What `event` adds to a run of keys.
pub(super) fn classify_event(event: &Event, pressed_keys: &PressedKeys) -> Part {
    let Event::Key(key) = event else {
        return Part::Other;
    };
    match key.kind {
        KeyEventKind::Press => key_to_character(key).map_or(Part::Other, Part::Character),
        KeyEventKind::Repeat => Part::Other,
        KeyEventKind::Release if pressed_keys.is_ended_by(key.code) => Part::Release,
        // The Windows console delivers a character that is not on the keyboard
        // as one release, with no press before it.
        KeyEventKind::Release => match key.code {
            KeyCode::Char(_) => key_to_character(key).map_or(Part::Release, Part::Character),
            _ => Part::Release,
        },
    }
}

/// The character a key stands for in a paste. A line break keeps the byte it
/// came from, so that `\r\n` can still be told from two of them.
fn key_to_character(key: &KeyEvent) -> Option<char> {
    let modifiers = key.modifiers - KeyModifiers::SHIFT;
    let is_plain = modifiers.is_empty();
    // AltGr arrives as Ctrl and Alt together.
    let is_alt_gr = modifiers == KeyModifiers::CONTROL | KeyModifiers::ALT;
    let is_control = modifiers == KeyModifiers::CONTROL;
    match key.code {
        KeyCode::Char(character) if is_plain || is_alt_gr => Some(character),
        // The console turns a line feed into either of these.
        KeyCode::Char('j') | KeyCode::Enter if is_control => Some('\n'),
        KeyCode::Enter if is_plain => Some('\r'),
        KeyCode::Tab if is_plain => Some('\t'),
        _ => None,
    }
}

/// Keys that arrived together.
pub(super) struct Run {
    min_characters: usize,
    max_characters: usize,
    /// Whether it goes on where a paste was cut, so that any length is one.
    is_continued: bool,
    /// The keys as they came, until it is sure that they are a paste.
    events: Vec<Event>,
    text: String,
    num_characters: usize,
    is_one_key: bool,
}

impl Run {
    pub const fn new(settings: &PasteBurstSettings, is_continued: bool) -> Self {
        Self {
            min_characters: settings.min_characters,
            max_characters: settings.max_characters,
            is_continued,
            events: Vec::new(),
            text: String::new(),
            num_characters: 0,
            is_one_key: true,
        }
    }

    /// Whether the keys so far are a paste. A key that is held down is not.
    pub const fn is_paste(&self) -> bool {
        self.is_continued || (self.num_characters >= self.min_characters && !self.is_one_key)
    }

    /// Whether the next character belongs to another run.
    pub const fn is_full(&self) -> bool {
        self.num_characters >= self.max_characters
    }

    /// Adds an event and the character it stands for, if any.
    pub fn push(&mut self, event: Event, character: Option<char>) {
        if let Some(character) = character {
            self.is_one_key &= self
                .text
                .chars()
                .next_back()
                .is_none_or(|last| last == character);
            self.text.push(character);
            self.num_characters += 1;
        }
        self.events.push(event);
        if self.is_paste() {
            self.events.clear();
        }
    }

    /// The paste, or the keys unchanged and in order.
    pub fn finish(self) -> Result<String, Vec<Event>> {
        if self.is_paste() {
            Ok(self.text)
        } else {
            Err(self.events)
        }
    }
}

/// `text` with `\n` for every line break.
pub(super) fn normalize_line_breaks(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}
