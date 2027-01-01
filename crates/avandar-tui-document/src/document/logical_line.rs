//! One line of a document before it is wrapped: what it says and how each part
//! of it looks. The look names roles, so it does not depend on a theme.

use std::ops::Range;

use avandar_tui_widgets::style::{Palette, Role, Theme};
use ratatui::layout::Alignment;
use ratatui::style::Style;
use ratatui::text::Line;

/// A line before wrapping.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct LogicalLine {
    /// What the line says. The cursor walks through it and copies slice it.
    pub text: String,
    /// The parts of `text` after its prefix, in order and without gaps.
    pub pieces: Vec<LinePiece>,
    /// What is drawn before the pieces.
    pub prefix: Vec<PrefixPart>,
    /// The style of the whole row.
    pub style: Style,
    /// Where the row stands in a view that is wider.
    pub alignment: Option<Alignment>,
    /// What the line is, which decides how it is laid out.
    pub kind: LineKind,
}

/// What a logical line is.
#[derive(Clone, PartialEq, Eq, Default)]
pub enum LineKind {
    /// Prose, plain text or a line the app styled.
    #[default]
    Text,
    /// A line whose columns mean something, such as code.
    #[cfg(feature = "markdown")]
    Preformatted,
    /// A line across the whole width.
    #[cfg(feature = "markdown")]
    Rule,
    /// One row of a table.
    #[cfg(feature = "markdown")]
    TableRow(crate::markdown::table::TableRow),
}

/// A part of a line's text drawn in one style.
#[derive(Clone, PartialEq, Eq)]
pub struct LinePiece {
    /// The bytes of the line's text.
    pub range: Range<usize>,
    /// How they look.
    pub style: PieceStyle,
}

/// How a piece looks, once a theme is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PieceStyle {
    /// The role whose style comes first.
    pub role: Option<Role>,
    /// What is added to it.
    pub style: Style,
    /// Whether the piece gets backticks when there are no colors.
    pub is_code: bool,
}

impl PieceStyle {
    /// The style in `theme`.
    pub fn to_style(self, theme: &Theme) -> Style {
        self.role
            .map_or_else(Style::default, |role| theme.style(role))
            .patch(self.style)
    }

    /// Whether the piece is marked as code with backticks in `theme`.
    pub fn has_backticks(self, theme: &Theme) -> bool {
        self.is_code && theme.palette() == Palette::NoColor
    }
}

/// Something drawn before the text of a line.
#[derive(Clone, PartialEq, Eq)]
pub struct PrefixPart {
    /// What the first row shows.
    pub text: String,
    /// Whether `text` is part of what the line says, as a list marker is.
    pub is_text: bool,
    /// Whether later rows repeat it. Otherwise they are indented as far.
    pub is_repeated: bool,
}

impl LogicalLine {
    /// A line of plain text.
    pub fn from_plain_text(text: &str) -> Self {
        let piece = LinePiece {
            range: 0..text.len(),
            style: PieceStyle::default(),
        };
        Self {
            text: text.to_owned(),
            pieces: if text.is_empty() {
                Vec::new()
            } else {
                vec![piece]
            },
            ..Self::default()
        }
    }

    /// A line the app styled.
    pub fn from_styled_line(line: &Line<'_>) -> Self {
        let mut logical_line = Self {
            style: line.style,
            alignment: line.alignment,
            ..Self::default()
        };
        for span in &line.spans {
            let style = PieceStyle {
                style: span.style,
                ..PieceStyle::default()
            };
            logical_line.push_piece(&span.content, style);
        }
        logical_line
    }

    /// Adds text at the end.
    pub fn push_piece(&mut self, text: &str, style: PieceStyle) {
        let start = self.text.len();
        self.text.push_str(text);
        self.pieces.push(LinePiece {
            range: start..self.text.len(),
            style,
        });
    }
}
