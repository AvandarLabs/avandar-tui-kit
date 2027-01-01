//! How a document view behaves.

/// What happens to a line that is wider than the view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineOverflow {
    /// It continues on the next row.
    #[default]
    Wrap,
    /// It keeps one row, and the view scrolls sideways. A row holds at most
    /// 65,535 cells, so a longer line continues on the next one.
    Scroll,
}

/// How a [`DocumentState`](crate::DocumentState) behaves.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentSettings {
    /// Whether the view has a cursor. Without one, motions scroll.
    /// Default: `true`.
    pub has_cursor: bool,
    /// Prose, plain text and styled lines. Default: `Wrap`.
    pub text_overflow: LineOverflow,
    /// Markdown code lines. Default: `Scroll`.
    pub preformatted_overflow: LineOverflow,
}

impl Default for DocumentSettings {
    fn default() -> Self {
        Self {
            has_cursor: true,
            text_overflow: LineOverflow::Wrap,
            preformatted_overflow: LineOverflow::Scroll,
        }
    }
}
