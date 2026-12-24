//! The default key bindings and which modifiers they accept.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui_mouse::{SelectionCommand, SelectionMotion, selection_command_from_key};

const fn create_default_bindings() -> [(KeyCode, SelectionCommand); 26] {
    use SelectionCommand::{
        Cancel, Copy, Move, SelectWord, ToggleCellSelection, ToggleLineSelection,
    };
    use SelectionMotion::{
        Down, FirstLine, LastLine, Left, LineEnd, LineStart, PageDown, PageUp, Right, Up,
        WordBackward, WordForward,
    };
    [
        (KeyCode::Char('h'), Move(Left)),
        (KeyCode::Left, Move(Left)),
        (KeyCode::Char('j'), Move(Down)),
        (KeyCode::Down, Move(Down)),
        (KeyCode::Char('k'), Move(Up)),
        (KeyCode::Up, Move(Up)),
        (KeyCode::Char('l'), Move(Right)),
        (KeyCode::Right, Move(Right)),
        (KeyCode::Char('w'), Move(WordForward)),
        (KeyCode::Char('b'), Move(WordBackward)),
        (KeyCode::Char('0'), Move(LineStart)),
        (KeyCode::Home, Move(LineStart)),
        (KeyCode::Char('$'), Move(LineEnd)),
        (KeyCode::End, Move(LineEnd)),
        (KeyCode::PageUp, Move(PageUp)),
        (KeyCode::PageDown, Move(PageDown)),
        (KeyCode::Char('g'), Move(FirstLine)),
        (KeyCode::Char('G'), Move(LastLine)),
        (KeyCode::Char('v'), ToggleCellSelection),
        (KeyCode::Char(' '), ToggleCellSelection),
        (KeyCode::Char('V'), ToggleLineSelection),
        (KeyCode::Char('W'), SelectWord),
        (KeyCode::Char('y'), Copy),
        (KeyCode::Enter, Copy),
        (KeyCode::Esc, Cancel),
        (KeyCode::Char('q'), Cancel),
    ]
}

#[test]
fn keymap_covers_the_spec_and_ignores_releases() {
    for (code, expected) in create_default_bindings() {
        for kind in [KeyEventKind::Press, KeyEventKind::Repeat] {
            assert_eq!(
                selection_command_from_key(&KeyEvent::new_with_kind(
                    code,
                    KeyModifiers::NONE,
                    kind
                )),
                Some(expected)
            );
        }
        assert_eq!(
            selection_command_from_key(&KeyEvent::new_with_kind(
                code,
                KeyModifiers::NONE,
                KeyEventKind::Release
            )),
            None
        );
    }
}

#[test]
fn control_and_shift_bindings_accept_only_supported_modifiers() {
    use SelectionCommand::{Move, SelectWord, ToggleLineSelection};
    use SelectionMotion::{HalfPageDown, HalfPageUp, LastLine, LineEnd};
    for (character, expected) in [('u', HalfPageUp), ('d', HalfPageDown)] {
        assert_eq!(
            selection_command_from_key(&KeyEvent::new(
                KeyCode::Char(character),
                KeyModifiers::CONTROL
            )),
            Some(Move(expected))
        );
    }
    for (character, expected) in [
        ('G', Move(LastLine)),
        ('V', ToggleLineSelection),
        ('W', SelectWord),
        ('$', Move(LineEnd)),
    ] {
        assert_eq!(
            selection_command_from_key(&KeyEvent::new(
                KeyCode::Char(character),
                KeyModifiers::SHIFT
            )),
            Some(expected)
        );
    }
    for (code, modifiers) in [
        (KeyCode::Char('z'), KeyModifiers::NONE),
        (KeyCode::Char('h'), KeyModifiers::ALT),
        (KeyCode::Char('q'), KeyModifiers::CONTROL),
    ] {
        assert_eq!(
            selection_command_from_key(&KeyEvent::new(code, modifiers)),
            None
        );
    }
}
