//! Which steps a guard takes.

use std::io::{self, Write};

use crossterm::event::KeyboardEnhancementFlags;

use crate::keyboard::DEFAULT_KEYBOARD_FLAGS;

/// One thing the guard changes, in the order it changes them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TerminalStep {
    /// Keys arrive one by one and are not echoed.
    RawMode,
    /// A screen of the app's own. The shell's comes back afterwards.
    AlternateScreen,
    /// No cursor until the app draws one.
    HiddenCursor,
    /// A paste arrives as one event.
    Paste,
    /// Gaining and losing focus are events.
    Focus,
    /// Keys that share a byte become different keys.
    KeyboardFlags,
    /// Clicks, drags and the wheel are events, set by `ratatui-mouse`.
    ///
    /// On Windows, use raw mode from the guard or have the app manage it around
    /// the guard. crossterm saves the console input mode the first time mouse
    /// capture starts in the process; if it saved a raw mode, a later
    /// mouse-only guard can leave echo and line input off.
    #[cfg(feature = "mouse")]
    Mouse,
    /// The app's own, from [`TerminalSettings::with_app_step`].
    App,
}

impl TerminalStep {
    /// The step in plain words, for a sentence.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::RawMode => "raw mode",
            Self::AlternateScreen => "the alternate screen",
            Self::HiddenCursor => "the hidden cursor",
            Self::Paste => "paste reporting",
            Self::Focus => "focus reporting",
            Self::KeyboardFlags => "keyboard flags",
            #[cfg(feature = "mouse")]
            Self::Mouse => "mouse reporting",
            Self::App => "the app's own step",
        }
    }

    const fn bit(self) -> u16 {
        1 << self as u16
    }
}

/// One half of an app's own step. It writes to the guard's writer.
pub type AppStepFunction = fn(&mut dyn Write) -> io::Result<()>;

/// Both halves of an app's own step.
#[derive(Debug, Clone, Copy)]
pub(super) struct AppStep {
    pub(super) enter: AppStepFunction,
    pub(super) leave: AppStepFunction,
}

/// Which steps a guard takes. Built from one of the two presets, because the
/// wrong one would clear someone's screen: there is no `Default`.
#[derive(Debug, Clone, Copy)]
pub struct TerminalSettings {
    /// One bit for each [`TerminalStep`] except the app's.
    steps: u16,
    pub(super) keyboard_flags: KeyboardEnhancementFlags,
    pub(super) app_step: Option<AppStep>,
}

impl TerminalSettings {
    /// Raw mode, the alternate screen, a hidden cursor and whole pastes.
    #[must_use]
    pub const fn full_screen() -> Self {
        Self::inline_prompt()
            .with_step(TerminalStep::AlternateScreen)
            .with_step(TerminalStep::HiddenCursor)
    }

    /// Raw mode and whole pastes, on the lines the shell is already using.
    #[must_use]
    pub const fn inline_prompt() -> Self {
        Self {
            steps: TerminalStep::RawMode.bit() | TerminalStep::Paste.bit(),
            keyboard_flags: DEFAULT_KEYBOARD_FLAGS,
            app_step: None,
        }
    }

    /// Adds `step`. [`TerminalStep::App`] needs
    /// [`with_app_step`](Self::with_app_step) instead, and does nothing here.
    #[must_use]
    pub const fn with_step(mut self, step: TerminalStep) -> Self {
        if !matches!(step, TerminalStep::App) {
            self.steps |= step.bit();
        }
        self
    }

    /// Leaves `step` out.
    #[must_use]
    pub const fn without_step(mut self, step: TerminalStep) -> Self {
        if matches!(step, TerminalStep::App) {
            self.app_step = None;
        }
        self.steps &= !step.bit();
        self
    }

    /// Adds [`TerminalStep::KeyboardFlags`] with these flags. `with_step` alone
    /// uses [`DEFAULT_KEYBOARD_FLAGS`].
    #[must_use]
    pub const fn with_keyboard_flags(mut self, flags: KeyboardEnhancementFlags) -> Self {
        self.keyboard_flags = flags;
        self.with_step(TerminalStep::KeyboardFlags)
    }

    /// Adds [`TerminalStep::App`]: a mode this crate does not have, or one the
    /// app sets its own way. It is taken last and undone first. When `leave`
    /// is tried again, some or all of the other steps may already be undone, so
    /// it must not need them.
    ///
    /// `leave` must be safe to run twice, and after an `enter` that did not
    /// finish. It also runs in a panic, where it must not panic itself and must
    /// not wait for a lock. Neither half may call the guard. A second call
    /// replaces the first. An error of either half is kept as it was made and
    /// can be shown, so keep private text out of it.
    #[must_use]
    pub const fn with_app_step(mut self, enter: AppStepFunction, leave: AppStepFunction) -> Self {
        self.app_step = Some(AppStep { enter, leave });
        self
    }

    /// Whether the settings ask for `step`.
    #[must_use]
    pub const fn has_step(&self, step: TerminalStep) -> bool {
        match step {
            TerminalStep::App => self.app_step.is_some(),
            _ => self.steps & step.bit() != 0,
        }
    }
}
