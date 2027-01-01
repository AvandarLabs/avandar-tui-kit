//! One row that says the most important thing there is to say.

use std::time::Instant;

use ratatui::layout::Size;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;

use crate::draw::{LinesWidget, count_cells, push_text};
use crate::style::fit::{join_to_width, truncate_line};
use crate::style::theme::{Role, Theme};
use crate::style::width::{WidthLimit, line_to_portable};

#[cfg(test)]
mod tests;

/// Between a message and the pinned text where nothing sets a width.
const NATURAL_GAP: &str = "  ";

/// Which message a status line shows, strongest first.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StatusTier {
    /// An answer to something the person just did.
    Flash,
    /// Something running.
    Background,
    /// Something wrong that stays wrong.
    Warning,
    /// What keys do.
    Hint,
}

impl StatusTier {
    const fn role(self) -> Role {
        match self {
            Self::Flash => Role::Value,
            Self::Background => Role::Info,
            Self::Warning => Role::Warning,
            Self::Hint => Role::Muted,
        }
    }
}

/// How long a flash stays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlashEnd {
    /// Until the next key press.
    NextKey,
    /// Until this moment, whatever is pressed.
    At(Instant),
}

/// What a key press or a tick did to a status line.
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusOutcome {
    /// Nothing changed.
    Ignored,
    /// A flash ended. Draw again.
    Expired,
}

/// One row that shows the strongest of up to four messages.
///
/// A message without a style of its own takes the one of its tier. The
/// alignment of a message or of the pinned text is ignored.
///
/// ```
/// use avandar_tui_widgets::layout::{FlashEnd, StatusLine, StatusOutcome, StatusTier};
///
/// let mut status = StatusLine::new();
/// status.set_hint(Some("Enter opens".into()));
/// status.flash("Copied 3 lines".into(), FlashEnd::NextKey);
/// assert_eq!(status.visible_tier(), Some(StatusTier::Flash));
///
/// // On every key press, before the key is handled.
/// assert_eq!(status.clear_on_key(), StatusOutcome::Expired);
/// assert_eq!(status.visible_tier(), Some(StatusTier::Hint));
/// ```
#[derive(Debug, Clone, Default)]
pub struct StatusLine {
    flash: Option<(Line<'static>, FlashEnd)>,
    background: Option<Line<'static>>,
    warning: Option<Line<'static>>,
    hint: Option<Line<'static>>,
    pinned: Option<Line<'static>>,
}

impl StatusLine {
    /// A line with nothing to say.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Show `message` above everything else until `end`. It replaces the flash
    /// before it.
    pub fn flash(&mut self, message: Line<'static>, end: FlashEnd) {
        self.flash = Some((message, end));
    }

    /// Say that something is running, or that it no longer is.
    pub fn set_background(&mut self, message: Option<Line<'static>>) {
        self.background = message;
    }

    /// Say that something is wrong, or that it no longer is.
    pub fn set_warning(&mut self, message: Option<Line<'static>>) {
        self.warning = message;
    }

    /// Say what keys do.
    pub fn set_hint(&mut self, message: Option<Line<'static>>) {
        self.hint = message;
    }

    /// Shown at the right end beside any message, for the one thing that must
    /// always be visible. In a row too narrow for both, it is shown alone.
    /// Without a style of its own it is `Muted`.
    pub fn set_pinned(&mut self, message: Option<Line<'static>>) {
        self.pinned = message;
    }

    /// The tier of the message on screen, or `None` when there is no message.
    #[must_use]
    pub fn visible_tier(&self) -> Option<StatusTier> {
        self.visible_message().map(|(tier, _)| tier)
    }

    fn visible_message(&self) -> Option<(StatusTier, &Line<'static>)> {
        let flash = self.flash.as_ref().map(|(message, _)| message);
        [
            (StatusTier::Flash, flash),
            (StatusTier::Background, self.background.as_ref()),
            (StatusTier::Warning, self.warning.as_ref()),
            (StatusTier::Hint, self.hint.as_ref()),
        ]
        .into_iter()
        .find_map(|(tier, message)| Some((tier, message?)))
    }

