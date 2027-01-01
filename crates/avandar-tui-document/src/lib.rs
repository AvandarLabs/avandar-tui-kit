//! Reading in a [ratatui](https://ratatui.rs) app: plain text, lines the app
//! styled and markdown in one view that scrolls, logs that follow their end,
//! and opening the file or address a text names.
//!
//! | Part | A thin layer over | What this crate adds | Use the base crate instead when |
//! | --- | --- | --- | --- |
//! | Markdown (`markdown`) | [`pulldown-cmark`](https://docs.rs/pulldown-cmark) | Styled, wrapped terminal rows with tables measured in cells and the toolkit's color roles | You need HTML, or your own layout from the parser's events |
//! | Opening | [`open`](https://docs.rs/open) | One trait, revealing a file, an editor in a new tmux window, and command lines a test can read | You only open a file or a URL with the system handler |
//! | Documents, logs, targets | nothing | The view, the following log and the token parser are this crate's own | A plain `Paragraph` with a scroll offset is enough |
//!
//! A [`Document`] holds the text. A [`DocumentState`] has the cursor, the
//! scroll position and the rows of the last layout, and draws them:
//!
//! ```
//! use avandar_tui_document::{Document, DocumentMotion, DocumentSettings, DocumentState};
//! use avandar_tui_widgets::Theme;
//! use ratatui::layout::Size;
//!
//! let document = Document::from_text("one two  three\nfour");
//! let mut state = DocumentState::new(document, DocumentSettings::default());
//! let theme = Theme::from_background(None, false);
//! let size = Size::new(8, 2);
//!
//! // Drawing does this. A host that uses only the rows calls it itself.
//! state.lay_out(size, &theme);
//! let _ = state.apply(DocumentMotion::Down(2));
//!
//! let rows: Vec<String> = state.to_lines(size, &theme).iter().map(|row| row.to_string()).collect();
//! assert_eq!(rows, ["three", "four"]);
//! ```
//!
//! In a frame:
//!
//! ```no_run
//! # use avandar_tui_document::DocumentState;
//! # use avandar_tui_widgets::Theme;
//! # use ratatui::{Frame, layout::Rect};
//! # fn draw(frame: &mut Frame<'_>, state: &mut DocumentState, theme: &Theme, area: Rect) {
//! frame.render_widget(state.to_widget_mut(theme), area);
//! if let Some(position) = state.cursor_screen_position(area) {
//!     frame.set_cursor_position(position);
//! }
//! # }
//! ```
//!
//! # Logs
//!
//! A [`LogState`] is a view over lines that keep coming. It shows the newest
//! until the reader scrolls away. The app pushes lines, or reads the end of a
//! file with [`LogTail::read`] when it wants to and replaces them.
//!
//! # Opening
//!
//! [`DocumentState::target_under_cursor`], [`Target::from_token`] and
//! [`find_urls`] say what a text names. An [`Opener`] opens it:
//! [`SystemOpener`] with the system's program, [`RevealOpener`] in the file
//! manager (not on Windows yet), [`TmuxWindowOpener`] in an editor,
//! [`CommandOpener`] with a command line the app builds. What would be run is a
//! [`CommandLine`], a value a test can compare.
//!
//! # What a copy returns
//!
//! Rows are for drawing only. A wrap drops spaces, an emoji sequence is drawn
//! in a plainer form, and a quote's bar or a table's border was never in the
//! text. So nothing here reads text back from cells:
//! [`DocumentState::positions_between`] turns two cells into a range of the
//! document's text, and [`Document::source_text`] returns that text.
//!
//! For plain text it is a piece of the source. For markdown it is what the
//! lines say: list and task markers as they are drawn, and no markup. The
//! markdown itself is [`Document::source`].
//!
//! # Features
//!
//! | Feature | Adds |
//! | --- | --- |
//! | `markdown` | `Document::from_markdown` and `markdown_to_lines` |
//! | `mouse` | `DocumentSurface`, for selecting text with `ratatui-mouse` |
//!
//! Both are off by default. Nothing here writes to the terminal. Files are
//! read by [`LogTail::read`] and [`is_text_file`], and programs are started by
//! the openers and [`CommandLine::run`], when the app calls them.

#![cfg_attr(docsrs, feature(doc_cfg))]

/// Compiles the README's examples.
#[cfg(all(doctest, feature = "markdown"))]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;

mod document;
mod error;
mod log;
#[cfg(feature = "markdown")]
mod markdown;
mod open;
mod row_paint;
mod row_window;
#[cfg(feature = "mouse")]
mod surface;
mod target;

pub use document::{
    Document, DocumentCell, DocumentMotion, DocumentOutcome, DocumentPosition, DocumentRow,
    DocumentSettings, DocumentState, DocumentView, LineOverflow,
};
pub use error::DocumentError;
pub use log::tail::{LogTail, TailSettings};
pub use log::view::LogView;
pub use log::{LogOutcome, LogSettings, LogState};
#[cfg(feature = "markdown")]
pub use markdown::{MarkdownSettings, markdown_to_lines};
pub use open::command_line::CommandLine;
pub use open::editor::{EditorCommand, TmuxWindowOpener};
pub use open::platform::Platform;
pub use open::reveal::{RevealAction, RevealOpener};
pub use open::text_file::{is_probably_text, is_text_file};
pub use open::{CommandOpener, Opener, SystemOpener};
#[cfg(feature = "mouse")]
pub use surface::DocumentSurface;
pub use target::token::token_at;
pub use target::urls::find_urls;
pub use target::{PathStyle, PathTarget, Target};
