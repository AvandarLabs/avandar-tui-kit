//! What the real terminal gets. Raw mode is left out: it needs a terminal.

use std::sync::{Arc, Mutex};

use super::*;

#[derive(Clone, Default)]
struct SharedBytes(Arc<Mutex<Vec<u8>>>);

impl SharedBytes {
    fn take(&self) -> String {
        String::from_utf8(std::mem::take(&mut self.0.lock().unwrap())).unwrap()
    }
}

impl Write for SharedBytes {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_full_screen_writes_these_bytes_and_undoes_them_backwards() {
    let _terminal = lock_terminal();
    let bytes = SharedBytes::default();
    let settings = create_full_settings().without_step(TerminalStep::RawMode);
    let mut guard = TerminalGuard::enter_with(bytes.clone(), &settings).unwrap();
    assert_eq!(
        bytes.take(),
        "\x1b[?1049h\x1b[?25l\x1b[?2004h\x1b[?1004h\x1b[>1u"
    );
    guard.restore().unwrap();
    assert_eq!(
        bytes.take(),
        "\x1b[<1u\x1b[?1004l\x1b[?2004l\x1b[?25h\x1b[?1049l"
    );
}

#[test]
fn an_inline_prompt_writes_no_screen_and_asks_nothing() {
    let _terminal = lock_terminal();
    let bytes = SharedBytes::default();
    let settings = TerminalSettings::inline_prompt().without_step(TerminalStep::RawMode);
    drop(TerminalGuard::enter_with(bytes.clone(), &settings).unwrap());
    assert_eq!(bytes.take(), "\x1b[?2004h\x1b[?2004l\x1b[?25h");
}

#[cfg(feature = "mouse")]
#[test]
fn the_mouse_step_is_the_one_of_ratatui_mouse() {
    let _terminal = lock_terminal();
    let bytes = SharedBytes::default();
    let settings = TerminalSettings::inline_prompt()
        .without_step(TerminalStep::RawMode)
        .without_step(TerminalStep::Paste)
        .with_step(TerminalStep::Mouse);
    let guard = TerminalGuard::enter_with(bytes.clone(), &settings).unwrap();
    assert_eq!(
        bytes.take().as_bytes(),
        ratatui_mouse::ENABLE_MOUSE_REPORTING
    );
    drop(guard);
    let undone = bytes.take();
    assert!(
        undone
            .as_bytes()
            .starts_with(ratatui_mouse::DISABLE_MOUSE_REPORTING)
    );
}
