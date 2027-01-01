//! How often a document is laid out.

use avandar_tui_widgets::style::{Palette, Theme};
use ratatui::buffer::Buffer;
use ratatui::layout::{Rect, Size};
use ratatui::style::Style;
use ratatui::text::Span;
use ratatui::widgets::Widget;

use super::DocumentState;
use crate::document::row::{RowBuilder, RowPlace};
use crate::{Document, DocumentMotion, DocumentOutcome, DocumentRow, DocumentSettings};

const DARK: Theme = Theme::from_palette(Palette::Dark);

fn create_state() -> DocumentState {
    let document = Document::from_text("one two three four five\nsix seven eight");
    DocumentState::new(document, DocumentSettings::default())
}

#[test]
fn draws_motions_and_heights_share_one_layout() {
    let mut state = create_state();
    for height in [3, 3, 5, 1] {
        let mut buffer = Buffer::empty(Rect::new(0, 0, 10, height));
        state.to_widget_mut(&DARK).render(buffer.area, &mut buffer);
        state.lay_out(Size::new(10, height), &DARK);
        assert_eq!(
            state.apply(DocumentMotion::Down(1)),
            DocumentOutcome::Consumed
        );
        state.scroll_by(1);
    }
    assert_eq!(state.num_layouts, 1);
}

#[test]
fn a_width_a_theme_or_a_document_lays_out_again() {
    let mut state = create_state();
    state.lay_out(Size::new(10, 3), &DARK);
    state.lay_out(Size::new(11, 3), &DARK);
    assert_eq!(state.num_layouts, 2);
    state.lay_out(Size::new(11, 3), &Theme::from_palette(Palette::Light));
    assert_eq!(state.num_layouts, 3);
    state.replace_document(Document::from_text("other"));
    assert_eq!(state.num_layouts, 4);
    assert_eq!(state.rows().len(), 1);
}

#[test]
fn a_size_without_cells_copies_nothing() {
    let mut state = create_state();
    state.lay_out(Size::new(10, 3), &DARK);
    for (width, height) in [(0, 0), (0, 3), (10, 0)] {
        let mut buffer = Buffer::empty(Rect::new(0, 0, width, height));
        state.to_widget_mut(&DARK).render(buffer.area, &mut buffer);
        assert_eq!(state.to_lines(Size::new(width, height), &DARK), []);
    }
    assert_eq!(state.num_copies.get(), 0);
    assert_eq!(state.to_lines(Size::new(20, 3), &DARK).len(), 3);
    assert_eq!(state.num_copies.get(), 1);
}

/// A border row or the row of the digit `line`, as a table would lay out.
fn digit_row(line: usize, is_border: bool) -> DocumentRow {
    let mut builder = RowBuilder::default();
    let text = if is_border {
        "-".to_owned()
    } else {
        line.to_string()
    };
    if is_border {
        builder.push_added(text, Style::new());
    } else {
        builder.push_spans(vec![Span::raw(text)]);
        builder.push_byte_cells(0..1);
    }
    builder.build(RowPlace {
        document_line: line,
        is_border,
        source: if is_border { 0..0 } else { 0..1 },
        next_start: usize::from(!is_border),
        ..RowPlace::default()
    })
}

/// Ten lines, each a border row and then a text row.
fn create_bordered_state(height: u16) -> DocumentState {
    let document = Document::from_text("0\n1\n2\n3\n4\n5\n6\n7\n8\n9");
    let mut state = DocumentState::new(document, DocumentSettings::default());
    let size = Size::new(5, height);
    state.lay_out(size, &DARK);
    let rows = (0..10).flat_map(|line| [digit_row(line, true), digit_row(line, false)]);
    state.window.set_rows(rows.collect());
    state.window.resize(size);
    assert_eq!(
        state.apply(DocumentMotion::Start),
        DocumentOutcome::Consumed
    );
    state.lay_out(size, &DARK);
    state
}

#[test]
fn a_plain_scroll_does_not_bring_borders_back() {
    for height in 1..=5 {
        let mut state = create_bordered_state(height);
        let size = Size::new(5, height);
        let last = 20 - usize::from(height);
        while state.scroll_offset().row < last {
            let before = state.scroll_offset().row;
            let moved = state.scroll_by(1);
            let after = state.scroll_offset().row;
            assert!(after > before, "stuck at {before}, height {height}");
            assert_eq!(usize::try_from(moved), Ok(after - before));
            let lines = state.to_lines(size, &DARK);
            let mut buffer = Buffer::empty(Rect::new(0, 0, 5, height));
            state.to_widget_mut(&DARK).render(buffer.area, &mut buffer);
            assert_eq!(state.scroll_offset().row, after, "height {height}");
            assert_eq!(state.to_lines(size, &DARK), lines);
        }
    }
}

#[test]
fn a_cursor_motion_brings_borders_along() {
    let mut state = create_bordered_state(3);
    assert_eq!(state.scroll_by(1), 1);
    state.lay_out(Size::new(5, 3), &DARK);
    assert_eq!(state.scroll_offset().row, 1);
    assert_eq!(
        state.apply(DocumentMotion::Left(1)),
        DocumentOutcome::Consumed
    );
    state.lay_out(Size::new(5, 3), &DARK);
    assert_eq!(state.scroll_offset().row, 0);
}

#[test]
fn a_cursor_left_out_by_a_resize_brings_its_borders() {
    let mut state = create_bordered_state(6);
    let rows = (0..10)
        .flat_map(|line| [true, false, true].map(|is_border| digit_row(line, is_border)));
    state.window.set_rows(rows.collect());
    state.window.resize(Size::new(5, 6));
    assert_eq!(
        state.apply(DocumentMotion::Down(4)),
        DocumentOutcome::Consumed
    );
    state.lay_out(Size::new(5, 6), &DARK);
    assert_eq!(state.scroll_offset().row, 9);
    let size = Size::new(5, 3);
    let lines = state.to_lines(size, &DARK);
    state.lay_out(size, &DARK);
    assert_eq!(state.scroll_offset().row, 12);
    assert_eq!(state.to_lines(size, &DARK), lines);
}
