//! The parser's events to logical lines.

use std::ops::Range;

use avandar_tui_widgets::style::Role;
use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use ratatui::style::Modifier;

use super::MarkdownSettings;
use super::containers::{Containers, INDENT, repeated_part, with_prefix};
use super::inline::InlineStyles;
use super::table_builder::TableBuilder;
use crate::document::logical_line::{LineKind, LogicalLine, PieceStyle};

/// The lines of `markdown`.
pub fn markdown_to_logical_lines(markdown: &str, settings: MarkdownSettings) -> Vec<LogicalLine> {
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut renderer = Renderer {
        settings,
        ..Renderer::default()
    };
    for (event, source) in Parser::new_ext(markdown, options).into_offset_iter() {
        renderer.read(event, &source);
    }
    renderer.finish_line();
    renderer.lines
}

/// The state of reading one text.
#[derive(Default)]
struct Renderer {
    settings: MarkdownSettings,
    lines: Vec<LogicalLine>,
    /// The line being read.
    line: LogicalLine,
    styles: InlineStyles,
    containers: Containers,
    /// Whether a blank row comes before the next line.
    is_blank_due: bool,
    /// Whether a quote or an item was just opened and holds no line yet.
    is_at_container_start: bool,
    /// The text of the open code block.
    code: Option<String>,
    table: Option<TableBuilder>,
    /// The open links: their addresses and where their text starts.
    links: Vec<(String, usize)>,
}

impl Renderer {
    fn read(&mut self, event: Event<'_>, source: &Range<usize>) {
        match event {
            Event::Start(tag) => self.open(tag, source),
            Event::End(tag) => self.close(tag, source),
            Event::Text(text) => match &mut self.code {
                Some(code) => code.push_str(&text),
                None => self.push_text(&text, self.styles.current()),
            },
            Event::Code(text) => self.push_text(&text, self.styles.code()),
            Event::SoftBreak => self.push_text(" ", self.styles.current()),
            Event::HardBreak => self.finish_line(),
            Event::Rule => self.push_block_line(LogicalLine {
                kind: LineKind::Rule,
                ..LogicalLine::default()
            }),
            Event::TaskListMarker(is_done) => self.containers.push_task_box(is_done),
            _ => {}
        }
    }

    fn open(&mut self, tag: Tag<'_>, source: &Range<usize>) {
        match tag {
            Tag::Emphasis => self.styles.push(None, Modifier::ITALIC),
            Tag::Strong => self.styles.push(None, Modifier::BOLD),
            Tag::Strikethrough => self.styles.push(None, Modifier::CROSSED_OUT),
            Tag::Image { .. } => self.styles.push(Some(Role::Muted), Modifier::empty()),
            Tag::Link { dest_url, .. } => {
                self.links.push((dest_url.into_string(), self.text().len()));
                self.styles.push(Some(Role::Accent), Modifier::UNDERLINED);
            }
            Tag::TableHead | Tag::TableRow => {
                if let Some(table) = &mut self.table {
                    table.start_row(source.end);
                }
            }
            block => self.open_block(block),
        }
    }

