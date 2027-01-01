//! Keyboard flags, and whether pastes and focus are reported.
//!
//! An app that owns its modes itself uses these, and the guard uses those for
//! pastes and focus. Each writes one sequence, flushes, and reports a failure of
//! either. One that a platform does not have writes nothing. The guard pushes and
//! pops the keyboard flags itself, and ignores a failure of the flush alone.

#![cfg_attr(
    windows,
    expect(
        clippy::missing_const_for_fn,
        reason = "on the other platforms these write"
    )
)]

use std::io::Write;

use crossterm::event::KeyboardEnhancementFlags;

use crate::error::TermError;

mod platform;
#[cfg(test)]
mod tests;

/// Keys that share a byte become different keys, for example Esc and Alt.
pub const DEFAULT_KEYBOARD_FLAGS: KeyboardEnhancementFlags =
    KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES;

/// Pushes `flags` on the terminal's stack for the current screen.
///
/// # Errors
///
/// - [`TermError::Unsupported`] on Windows.
/// - [`TermError::Write`] when writing fails.
pub fn push_keyboard_flags(
    writer: &mut impl Write,
    flags: KeyboardEnhancementFlags,
) -> Result<(), TermError> {
    platform::push_keyboard_flags(writer, flags)
}

/// Takes one entry off that stack.
///
/// # Errors
///
/// - [`TermError::Unsupported`] on Windows.
/// - [`TermError::Write`] when writing fails.
pub fn pop_keyboard_flags(writer: &mut impl Write) -> Result<(), TermError> {
    platform::pop_keyboard_flags(writer)
}

/// Asks for pastes as one event.
///
/// # Errors
///
/// - [`TermError::Unsupported`] on Windows, where a paste arrives as keys.
/// - [`TermError::Write`] when writing fails.
pub fn enable_paste_reporting(writer: &mut impl Write) -> Result<(), TermError> {
    platform::enable_paste_reporting(writer)
}

/// Asks for pastes as keys again.
///
/// # Errors
///
/// - [`TermError::Unsupported`] on Windows.
/// - [`TermError::Write`] when writing fails.
pub fn disable_paste_reporting(writer: &mut impl Write) -> Result<(), TermError> {
    platform::disable_paste_reporting(writer)
}

/// Asks for focus events. Writes nothing on Windows, where the console always
/// reports them.
///
/// # Errors
///
/// [`TermError::Write`] when writing fails.
pub fn enable_focus_reporting(writer: &mut impl Write) -> Result<(), TermError> {
    platform::enable_focus_reporting(writer)
}

/// Stops asking for focus events. Writes nothing on Windows.
///
/// # Errors
///
/// [`TermError::Write`] when writing fails.
pub fn disable_focus_reporting(writer: &mut impl Write) -> Result<(), TermError> {
    platform::disable_focus_reporting(writer)
}
