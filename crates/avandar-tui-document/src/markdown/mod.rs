//! Markdown as a document, and as styled rows.

use avandar_tui_widgets::style::{Theme, WidthLimit};
use ratatui::text::Line;

mod containers;
mod inline;
mod renderer;
pub mod table;
mod table_builder;
#[cfg(test)]
mod tests;

use crate::document::Document;
use renderer::markdown_to_logical_lines;

/// What a rule and the horizontal edges of a table are made of.
pub const HORIZONTAL_LINE: &str = "─";

/// How markdown is rendered.
#[non_exhaustive]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MarkdownSettings {
    /// Writes a link's address after its text, in parentheses, unless the
    /// text is the address. Default: `false`.
    pub has_link_addresses: bool,
}

impl Document {
    /// Markdown, read once here and laid out when a width is known.
    ///
    /// CommonMark with tables, strikethrough and task lists. Raw HTML is not
    /// shown. A table cell is one row of plain text, and a cell too wide for
    /// its column is cut. A table too narrow for its columns becomes
    /// `Header: value` lines, with each header cut to 32 cells and 256 bytes.
    /// Quotes and lists nest at most 32 levels deep on screen: levels past 32
    /// are drawn at level 32, with their text and markers.
    pub fn from_markdown(markdown: impl Into<String>, settings: MarkdownSettings) -> Self {
        let source = markdown.into();
        let lines = markdown_to_logical_lines(&source, settings);
        Self::from_logical_lines(source, lines)
    }
}

/// Markdown as styled rows no wider than `width`.
///
/// The same as `Document::from_markdown(..).to_lines(..)`, for output that
/// needs no document.
#[must_use]
pub fn markdown_to_lines(
    markdown: &str,
    width: WidthLimit,
    theme: &Theme,
    settings: &MarkdownSettings,
) -> Vec<Line<'static>> {
    Document::from_markdown(markdown, settings.clone()).to_lines(width, theme)
}
