//! Two panes beside or above each other, one of them with the focus.

use ratatui::layout::{Direction, Rect};

use crate::layout::rect::clamp_rect;

#[cfg(test)]
mod tests;

/// The two panes of a split, whichever side each is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SplitPane {
    /// The pane that has the focus at the start.
    Primary,
    /// The other one.
    Secondary,
}

/// A side of the screen: left or top, right or bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SplitSide {
    /// Left or top.
    Start,
    /// Right or bottom.
    End,
}

impl SplitSide {
    const fn opposite(self) -> Self {
        match self {
            Self::Start => Self::End,
            Self::End => Self::Start,
        }
    }
}

/// How a split divides its area.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitSettings {
    /// Whether the panes are side by side or stacked. Default: side by side.
    pub direction: Direction,
    /// The primary pane's share, 1 to 99. Default: 50.
    pub primary_percent: u16,
    /// Cells between the panes. Default: 0.
    pub gutter: u16,
    /// The side the primary pane starts on. Default: `Start`.
    pub primary_side: SplitSide,
}

impl Default for SplitSettings {
    fn default() -> Self {
        Self {
            direction: Direction::Horizontal,
            primary_percent: 50,
            gutter: 0,
            primary_side: SplitSide::Start,
        }
    }
}

impl SplitSettings {
    /// Side by side with `Horizontal`, stacked with `Vertical`.
    #[must_use]
    pub const fn with_direction(mut self, direction: Direction) -> Self {
        self.direction = direction;
        self
    }

    /// Kept between 1 and 99.
    #[must_use]
    pub const fn with_primary_percent(mut self, primary_percent: u16) -> Self {
        self.primary_percent = keep_percent(primary_percent);
        self
    }

    /// Cells between the panes.
    #[must_use]
    pub const fn with_gutter(mut self, gutter: u16) -> Self {
        self.gutter = gutter;
        self
    }

    /// The side the primary pane starts on.
    #[must_use]
    pub const fn with_primary_side(mut self, primary_side: SplitSide) -> Self {
        self.primary_side = primary_side;
        self
    }
}

const fn keep_percent(percent: u16) -> u16 {
    match percent {
        0 => 1,
        1..=99 => percent,
        _ => 99,
    }
}

/// Where the two panes are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplitAreas {
    /// The primary pane.
    pub primary: Rect,
    /// The secondary pane.
    pub secondary: Rect,
}

/// Two panes, which one has the focus, and which side each is on.
#[derive(Debug, Clone)]
pub struct SplitState {
    settings: SplitSettings,
    primary_side: SplitSide,
    focused_pane: SplitPane,
}

impl SplitState {
    /// The primary pane has the focus.
    #[must_use]
    pub const fn new(settings: SplitSettings) -> Self {
        Self {
            primary_side: settings.primary_side,
            settings,
            focused_pane: SplitPane::Primary,
        }
    }

    /// The panes inside `area`.
    ///
    /// Each pane keeps one cell for as long as there are two, before the
    /// gutter gets any. A single cell is the primary pane's.
    #[must_use]
    pub fn areas(&self, area: Rect) -> SplitAreas {
        let area = clamp_rect(area);
        let is_horizontal = self.settings.direction == Direction::Horizontal;
        let length = if is_horizontal {
            area.width
        } else {
            area.height
        };
        let (primary_length, gutter) = divide_length(
            length,
            self.settings.gutter,
            keep_percent(self.settings.primary_percent),
        );
        let secondary_length = length - gutter - primary_length;
        let (primary_start, secondary_start) = match self.primary_side {
            SplitSide::Start => (0, primary_length + gutter),
            SplitSide::End => (secondary_length + gutter, 0),
        };
        let cut = |start: u16, length: u16| {
            if is_horizontal {
                Rect::new(area.x + start, area.y, length, area.height)
            } else {
                Rect::new(area.x, area.y + start, area.width, length)
            }
        };
        SplitAreas {
            primary: cut(primary_start, primary_length),
            secondary: cut(secondary_start, secondary_length),
        }
    }

    /// The pane that has the focus.
    #[must_use]
    pub const fn focused_pane(&self) -> SplitPane {
        self.focused_pane
    }

    /// The pane on that side of the screen now.
    #[must_use]
    pub fn pane_on(&self, side: SplitSide) -> SplitPane {
        if side == self.primary_side {
            SplitPane::Primary
        } else {
            SplitPane::Secondary
        }
    }

    /// Give `pane` the focus. Returns whether the focus moved.
    pub fn focus(&mut self, pane: SplitPane) -> bool {
        let has_moved = pane != self.focused_pane;
        self.focused_pane = pane;
        has_moved
    }

    /// Focus the pane on that side of the screen, after any swap. Returns
    /// whether the focus moved, so an app can hand the key on when it did not.
    pub fn focus_side(&mut self, side: SplitSide) -> bool {
        self.focus(self.pane_on(side))
    }

    /// Exchange the sides. The focus stays with its pane.
    pub const fn swap_sides(&mut self) {
        self.primary_side = self.primary_side.opposite();
    }
}

/// The cells of the primary pane and of the gutter in `length` cells.
fn divide_length(length: u16, gutter: u16, primary_percent: u16) -> (u16, u16) {
    let gutter = gutter.min(length.saturating_sub(2));
    let pane_cells = length - gutter;
    if pane_cells < 2 {
        return (pane_cells, gutter);
    }
    let share = (u32::from(pane_cells) * u32::from(primary_percent) + 50) / 100;
    let share = u16::try_from(share).unwrap_or(pane_cells);
    (share.clamp(1, pane_cells - 1), gutter)
}
