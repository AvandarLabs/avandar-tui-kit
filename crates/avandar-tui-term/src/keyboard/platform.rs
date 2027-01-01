//! The only difference between the platforms: macOS and Linux write the
//! sequences, and the Windows console has none of these modes.

#[cfg(windows)]
pub(super) use console::{
    disable_focus_reporting, disable_paste_reporting, enable_focus_reporting,
    enable_paste_reporting, pop_keyboard_flags, push_keyboard_flags,
};
#[cfg(unix)]
pub(super) use sequences::{
    disable_focus_reporting, disable_paste_reporting, enable_focus_reporting,
    enable_paste_reporting, pop_keyboard_flags, push_keyboard_flags,
};

#[cfg(unix)]
mod sequences {
    use std::io::Write;

    use crossterm::event::{
        DisableBracketedPaste, DisableFocusChange, EnableBracketedPaste, EnableFocusChange,
        KeyboardEnhancementFlags, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
    };
    use crossterm::{Command, ExecutableCommand};

    use crate::error::TermError;

    fn write_command(writer: &mut impl Write, command: impl Command) -> Result<(), TermError> {
        writer
            .execute(command)
            .map(|_| ())
            .map_err(|source| TermError::Write { source })
    }

    pub fn push_keyboard_flags(
        writer: &mut impl Write,
        flags: KeyboardEnhancementFlags,
    ) -> Result<(), TermError> {
        write_command(writer, PushKeyboardEnhancementFlags(flags))
    }

    pub fn pop_keyboard_flags(writer: &mut impl Write) -> Result<(), TermError> {
        write_command(writer, PopKeyboardEnhancementFlags)
    }

    pub fn enable_paste_reporting(writer: &mut impl Write) -> Result<(), TermError> {
        write_command(writer, EnableBracketedPaste)
    }

    pub fn disable_paste_reporting(writer: &mut impl Write) -> Result<(), TermError> {
        write_command(writer, DisableBracketedPaste)
    }

    pub fn enable_focus_reporting(writer: &mut impl Write) -> Result<(), TermError> {
        write_command(writer, EnableFocusChange)
    }

    pub fn disable_focus_reporting(writer: &mut impl Write) -> Result<(), TermError> {
        write_command(writer, DisableFocusChange)
    }
}

#[cfg(windows)]
mod console {
    use std::io::Write;

    use crossterm::event::KeyboardEnhancementFlags;

    use crate::error::TermError;

    const KEYBOARD_FLAGS: TermError = TermError::Unsupported {
        what: "keyboard flags",
    };
    // crossterm would write the sequence, which the console does not know.
    const PASTE_REPORTING: TermError = TermError::Unsupported {
        what: "paste reporting",
    };

    pub const fn push_keyboard_flags(
        _writer: &mut impl Write,
        _flags: KeyboardEnhancementFlags,
    ) -> Result<(), TermError> {
        Err(KEYBOARD_FLAGS)
    }

    pub const fn pop_keyboard_flags(_writer: &mut impl Write) -> Result<(), TermError> {
        Err(KEYBOARD_FLAGS)
    }

    pub const fn enable_paste_reporting(_writer: &mut impl Write) -> Result<(), TermError> {
        Err(PASTE_REPORTING)
    }

    pub const fn disable_paste_reporting(_writer: &mut impl Write) -> Result<(), TermError> {
        Err(PASTE_REPORTING)
    }

    #[expect(
        clippy::unnecessary_wraps,
        reason = "matches the other platforms, where writing can fail"
    )]
    pub const fn enable_focus_reporting(_writer: &mut impl Write) -> Result<(), TermError> {
        Ok(())
    }

    #[expect(
        clippy::unnecessary_wraps,
        reason = "matches the other platforms, where writing can fail"
    )]
    pub const fn disable_focus_reporting(_writer: &mut impl Write) -> Result<(), TermError> {
        Ok(())
    }
}
