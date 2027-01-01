use crossterm::event::{KeyEventState, MediaKeyCode, ModifierKeyCode};

use super::*;

const NONE: KeyModifiers = KeyModifiers::NONE;
const SHIFT: KeyModifiers = KeyModifiers::SHIFT;
const ALT: KeyModifiers = KeyModifiers::ALT;
const CONTROL: KeyModifiers = KeyModifiers::CONTROL;

fn modes(is_application_cursor: bool) -> PaneModes {
    PaneModes {
        is_application_cursor,
        is_bracketed_paste: false,
    }
}

fn encode(code: KeyCode, held: KeyModifiers) -> Option<String> {
    let bytes = encode_key(&KeyEvent::new(code, held), modes(false), false)?;
    Some(String::from_utf8(bytes).expect("these keys are text"))
}

fn bytes(code: KeyCode, held: KeyModifiers) -> Vec<u8> {
    encode_key(&KeyEvent::new(code, held), modes(false), false).expect("the key has bytes")
}

#[test]
fn a_character_is_its_text_and_shift_and_alt_add_to_it() {
    let character = KeyCode::Char;

    assert_eq!(encode(character('a'), NONE).as_deref(), Some("a"));
    assert_eq!(encode(character('中'), NONE).as_deref(), Some("中"));
    assert_eq!(encode(character('a'), SHIFT).as_deref(), Some("A"));
    assert_eq!(encode(character('A'), SHIFT).as_deref(), Some("A"));
    assert_eq!(encode(character('é'), SHIFT).as_deref(), Some("é"));
    assert_eq!(encode(character('b'), ALT).as_deref(), Some("\x1bb"));
    assert_eq!(
        encode(character('b'), ALT | SHIFT).as_deref(),
        Some("\x1bB")
    );
}

#[test]
fn control_has_a_byte_for_these_characters_only() {
    let rows: [(&str, u8); 8] = [
        (" @2", 0),
        ("[3", 27),
        ("\\4", 28),
        ("]5", 29),
        ("^~6", 30),
        ("_/7", 31),
        ("?8", 127),
        ("cC", 3),
    ];

    for (characters, byte) in rows {
        for character in characters.chars() {
            assert_eq!(bytes(KeyCode::Char(character), CONTROL), [byte]);
            assert_eq!(bytes(KeyCode::Char(character), CONTROL | ALT), [27, byte]);
        }
    }
    for (index, character) in ('a'..='z').enumerate() {
        let byte = u8::try_from(index + 1).expect("26 letters");
        assert_eq!(bytes(KeyCode::Char(character), CONTROL), [byte]);
    }
    for character in ['1', '9', '0', '-', '.', 'é', '中'] {
        assert_eq!(encode(KeyCode::Char(character), CONTROL), None);
    }
}

#[test]
fn editing_keys_send_their_xterm_bytes() {
    let rows = [
        (KeyCode::Enter, NONE, "\r"),
        (KeyCode::Enter, SHIFT, "\r"),
        (KeyCode::Enter, CONTROL, "\r"),
        (KeyCode::Enter, ALT, "\x1b\r"),
        (KeyCode::Tab, NONE, "\t"),
        (KeyCode::Tab, ALT, "\x1b\t"),
        (KeyCode::Tab, SHIFT, "\x1b[Z"),
        (KeyCode::BackTab, SHIFT, "\x1b[Z"),
        (KeyCode::BackTab, SHIFT | ALT, "\x1b\x1b[Z"),
        (KeyCode::Backspace, NONE, "\x7f"),
        (KeyCode::Backspace, CONTROL, "\x08"),
        (KeyCode::Backspace, ALT, "\x1b\x7f"),
        (KeyCode::Esc, NONE, "\x1b"),
        (KeyCode::Esc, ALT, "\x1b\x1b"),
        (KeyCode::Null, NONE, "\0"),
    ];

    for (code, held, expected) in rows {
        assert_eq!(encode(code, held).as_deref(), Some(expected), "{code:?}");
    }
}

#[test]
fn cursor_keys_follow_the_mode_unless_a_modifier_is_held() {
    let rows = [
        (KeyCode::Up, 'A'),
        (KeyCode::Down, 'B'),
        (KeyCode::Right, 'C'),
        (KeyCode::Left, 'D'),
        (KeyCode::KeypadBegin, 'E'),
        (KeyCode::End, 'F'),
        (KeyCode::Home, 'H'),
    ];

    for (code, letter) in rows {
        let in_mode = |held, is_application_cursor| {
            let event = KeyEvent::new(code, held);
            encode_key(&event, modes(is_application_cursor), false).expect("a cursor key")
        };
        assert_eq!(in_mode(NONE, false), format!("\x1b[{letter}").as_bytes());
        assert_eq!(in_mode(NONE, true), format!("\x1bO{letter}").as_bytes());
        assert_eq!(
            in_mode(CONTROL, true),
            format!("\x1b[1;5{letter}").as_bytes()
        );
    }
}

