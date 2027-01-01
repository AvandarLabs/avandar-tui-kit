//! The parts of a screen, from a header to a footer, and the border of a
//! panel.

use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType};
use unicode_segmentation::UnicodeSegmentation;

use crate::style::fit::truncate_to_width;
use crate::style::theme::{Role, Theme};
use crate::style::width::cell_width;

#[cfg(test)]
mod tests;

/// Where the parts of a frame are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameAreas {
    /// The rows at the top.
    pub header: Rect,
    /// What is left between the two.
    pub body: Rect,
    /// The rows at the bottom.
    pub footer: Rect,
}

/// Header, body and footer from top to bottom. When the area is too short,
/// the footer gives up its rows first, then the header, so the body keeps
/// `min_body_rows` for as long as it can.
#[must_use]
pub fn split_frame(
    area: Rect,
    header_rows: u16,
    footer_rows: u16,
    min_body_rows: u16,
) -> FrameAreas {
    let area = Rect::new(area.x, area.y, area.width, area.height);
    let spare_rows = area.height.saturating_sub(min_body_rows);
    let header_rows = header_rows.min(spare_rows);
    let footer_rows = footer_rows.min(spare_rows - header_rows);
    let (header, rest) = cut_rows(area, header_rows);
    let (body, footer) = cut_rows(rest, rest.height - footer_rows);
    FrameAreas {
        header,
        body,
        footer,
    }
}

/// Where a drawer and what is above it are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrawerAreas {
    /// What is above the drawer.
    pub main: Rect,
    /// The drawer. Empty when it wants no rows or there are none to give.
    pub drawer: Rect,
}

/// A drawer at the bottom, as tall as its content wants, that never leaves
/// `main` fewer than `min_main_rows` while there are rows to give.
#[must_use]
pub fn split_drawer(area: Rect, wanted_rows: u16, min_main_rows: u16) -> DrawerAreas {
    let area = Rect::new(area.x, area.y, area.width, area.height);
    let drawer_rows = wanted_rows.min(area.height.saturating_sub(min_main_rows));
    let (main, drawer) = cut_rows(area, area.height - drawer_rows);
    DrawerAreas { main, drawer }
}

/// The first `num_rows` rows of `area`, and the rest.
const fn cut_rows(area: Rect, num_rows: u16) -> (Rect, Rect) {
    let top = Rect {
        height: num_rows,
        ..area
    };
    let bottom = Rect {
        y: area.y + num_rows,
        height: area.height - num_rows,
        ..area
    };
    (top, bottom)
}

/// Two equal columns with a gutter, or the whole area and `None` when it is
/// narrower than `min_width`.
///
/// An odd cell left over widens the gutter, so the right column ends at the
/// edge. An area with no room for two columns stays whole at any `min_width`.
#[must_use]
pub const fn split_columns(area: Rect, min_width: u16, gutter: u16) -> (Rect, Option<Rect>) {
    let area = Rect::new(area.x, area.y, area.width, area.height);
    let width = area.width.saturating_sub(gutter) / 2;
    if area.width < min_width || width == 0 {
        return (area, None);
    }
    let left = Rect { width, ..area };
    let right = Rect {
        x: area.right() - width,
        ..left
    };
    (left, Some(right))
}

/// A panel's border: heavy and `Accent` with the focus, light and `Muted`
/// without, so the difference does not depend on color.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Panel {
    title: String,
    hint: Option<String>,
    is_focused: bool,
}

impl Panel {
    /// A panel without the focus. An empty title draws none.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            hint: None,
            is_focused: false,
        }
    }

    /// Shown at the bottom of the border.
    #[must_use]
    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// Whether the panel has the focus.
    #[must_use]
    pub const fn with_focus(mut self, is_focused: bool) -> Self {
        self.is_focused = is_focused;
        self
    }

    /// The block, for `Block::inner` and for drawing. Title and hint are cut
    /// to `width`.
    ///
    /// ```
    /// use avandar_tui_widgets::Theme;
    /// use avandar_tui_widgets::layout::Panel;
    /// use ratatui::layout::Rect;
    ///
    /// let theme = Theme::from_background(None, false);
    /// let area = Rect::new(0, 0, 40, 10);
    /// let block = Panel::new("Reports")
    ///     .with_focus(true)
    ///     .to_block(area.width, &theme);
    /// assert_eq!(block.inner(area), Rect::new(1, 1, 38, 8));
    /// ```
    #[must_use]
    pub fn to_block(&self, width: u16, theme: &Theme) -> Block<'static> {
        let (border_type, role) = if self.is_focused {
            (BorderType::Thick, Role::Accent)
        } else {
            (BorderType::Plain, Role::Muted)
        };
        let border_style = theme.style(role);
        let to_title = |text: &str, role: Role| {
            create_border_text(text, width, border_style, theme.style(role))
        };
        let mut block = Block::bordered()
            .border_type(border_type)
            .border_style(border_style);
        if let Some(title) = to_title(&self.title, Role::Heading) {
            block = block.title_top(title);
        }
        let hint = self.hint.as_deref().unwrap_or_default();
        if let Some(hint) = to_title(hint, Role::Muted) {
            block = block.title_bottom(hint);
        }
        block
    }
}

/// `text` between two spaces, for a border `width` cells wide, or `None` when
/// no cell of it fits.
fn create_border_text(
    text: &str,
    width: u16,
    border_style: Style,
    style: Style,
) -> Option<Line<'static>> {
    // Two corners and the two spaces.
    let text = truncate_to_width(text, usize::from(width.saturating_sub(4)));
    // ratatui draws the text over the border, which would shine through.
    let mut clean = Style::new()
        .fg(Color::Reset)
        .remove_modifier(border_style.add_modifier);
    // A background of the border's would hide the text. The text's own stays.
    clean.bg = border_style.bg.map(|_| Color::Reset);
    let style = clean.patch(style);
    (!text.is_empty()).then(|| create_cluster_line(&format!(" {text} "), style))
}

/// `text` as a line ratatui gives `cell_width` cells.
///
/// ratatui sizes a title, and places what follows a span, by the width of the
/// span as one string, but places the clusters inside it one by one. So each
/// cluster is its own span. A cluster that is wider than its span counts is
/// followed by blanks, which land in cells it already covers and make the sum
/// right.
#[expect(
    clippy::disallowed_methods,
    reason = "ratatui places spans by its own measure of them"
)]
fn create_cluster_line(text: &str, style: Style) -> Line<'static> {
    let mut spans = Vec::new();
    for cluster in text.graphemes(true) {
        let span = Span::styled(cluster.to_owned(), style);
        let num_missing_cells = cell_width(cluster).saturating_sub(span.width());
        spans.push(span);
        if num_missing_cells > 0 {
            spans.push(Span::raw(" ".repeat(num_missing_cells)));
        }
    }
    Line::from(spans)
}
