//! The scroll position follows the cursor, and takes it along.

mod common;

#[cfg(feature = "markdown")]
use avandar_tui_document::MarkdownSettings;
use avandar_tui_document::{
    Document, DocumentMotion, DocumentOutcome, DocumentSettings, DocumentState, LineOverflow,
};
use avandar_tui_widgets::style::{Palette, Theme};
use common::{cell, create_view, dark_theme, drawn_rows, lines_to_text, position};
use ratatui::layout::{Position, Rect, Size};

const DIGITS: &str = "0\n1\n2\n3\n4\n5\n6\n7\n8\n9";

fn lay_out_after(state: &mut DocumentState, motion: DocumentMotion) -> usize {
    assert_eq!(state.apply(motion), DocumentOutcome::Consumed);
    let size = Size::new(5, state.page_rows());
    state.lay_out(size, &dark_theme());
    state.scroll_offset().row
}

#[test]
fn it_follows_the_cursor_by_the_smallest_distance() {
    let mut state = create_view(Document::from_text(DIGITS), 5, 4);
    assert_eq!(lay_out_after(&mut state, DocumentMotion::Down(3)), 0);
    assert_eq!(lay_out_after(&mut state, DocumentMotion::Down(1)), 1);
    assert_eq!(lay_out_after(&mut state, DocumentMotion::Up(3)), 1);
    assert_eq!(lay_out_after(&mut state, DocumentMotion::Up(1)), 0);
    assert_eq!(lay_out_after(&mut state, DocumentMotion::End), 6);
}

#[test]
fn lines_for_a_view_follow_a_motion_before_the_next_layout() {
    let mut state = create_view(Document::from_text(DIGITS), 5, 3);
    let _ = state.apply(DocumentMotion::Down(5));
    let lines = state.to_lines(Size::new(5, 3), &dark_theme());
    assert_eq!(lines_to_text(&lines), ["3", "4", "5"]);
    assert_eq!(state.scroll_offset(), cell(0, 0));
}

#[test]
fn it_carries_a_cursor_that_would_leave_the_view() {
    let mut state = create_view(Document::from_text("abc\nabc\na\nabc\nabc\nabc"), 5, 2);
    let _ = state.apply(DocumentMotion::Right(2));
    assert_eq!(state.scroll_by(1), 1);
    assert_eq!(state.cursor(), Some(position(1, 2)));
    assert_eq!(state.scroll_by(1), 1);
    assert_eq!(state.cursor(), Some(position(2, 0)));
    assert_eq!(state.scroll_by(1), 1);
    assert_eq!(state.cursor(), Some(position(3, 2)));
    assert_eq!(state.scroll_by(-3), -3);
    assert_eq!(state.cursor(), Some(position(1, 2)));
    state.lay_out(Size::new(5, 2), &dark_theme());
    assert_eq!(state.scroll_offset(), cell(0, 0));
}

#[test]
fn the_ends_take_the_cursor_with_them() {
    let mut state = create_view(Document::from_text(DIGITS), 5, 4);
    state.scroll_to_end();
    assert_eq!(state.scroll_offset(), cell(6, 0));
    assert_eq!(state.cursor(), Some(position(9, 0)));
    state.scroll_to_start();
    assert_eq!(state.scroll_offset(), cell(0, 0));
    assert_eq!(state.cursor(), Some(position(0, 0)));
}

#[test]
fn it_follows_the_cursor_sideways_or_a_chosen_column() {
    let mut settings = DocumentSettings::default();
    settings.text_overflow = LineOverflow::Scroll;
    let mut state = DocumentState::new(Document::from_text("0123456789abcdefghij"), settings);
    let size = Size::new(5, 1);
    state.lay_out(size, &dark_theme());
    let _ = state.apply(DocumentMotion::Right(7));
    state.lay_out(size, &dark_theme());
    assert_eq!(state.scroll_offset(), cell(0, 3));
    state.follow_column(Some(15));
    state.lay_out(size, &dark_theme());
    assert_eq!(state.scroll_offset(), cell(0, 11));
    state.follow_column(None);
    state.lay_out(size, &dark_theme());
    assert_eq!(state.scroll_offset(), cell(0, 7));
    let _ = state.apply(DocumentMotion::Right(99));
    state.lay_out(size, &dark_theme());
    assert_eq!(state.scroll_offset(), cell(0, 16));
}

