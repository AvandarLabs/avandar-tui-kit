//! A view draws the rows it returns as lines, and no others.

mod common;

use avandar_tui_document::{
    Document, DocumentMotion, DocumentOutcome, DocumentSettings, DocumentState, LineOverflow,
    LogSettings, LogState,
};
use common::{FAMILY, dark_theme, drawn_rows, lines_to_text};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect, Size};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;

#[test]
fn document_cells_follow_graphemes() {
    use ratatui::style::Color;
    for line in [
        Line::from(vec!["\u{0644}\u{0627}".red(), "X".blue()]),
        Line::from(vec!["\u{0644}".red(), "\u{0627}".red(), "X".blue()]),
    ] {
        let area = Rect::new(0, 0, 3, 1);
        let mut buffer = Buffer::empty(area);
        let mut state = common::create_view_without_cursor(Document::from_lines([line]), 3, 1);
        state.to_widget_mut(&dark_theme()).render(area, &mut buffer);
        let row = &state.rows()[0];
        assert_eq!(row.source_at(0), Some(0..2));
        assert_eq!(row.source_at(1), Some(2..4));
        assert_eq!(row.source_at(2), Some(4..5));
        assert_eq!(row.column_of(4), 2);
        for (column, symbol) in [(0, "\u{0644}"), (1, "\u{0627}"), (2, "X")] {
            assert_eq!(buffer[(column, 0)].symbol(), symbol);
            let expected = if column == 2 { Color::Blue } else { Color::Red };
            assert_eq!(buffer[(column, 0)].fg, expected);
        }
    }
}

fn styled_document() -> Document {
    Document::from_lines(styled_lines())
}

fn styled_lines() -> [Line<'static>; 5] {
    [
        Line::from(vec![
            Span::raw("plain "),
            "red words".red(),
            Span::raw(" 界界 end"),
        ]),
        Line::styled("a line with a background", Style::new().on_blue()),
        Line::default(),
        Line::from(format!("tab\tand {FAMILY} family")),
        Line::from("the last line of a document that is longer than a small view"),
    ]
}

/// What `lines` look like in an area of `size`.
fn draw_lines(lines: &[Line<'static>], size: Size) -> Buffer {
    let mut buffer = Buffer::empty(Rect::from((Position::ORIGIN, size)));
    for (line, row) in lines.iter().zip(buffer.area.rows()) {
        line.render(row, &mut buffer);
    }
    buffer
}

fn assert_widget_draws_its_lines(
    document: &Document,
    settings: &DocumentSettings,
    motion: DocumentMotion,
) {
    let theme = dark_theme();
    for width in 0..=40 {
        for height in 0..=12 {
            let size = Size::new(width, height);
            let mut state = DocumentState::new(document.clone(), settings.clone());
            state.lay_out(size, &theme);
            assert_eq!(state.apply(motion), DocumentOutcome::Consumed);
            let lines = state.to_lines(size, &theme);
            let mut buffer = Buffer::empty(Rect::from((Position::ORIGIN, size)));
            state.to_widget_mut(&theme).render(buffer.area, &mut buffer);
            assert_eq!(buffer, draw_lines(&lines, size), "at {size}");
            assert_eq!(
                state.to_lines(size, &theme),
                lines,
                "after drawing at {size}"
            );
        }
    }
}

#[test]
fn the_widget_draws_its_lines_at_every_size() {
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(5, 1)).unwrap();
    let text = Document::from_text(format!("界{FAMILY}X"));
    let mut state = common::create_view_without_cursor(text, 5, 1);
    let theme = dark_theme();
    terminal
        .draw(|frame| frame.render_widget(state.to_widget_mut(&theme), frame.area()))
        .unwrap();
    let buffer = terminal.backend().buffer();
    assert_eq!(buffer[(0, 0)].symbol(), "界");
    assert_eq!(buffer[(2, 0)].symbol(), common::FIRST_PERSON);
    assert_eq!(buffer[(4, 0)].symbol(), "X");

    let document = styled_document();
    let mut settings = DocumentSettings::default();
    assert_widget_draws_its_lines(&document, &settings, DocumentMotion::Down(3));
    settings.text_overflow = LineOverflow::Scroll;
    assert_widget_draws_its_lines(&document, &settings, DocumentMotion::RowEnd);
    settings.has_cursor = false;
    assert_widget_draws_its_lines(&document, &settings, DocumentMotion::Right(7));
}

#[cfg(feature = "markdown")]
#[test]
fn the_widget_draws_the_lines_of_markdown_at_every_size() {
    let markdown =
        "# One\n\n> - two three\n\n```\n\tcode 界\n```\n\n| a | b |\n| --- | --- |\n| c | d |";
    let settings = avandar_tui_document::MarkdownSettings::default();
    let document = Document::from_markdown(markdown, settings);
    let settings = DocumentSettings::default();
    assert_widget_draws_its_lines(&document, &settings, DocumentMotion::Down(4));
    assert_widget_draws_its_lines(&document, &settings, DocumentMotion::End);
}