    /// Call on every key press, before the key is handled.
    pub fn clear_on_key(&mut self) -> StatusOutcome {
        self.end_flash_if(|end| end == FlashEnd::NextKey)
    }

    /// When to call [`tick`](Self::tick) next.
    #[must_use]
    pub const fn next_deadline(&self) -> Option<Instant> {
        match self.flash {
            Some((_, FlashEnd::At(deadline))) => Some(deadline),
            _ => None,
        }
    }

    /// End a flash whose moment has come.
    pub fn tick(&mut self, now: Instant) -> StatusOutcome {
        self.end_flash_if(|end| matches!(end, FlashEnd::At(deadline) if deadline <= now))
    }

    fn end_flash_if(&mut self, has_ended: impl FnOnce(FlashEnd) -> bool) -> StatusOutcome {
        if self.flash.take_if(|(_, end)| has_ended(*end)).is_some() {
            StatusOutcome::Expired
        } else {
            StatusOutcome::Ignored
        }
    }

    /// One row, or none when `width` is 0.
    #[must_use]
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>> {
        let message = self
            .visible_message()
            .map_or_else(Line::default, |(tier, message)| {
                with_default_style(message, theme.style(tier.role()))
            });
        let pinned = self.pinned.as_ref().map_or_else(Line::default, |pinned| {
            with_default_style(pinned, theme.style(Role::Muted))
        });
        match width {
            WidthLimit::Natural => vec![join_natural(&message, &pinned)],
            WidthLimit::Cells(0) => Vec::new(),
            WidthLimit::Cells(width) => vec![join_to_row(&message, &pinned, width)],
        }
    }

    /// A widget that draws the line on the first row of its area.
    #[must_use]
    pub fn to_widget<'a>(&'a self, theme: &'a Theme) -> impl Widget + 'a {
        LinesWidget(move |size: Size| self.to_lines(WidthLimit::Cells(size.width), theme))
    }
}

/// `line` in `style`, unless it has a style, and without an alignment: the
/// row decides where its texts go.
fn with_default_style(line: &Line<'static>, style: Style) -> Line<'static> {
    let mut line = line.clone();
    line.alignment = None;
    if line.style == Style::new() {
        line.style = style;
    }
    line
}

/// Both texts on a row of `width` cells. The pinned one goes last.
fn join_to_row(message: &Line<'static>, pinned: &Line<'static>, width: u16) -> Line<'static> {
    let width_in_cells = usize::from(width);
    let pinned_cells = count_portable_cells(pinned);
    // Alone, the message keeps the style of its line, which a join would move
    // into its spans.
    if pinned_cells == 0 {
        return truncate_line(message, width_in_cells);
    }
    // One cell of the message, and the space between the two.
    let message_cells = 2 * count_portable_cells(message).min(1);
    if pinned_cells + message_cells > width_in_cells {
        return truncate_line(pinned, width_in_cells);
    }
    join_to_width(message, pinned, width)
}

fn count_portable_cells(line: &Line<'static>) -> usize {
    count_cells(&line_to_portable(line).spans)
}

/// Both texts as the app gave them.
fn join_natural(message: &Line<'static>, pinned: &Line<'static>) -> Line<'static> {
    let mut spans: Vec<Span<'static>> = Vec::new();
    if pinned.spans.iter().all(|span| span.content.is_empty()) {
        for span in &message.spans {
            push_text(&mut spans, &span.content, span.style);
        }
        return Line {
            spans,
            style: message.style,
            alignment: message.alignment,
        };
    }
    for (index, line) in [message, pinned].into_iter().enumerate() {
        if index > 0 && !spans.is_empty() {
            push_text(&mut spans, NATURAL_GAP, Style::new());
        }
        for span in &line.spans {
            push_text(&mut spans, &span.content, line.style.patch(span.style));
        }
    }
    spans.into()
}
