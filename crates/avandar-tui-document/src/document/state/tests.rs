//! How often a document is laid out.

use avandar_tui_widgets::style::{Palette, Theme};
use ratatui::buffer::Buffer;
use ratatui::layout::{Rect, Size};
use ratatui::widgets::Widget;

use super::DocumentState;
use crate::{Document, DocumentMotion, DocumentOutcome, DocumentSettings};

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