#[test]
fn a_log_draws_its_lines_at_every_size() {
    let theme = dark_theme();
    for (overflow, rows) in [(LineOverflow::Wrap, 0), (LineOverflow::Scroll, -2)] {
        for width in 0..=40 {
            for height in 0..=12 {
                let size = Size::new(width, height);
                let mut settings = LogSettings::default();
                settings.overflow = overflow;
                let mut log = LogState::new(settings);
                log.replace_lines(styled_lines());
                log.lay_out(size, &theme);
                log.scroll_by(rows);
                log.push_line("one more line");
                let lines = log.to_lines(size, &theme);
                let mut buffer = Buffer::empty(Rect::from((Position::ORIGIN, size)));
                log.to_widget_mut(&theme).render(buffer.area, &mut buffer);
                assert_eq!(buffer, draw_lines(&lines, size), "at {size}");
                assert_eq!(log.to_lines(size, &theme), lines, "after drawing at {size}");
                assert_eq!(log.page_rows(), height);
            }
        }
    }
}

#[test]
fn a_size_without_cells_gives_no_rows_and_forgets_nothing() {
    let theme = dark_theme();
    let mut state = DocumentState::new(styled_document(), DocumentSettings::default());
    state.lay_out(Size::new(12, 3), &theme);
    let _ = state.apply(DocumentMotion::Down(5));
    let before = state.to_lines(Size::new(12, 3), &theme);
    for size in [Size::new(0, 3), Size::new(12, 0), Size::ZERO] {
        assert_eq!(state.to_lines(size, &theme), []);
        state.lay_out(size, &theme);
        assert_eq!(state.rows().len(), 0);
        assert_eq!(state.cursor_cell(), None);
    }
    assert_eq!(state.to_lines(Size::new(12, 3), &theme), before);
}

#[test]
fn drawing_stays_inside_the_buffer() {
    let mut state = DocumentState::new(styled_document(), DocumentSettings::default());
    let mut buffer = Buffer::empty(Rect::new(0, 0, 10, 4));
    let area = Rect::new(5, 2, 20, 20);
    state.to_widget_mut(&dark_theme()).render(area, &mut buffer);
    assert_eq!(state.page_rows(), 2);
    assert_eq!(drawn_rows(&state)[0], "plain");
}

#[test]
fn a_wide_character_at_the_edge_of_a_sideways_view_is_a_space() {
    let mut settings = DocumentSettings::default();
    settings.has_cursor = false;
    settings.text_overflow = LineOverflow::Scroll;
    let mut state = DocumentState::new(Document::from_text("a界b界c"), settings);
    let size = Size::new(3, 1);
    state.lay_out(size, &dark_theme());
    let mut shown = Vec::new();
    for _ in 0..5 {
        shown.extend(lines_to_text(&state.to_lines(size, &dark_theme())));
        let _ = state.apply(DocumentMotion::Right(1));
    }
    assert_eq!(shown, ["a界", "界b", " b ", "b界", "界c"]);
}

#[test]
fn a_row_scrolled_past_its_text_keeps_its_style() {
    let mut settings = DocumentSettings::default();
    settings.has_cursor = false;
    settings.text_overflow = LineOverflow::Scroll;
    let document = Document::from_lines([
        Line::styled("ab", Style::new().on_blue()),
        Line::from("0123456789"),
        Line::styled("", Style::new().on_blue()),
    ]);
    let mut state = DocumentState::new(document, settings);
    let mut buffer = Buffer::empty(Rect::new(0, 0, 4, 3));
    state.lay_out(buffer.area.as_size(), &dark_theme());
    // A line without cells paints nothing, scrolled or not.
    let mut unscrolled = Buffer::empty(buffer.area);
    state
        .to_widget_mut(&dark_theme())
        .render(unscrolled.area, &mut unscrolled);
    assert_eq!(unscrolled[(0, 2)].bg, ratatui::style::Color::Reset);
    assert_eq!(
        state.apply(DocumentMotion::Right(5)),
        DocumentOutcome::Consumed
    );
    state
        .to_widget_mut(&dark_theme())
        .render(buffer.area, &mut buffer);
    for column in 0..4 {
        assert_eq!(buffer[(column, 0)].bg, ratatui::style::Color::Blue);
        assert_eq!(buffer[(column, 2)].bg, unscrolled[(column, 2)].bg);
    }
    let lines = state.to_lines(buffer.area.as_size(), &dark_theme());
    assert_eq!(buffer, draw_lines(&lines, buffer.area.as_size()));
}

#[test]
fn a_view_draws_in_its_area_and_nowhere_else() {
    let document = Document::from_text("abc\ndef\nghi");
    let mut state = common::create_view_without_cursor(document, 3, 2);
    let mut buffer = Buffer::filled(Rect::new(0, 0, 7, 4), ratatui::buffer::Cell::new("."));
    let area = Rect::new(2, 1, 3, 2);
    state.to_widget_mut(&dark_theme()).render(area, &mut buffer);
    let expected = Buffer::with_lines([".......", "..abc..", "..def..", "......."]);
    assert_eq!(buffer, expected);
}
