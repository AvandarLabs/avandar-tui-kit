//! A message that stays, on as many rows as it needs.

use ratatui::layout::Size;
use ratatui::text::Line;
use ratatui::widgets::Widget;

use crate::draw::{LinesWidget, push_text};
use crate::style::theme::{Palette, Role, Theme};
use crate::style::width::WidthLimit;
use crate::style::wrap::{wrap_line, wrapped_height};

#[cfg(test)]
mod tests;

/// A message that stays until the app removes it, wrapped to as many rows as
/// it needs.
///
/// ```
/// use avandar_tui_widgets::Role;
/// use avandar_tui_widgets::layout::Banner;
///
/// let banner = Banner::new(Role::Error, "error", "the file could not be saved");
/// assert_eq!(banner.num_rows(20), 2);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Banner {
    role: Role,
    label: String,
    message: String,
}

impl Banner {
    /// `label` names the kind in a word, `error` for one, so color is not
    /// needed to tell. It is drawn in `role`, and the message in `Value`.
    pub fn new(role: Role, label: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            role,
            label: label.into(),
            message: message.into(),
        }
    }

    /// The rows the banner takes at `width` cells, for an app that sizes its
    /// layout from the text.
    #[must_use]
    pub fn num_rows(&self, width: u16) -> u16 {
        let theme = Theme::from_palette(Palette::NoColor);
        let num_rows = wrapped_height(&self.create_lines(&theme), width);
        u16::try_from(num_rows).unwrap_or(u16::MAX)
    }

    /// The label and the message, one or more lines per line of the message.
    /// None at all at `WidthLimit::Cells(0)`.
    ///
    /// A line break ends a row, so one at the end of the message adds no empty
    /// row. With `WidthLimit::Natural`, write a line break after every row, the
    /// last one too: a message that ends in a line break then comes out as it
    /// was given.
    #[must_use]
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>> {
        let lines = self.create_lines(theme);
        match width {
            WidthLimit::Natural => lines,
            WidthLimit::Cells(width) => lines
                .iter()
                .flat_map(|line| wrap_line(line, width))
                .collect(),
        }
    }

    /// A widget that draws the banner from the top of its area. What does not
    /// fit is not drawn: [`num_rows`](Self::num_rows) says how many rows it
    /// takes.
    #[must_use]
    pub fn to_widget<'a>(&'a self, theme: &'a Theme) -> impl Widget + 'a {
        LinesWidget(move |size: Size| self.to_lines(WidthLimit::Cells(size.width), theme))
    }

    /// A line for each line of the message, the first one after the label.
    fn create_lines(&self, theme: &Theme) -> Vec<Line<'static>> {
        let message = self.message.strip_suffix('\n').unwrap_or(&self.message);
        message
            .split('\n')
            .enumerate()
            .map(|(index, text)| {
                let mut spans = Vec::new();
                if index == 0 && !self.label.is_empty() {
                    let label = format!("{}: ", self.label);
                    push_text(&mut spans, &label, theme.style(self.role));
                }
                push_text(&mut spans, text, theme.style(Role::Value));
                spans.into()
            })
            .collect()
    }
}