    fn open_block(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Heading { level, .. } => {
                self.finish_line();
                self.is_blank_due |= !self.is_at_container_start;
                let (role, modifiers) = heading_style(level);
                self.styles.push(Some(role), modifiers);
            }
            Tag::BlockQuote(_) => {
                self.finish_line();
                self.push_due_blank();
                self.containers.open_quote();
                self.is_at_container_start = true;
            }
            Tag::CodeBlock(_) => {
                self.finish_line();
                self.code = Some(String::new());
            }
            Tag::List(first_number) => {
                self.finish_marker();
                self.finish_line();
                self.containers.open_list(first_number);
            }
            Tag::HtmlBlock => self.finish_line(),
            Tag::Item => {
                self.finish_line();
                self.containers.open_item();
                self.is_at_container_start = true;
            }
            Tag::Table(alignments) => {
                self.finish_marker();
                self.finish_line();
                self.table = Some(TableBuilder::new(alignments));
            }
            _ => {}
        }
    }

    fn close(&mut self, tag: TagEnd, source: &Range<usize>) {
        match tag {
            TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough | TagEnd::Image => {
                self.styles.pop();
            }
            TagEnd::Link => self.close_link(),
            TagEnd::TableCell => {
                if let Some(table) = &mut self.table {
                    table.finish_cell(source);
                }
            }
            block => self.close_block(block),
        }
    }

    fn close_block(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph => {
                self.finish_line();
                self.is_blank_due |= !self.containers.is_in_list();
            }
            TagEnd::Heading(_) => {
                self.styles.pop();
                self.finish_line();
                self.is_blank_due = true;
            }
            TagEnd::BlockQuote(_) => {
                self.finish_line();
                self.containers.close();
                self.is_at_container_start = false;
            }
            TagEnd::CodeBlock => self.close_code_block(),
            TagEnd::List(_) => {
                self.containers.close_list();
                self.is_blank_due |= !self.containers.is_in_list();
            }
            TagEnd::Item => {
                self.finish_marker();
                self.finish_line();
                self.containers.close();
                self.is_at_container_start = false;
            }
            TagEnd::Table => {
                for line in self.table.take().map_or_else(Vec::new, TableBuilder::build) {
                    self.push_line(line, false);
                }
                self.is_blank_due = true;
            }
            _ => {}
        }
    }

    /// One line per line of code, blank ones included.
    fn close_code_block(&mut self) {
        let code = self.code.take().unwrap_or_default();
        let style = PieceStyle {
            role: Some(Role::Info),
            ..PieceStyle::default()
        };
        // A lone carriage return ends a line too, as in plain text.
        let code = code.replace("\r\n", "\n").replace('\r', "\n");
        for text in code.lines() {
            let mut line = LogicalLine {
                kind: LineKind::Preformatted,
                ..LogicalLine::default()
            };
            if !text.is_empty() {
                line.push_piece(text, style);
            }
            self.push_line(line, true);
        }
        self.is_blank_due = true;
    }

    fn close_link(&mut self) {
        if let Some((address, start)) = self.links.pop()
            && self.settings.has_link_addresses
            && !address.is_empty()
            && self.text().get(start..) != Some(address.as_str())
        {
            self.push_text(&format!(" ({address})"), self.styles.current());
        }
        self.styles.pop();
    }

    /// What was read of the open cell or line.
    fn text(&self) -> &str {
        self.table
            .as_ref()
            .map_or(self.line.text.as_str(), TableBuilder::cell_text)
    }

    fn push_text(&mut self, text: &str, style: PieceStyle) {
        // A line break that was written as a character reference.
        let text = text.replace(['\n', '\r'], " ");
        match &mut self.table {
            Some(table) => table.push_text(&text),
            None if text.is_empty() => {}
            None => self.line.push_piece(&text, style),
        }
    }

    /// Gives a marker without text a line of its own.
    fn finish_marker(&mut self) {
        if self.containers.is_marker_waiting() && self.line.pieces.is_empty() {
            self.push_line(LogicalLine::default(), false);
        }
    }

    /// Ends the line being read, if anything is on it.
    fn finish_line(&mut self) {
        if !self.line.pieces.is_empty() {
            let line = std::mem::take(&mut self.line);
            self.push_line(line, false);
        }
    }

    /// Adds a line that is a block of its own.
    fn push_block_line(&mut self, line: LogicalLine) {
        self.finish_marker();
        self.finish_line();
        self.push_line(line, false);
    }

    /// Adds a line after the blank row that is due, with the prefix of its
    /// place.
    fn push_line(&mut self, line: LogicalLine, is_code: bool) {
        self.push_due_blank();
        self.is_at_container_start = false;
        let mut prefix = self.containers.take_prefix();
        if is_code {
            prefix.push(repeated_part(INDENT));
        }
        self.lines.push(with_prefix(line, prefix));
    }

    fn push_due_blank(&mut self) {
        if std::mem::take(&mut self.is_blank_due) && !self.lines.is_empty() {
            let prefix = self.containers.blank_prefix();
            self.lines.push(with_prefix(LogicalLine::default(), prefix));
        }
    }
}

/// How a heading looks. The levels differ by modifiers too, so they can be
/// told apart without colors.
const fn heading_style(level: HeadingLevel) -> (Role, Modifier) {
    match level {
        HeadingLevel::H1 => (Role::Heading, Modifier::UNDERLINED),
        HeadingLevel::H2 => (Role::Heading, Modifier::empty()),
        _ => (Role::Accent, Modifier::BOLD.union(Modifier::ITALIC)),
    }
}
