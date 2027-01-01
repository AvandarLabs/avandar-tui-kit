//! The motions, what a document did with one, and the default keys.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

/// A movement in a document. Counts of 0 move nothing.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DocumentMotion {
    /// Toward the start by rows.
    Up(u16),
    /// Toward the end by rows.
    Down(u16),
    /// Left by characters, or by cells when there is no cursor.
    Left(u16),
    /// Right by characters, or by cells when there is no cursor.
    Right(u16),
    /// To the start of a later word.
    WordForward(u16),
    /// To the start of an earlier word.
    WordBack(u16),
    /// Up by half the view, at least one row.
    HalfPageUp,
    /// Down by half the view, at least one row.
    HalfPageDown,
    /// Up by the view's height.
    PageUp,
    /// Down by the view's height.
    PageDown,
    /// To the first character of the first row. Without a cursor it scrolls
    /// there by rows and keeps the sideways offset.
    Start,
    /// To the first character of the last row. Without a cursor it scrolls
    /// there by rows and keeps the sideways offset.
    End,
    /// To the first character of the row.
    RowStart,
    /// To the last character of the row.
    RowEnd,
}

impl DocumentMotion {
    /// Whether this is a motion with a count of 0, which moves nothing.
    pub(crate) const fn is_by_zero(self) -> bool {
        matches!(
            self,
            Self::Up(0)
                | Self::Down(0)
                | Self::Left(0)
                | Self::Right(0)
                | Self::WordForward(0)
                | Self::WordBack(0)
        )
    }
}

/// What a document did with a key or a motion.
#[non_exhaustive]
#[must_use]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocumentOutcome {
    /// Not for this view. The app handles it.
    Ignored,
    /// Handled. There is nothing for the app to do.
    Consumed,
}

/// The motion of a key by default. Letters are left to the app.
pub fn motion_from_key(key: &KeyEvent, has_cursor: bool) -> Option<DocumentMotion> {
    if key.kind == KeyEventKind::Release {
        return None;
    }
    let motion = match (key.modifiers, key.code) {
        (KeyModifiers::NONE, KeyCode::Up) => DocumentMotion::Up(1),
        (KeyModifiers::NONE, KeyCode::Down) => DocumentMotion::Down(1),
        (KeyModifiers::NONE, KeyCode::Left) if has_cursor => DocumentMotion::Left(1),
        (KeyModifiers::NONE, KeyCode::Right) if has_cursor => DocumentMotion::Right(1),
        (KeyModifiers::NONE, KeyCode::PageUp) => DocumentMotion::PageUp,
        (KeyModifiers::NONE, KeyCode::PageDown) => DocumentMotion::PageDown,
        (KeyModifiers::NONE, KeyCode::Home) if has_cursor => DocumentMotion::RowStart,
        (KeyModifiers::NONE, KeyCode::End) if has_cursor => DocumentMotion::RowEnd,
        (KeyModifiers::NONE | KeyModifiers::CONTROL, KeyCode::Home) => DocumentMotion::Start,
        (KeyModifiers::NONE | KeyModifiers::CONTROL, KeyCode::End) => DocumentMotion::End,
        _ => return None,
    };
    Some(motion)
}

/// Half a page of `height` rows, at least one.
pub const fn half_page(height: u16) -> u16 {
    if height < 2 { 1 } else { height / 2 }
}
