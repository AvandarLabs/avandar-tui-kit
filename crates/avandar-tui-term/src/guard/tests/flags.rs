//! The keyboard flags over a writer that buffers: they count once it has
//! accepted the sequence, whatever the flush after it says.

use std::io::{self, Write};
use std::sync::{Arc, Mutex};

use super::*;

const PUSH: &str = "\x1b[>1u";
const POP: &str = "\x1b[<1u";

#[derive(Default)]
struct State {
    buffer: String,
    sent: String,
    /// A flush with this still buffered fails, once for each.
    failing_flushes: Vec<&'static str>,
    /// A write that starts like this is refused, once for each.
    refused_writes: Vec<&'static str>,
}

#[derive(Clone, Default)]
struct BufferingWriter(Arc<Mutex<State>>);

impl Write for BufferingWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let mut state = self.0.lock().unwrap();
        let text = std::str::from_utf8(bytes).unwrap();
        if let Some(index) = state
            .refused_writes
            .iter()
            .position(|&refused| text.starts_with(refused))
        {
            state.refused_writes.remove(index);
            return Err(io::ErrorKind::WouldBlock.into());
        }
        state.buffer.push_str(text);
        drop(state);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        let mut state = self.0.lock().unwrap();
        let failing_flush_index = state
            .failing_flushes
            .iter()
            .position(|&held| state.buffer.contains(held));
        if let Some(index) = failing_flush_index {
            state.failing_flushes.remove(index);
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let buffered = std::mem::take(&mut state.buffer);
        state.sent.push_str(&buffered);
        drop(state);
        Ok(())
    }
}

fn create_guard_with_flags(writer: &BufferingWriter) -> TerminalGuard {
    let settings = TerminalSettings::inline_prompt()
        .without_step(TerminalStep::RawMode)
        .without_step(TerminalStep::Paste)
        .with_step(TerminalStep::KeyboardFlags);
    TerminalGuard::enter_with(writer.clone(), &settings).unwrap()
}

/// How many pushes and pops reached the terminal.
fn count_sent(writer: &BufferingWriter) -> (usize, usize) {
    let sent = &writer.0.lock().unwrap().sent;
    (sent.matches(PUSH).count(), sent.matches(POP).count())
}

#[test]
fn a_flush_that_fails_leaves_one_pop_for_one_push() {
    let _terminal = lock_terminal();
    for failing_flushes in [vec![PUSH], vec![POP], vec![PUSH, POP]] {
        let writer = BufferingWriter::default();
        writer
            .0
            .lock()
            .unwrap()
            .failing_flushes
            .clone_from(&failing_flushes);
        let mut guard = create_guard_with_flags(&writer);
        assert_eq!(
            guard.report().active_steps,
            [TerminalStep::KeyboardFlags],
            "{failing_flushes:?}"
        );
        guard.restore().unwrap();
        drop(guard);
        assert_eq!(count_sent(&writer), (1, 1), "{failing_flushes:?}");
    }
}

#[test]
fn a_push_whose_write_is_refused_has_no_pop() {
    let _terminal = lock_terminal();
    let writer = BufferingWriter::default();
    writer.0.lock().unwrap().refused_writes = vec!["\x1b[>"];
    let guard = create_guard_with_flags(&writer);
    assert_eq!(guard.report().active_steps, []);
    drop(guard);
    assert_eq!(count_sent(&writer), (0, 0));
}

#[test]
fn a_pop_whose_write_is_refused_is_tried_again() {
    let _terminal = lock_terminal();
    let writer = BufferingWriter::default();
    writer.0.lock().unwrap().refused_writes = vec!["\x1b[<"];
    let mut guard = create_guard_with_flags(&writer);
    assert!(guard.restore().is_err());
    guard.restore().unwrap();
    assert_eq!(count_sent(&writer), (1, 1));
}