#[test]
fn every_modifier_has_its_number() {
    let rows = [
        (SHIFT, 2),
        (ALT, 3),
        (SHIFT | ALT, 4),
        (CONTROL, 5),
        (CONTROL | SHIFT, 6),
        (CONTROL | ALT, 7),
        (CONTROL | ALT | SHIFT, 8),
    ];

    for (held, number) in rows {
        assert_eq!(
            encode(KeyCode::Right, held),
            Some(format!("\x1b[1;{number}C"))
        );
        assert_eq!(
            encode(KeyCode::Delete, held),
            Some(format!("\x1b[3;{number}~"))
        );
        assert_eq!(
            encode(KeyCode::F(1), held),
            Some(format!("\x1b[1;{number}P"))
        );
    }
}

#[test]
fn numbered_and_function_keys_have_their_xterm_codes() {
    let numbered = [
        (KeyCode::Insert, 2),
        (KeyCode::Delete, 3),
        (KeyCode::PageUp, 5),
        (KeyCode::PageDown, 6),
    ];
    let functions = [
        15, 17, 18, 19, 20, 21, 23, 24, 25, 26, 28, 29, 31, 32, 33, 34,
    ];

    for (code, number) in numbered {
        assert_eq!(encode(code, NONE), Some(format!("\x1b[{number}~")));
    }
    for (function, number) in (5..=20).zip(functions) {
        let key = KeyCode::F(function);
        assert_eq!(
            encode(key, NONE),
            Some(format!("\x1b[{number}~")),
            "F{function}"
        );
    }
    for (function, letter) in (1..=4).zip('P'..='S') {
        assert_eq!(
            encode(KeyCode::F(function), NONE),
            Some(format!("\x1bO{letter}"))
        );
    }
}

#[test]
fn keys_without_bytes_are_left_to_the_app() {
    let without_bytes = [
        KeyCode::F(21),
        KeyCode::CapsLock,
        KeyCode::PrintScreen,
        KeyCode::Pause,
        KeyCode::Menu,
        KeyCode::Media(MediaKeyCode::Play),
        KeyCode::Modifier(ModifierKeyCode::LeftShift),
    ];

    for code in without_bytes {
        assert_eq!(encode(code, NONE), None, "{code:?}");
    }
    for held in [KeyModifiers::SUPER, KeyModifiers::HYPER, KeyModifiers::META] {
        assert_eq!(encode(KeyCode::Char('c'), held), None);
        assert_eq!(encode(KeyCode::Up, held | SHIFT), None);
    }
}

#[test]
fn a_repeat_is_a_press_and_a_release_is_nothing() {
    let event = |kind| KeyEvent {
        code: KeyCode::Char('x'),
        modifiers: NONE,
        kind,
        state: KeyEventState::NONE,
    };

    assert_eq!(
        key_to_bytes(&event(KeyEventKind::Repeat), modes(false)),
        Some(b"x".to_vec())
    );
    assert_eq!(
        key_to_bytes(&event(KeyEventKind::Release), modes(false)),
        None
    );
}

#[test]
fn altgr_types_its_character_where_it_is_reported_as_control_and_alt() {
    let on_windows = |character| {
        let event = KeyEvent::new(KeyCode::Char(character), CONTROL | ALT);
        encode_key(&event, modes(false), true)
    };

    for character in ['@', '{', '€', '\\'] {
        assert_eq!(
            on_windows(character),
            Some(character.to_string().into_bytes())
        );
    }
    assert_eq!(on_windows('c'), Some(vec![27, 3]));
    assert_eq!(on_windows(' '), Some(vec![27, 0]));
    assert_eq!(on_windows('2'), Some(vec![27, 0]));
}

#[test]
fn control_alt_at_is_altgr_on_windows_only() {
    let event = KeyEvent::new(KeyCode::Char('@'), CONTROL | ALT);
    let expected: &[u8] = if cfg!(windows) { b"@" } else { b"\x1b\0" };

    assert_eq!(
        key_to_bytes(&event, modes(false)).as_deref(),
        Some(expected)
    );
}