#[test]
fn a_scroll_that_moves_nothing_leaves_the_cursor_where_it_went() {
    let mut state = create_view(Document::from_text(DIGITS), 5, 4);
    let _ = state.apply(DocumentMotion::Down(6));
    assert_eq!(state.scroll_by(0), 0);
    assert_eq!(state.cursor(), Some(position(6, 0)));
}

#[test]
fn an_empty_line_brings_a_sideways_view_back_to_it() {
    let mut settings = DocumentSettings::default();
    settings.text_overflow = LineOverflow::Scroll;
    let mut state = DocumentState::new(Document::from_text("0123456789\n\nabcdefghij"), settings);
    let size = Size::new(5, 3);
    state.lay_out(size, &dark_theme());
    let _ = state.apply(DocumentMotion::Right(8));
    state.lay_out(size, &dark_theme());
    assert_eq!(state.scroll_offset(), cell(0, 4));
    let _ = state.apply(DocumentMotion::Down(1));
    state.lay_out(size, &dark_theme());
    assert_eq!(state.cursor_cell(), Some(cell(1, 0)));
    assert_eq!(state.scroll_offset(), cell(0, 0));
    let _ = state.apply(DocumentMotion::Down(1));
    state.lay_out(size, &dark_theme());
    assert_eq!(state.cursor_cell(), Some(cell(2, 8)));
    assert_eq!(state.scroll_offset(), cell(0, 4));
}

#[test]
fn a_scroll_starts_from_where_a_waiting_motion_goes() {
    let text = (0..100).map(|line| line.to_string()).collect::<Vec<_>>();
    let mut state = create_view(Document::from_text(text.join("\n")), 5, 4);
    let _ = state.apply(DocumentMotion::End);
    assert_eq!(state.scroll_by(1), 0);
    assert_eq!(state.cursor(), Some(position(99, 0)));
    assert_eq!(state.scroll_offset(), cell(96, 0));
    let _ = state.apply(DocumentMotion::Start);
    assert_eq!(state.scroll_by(1), 1);
    assert_eq!(state.scroll_offset(), cell(1, 0));
    assert_eq!(state.cursor(), Some(position(1, 0)));
}

#[test]
fn it_shows_the_whole_of_a_wide_character_sideways() {
    let mut settings = DocumentSettings::default();
    settings.text_overflow = LineOverflow::Scroll;
    let mut state = DocumentState::new(Document::from_text("abcd\u{754C}ef"), settings.clone());
    let size = Size::new(5, 1);
    state.lay_out(size, &dark_theme());
    let _ = state.apply(DocumentMotion::Right(4));
    state.lay_out(size, &dark_theme());
    assert_eq!(state.cursor_cell(), Some(cell(0, 4)));
    assert_eq!(state.scroll_offset(), cell(0, 1));

    // In a view of one cell its first half is at the left edge.
    let mut state = DocumentState::new(Document::from_text("a\u{754C}b"), settings);
    let size = Size::new(1, 1);
    state.lay_out(size, &dark_theme());
    let _ = state.apply(DocumentMotion::Right(1));
    state.lay_out(size, &dark_theme());
    assert_eq!(state.scroll_offset(), cell(0, 1));
    assert_eq!(
        state.cursor_screen_position(Rect::new(0, 0, 1, 1)),
        Some(Position::new(0, 0))
    );
}

#[cfg(feature = "markdown")]
#[test]
fn a_stacked_label_at_the_top_stays_there_in_another_theme() {
    let markdown = "| Name | Status flag | Owner of it | Due |\n|-|-|-|-|\n| a | b | c | d |";
    let mut state = DocumentState::new(Document::from_markdown(markdown, MarkdownSettings::default()), DocumentSettings::default());
    let size = Size::new(12, 3);
    state.lay_out(size, &dark_theme());
    let label = drawn_rows(&state)
        .iter()
        .position(|row| row == "Status flag:")
        .unwrap_or_else(|| panic!("{:?}", drawn_rows(&state)));
    let _ = state.scroll_by(i32::try_from(label).unwrap());
    assert_eq!(state.scroll_offset().row, label);
    state.lay_out(size, &Theme::from_palette(Palette::Light));
    assert_eq!(state.scroll_offset().row, label);
}
