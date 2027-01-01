//! Rectangles inside rectangles.

use ratatui::layout::{Rect, Size};

#[cfg(test)]
mod tests;

/// `area` with its width and height trimmed as `Rect::new` trims them, so its
/// far edges fit in a `u16`. A rectangle written as a literal may reach past.
pub(crate) const fn clamp_rect(area: Rect) -> Rect {
    Rect::new(area.x, area.y, area.width, area.height)
}

/// A rectangle of `size` in the middle of `area`, no larger than `area`. An
/// odd cell left over goes to the right and the bottom.
///
/// ```
/// use avandar_tui_widgets::layout::centered_rect;
/// use ratatui::layout::{Rect, Size};
///
/// let screen = Rect::new(0, 0, 80, 24);
/// assert_eq!(centered_rect(screen, Size::new(40, 9)), Rect::new(20, 7, 40, 9));
/// ```
#[must_use]
pub fn centered_rect(area: Rect, size: Size) -> Rect {
    let area = clamp_rect(area);
    let width = size.width.min(area.width);
    let height = size.height.min(area.height);
    Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    }
}

/// `area` without `horizontal` cells at each side and `vertical` rows at each
/// end. Empty, at the middle of `area`, when nothing is left.
#[must_use]
pub fn inset_rect(area: Rect, horizontal: u16, vertical: u16) -> Rect {
    let area = clamp_rect(area);
    let width = area.width.saturating_sub(horizontal.saturating_mul(2));
    let height = area.height.saturating_sub(vertical.saturating_mul(2));
    if width == 0 || height == 0 {
        return centered_rect(area, Size::ZERO);
    }
    Rect {
        x: area.x + horizontal,
        y: area.y + vertical,
        width,
        height,
    }
}
