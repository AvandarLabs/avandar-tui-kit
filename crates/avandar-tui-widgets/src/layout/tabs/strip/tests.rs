//! Tests for the row of tabs, and for what is shown of a wide one.

use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

use super::*;
use crate::layout::tabs::TabsState;
use crate::style::corpus::CLUSTERS;
use crate::style::glyph::find_unmeasured_glyph;
use crate::style::theme::Palette;
use crate::style::width::WidthLimit;

const THEME: Theme = Theme::from_palette(Palette::NoColor);

/// ` 1 Main  2 notes  3 reports  4 mail `, with this tab active.
fn create_tabs(active_index: usize) -> TabsState<usize> {
    let mut tabs = TabsState::new(Tab::new(0, "Main"));
    for (index, label) in ["notes", "reports", "mail"].into_iter().enumerate() {
        tabs.insert(Tab::new(index + 1, label));
    }
    tabs.select(&active_index);
    tabs
}

fn row(tabs: &TabsState<usize>, width: u16) -> String {
    let lines = tabs.to_lines(WidthLimit::Cells(width), &THEME);
    assert_eq!(lines.len(), 1);
    lines[0].to_string()
}

fn draw(tabs: &mut TabsState<usize>, width: u16) -> String {
    let area = Rect::new(0, 0, width, 1);
    let mut buffer = Buffer::empty(area);
    tabs.to_widget_mut(&THEME).render(area, &mut buffer);
    buffer.content().iter().map(Cell::symbol).collect()
}

#[test]
fn a_strip_that_fits_is_shown_whole() {
    let whole = " 1 Main  2 notes  3 reports  4 mail ";
    assert_eq!(row(&create_tabs(0), 36), whole);
    assert_eq!(row(&create_tabs(3), 80), whole);
    assert_eq!(
        create_tabs(0).to_lines(WidthLimit::Cells(0), &THEME).len(),
        0
    );
}

#[test]
fn a_prefix_and_a_separator_make_a_row_of_views() {
    let mut views = TabsState::new(Tab::new(0, "list"));
    views.insert(Tab::new(1, "board"));
    let views = views.with_settings(
        TabStripSettings::default()
            .with_numbers(false)
            .with_separator(" · ")
            .with_prefix("view"),
    );
    assert_eq!(row(&views, 40), "view · list · board");
}

#[test]
fn the_active_label_stands_out_and_the_rest_is_muted() {
    let theme = Theme::from_palette(Palette::Dark);
    let muted = theme.style(Role::Muted);
    let active = theme.style(Role::Accent).add_modifier(Modifier::BOLD);
    let lines = create_tabs(1).to_lines(WidthLimit::Cells(80), &theme);
    assert_eq!(
        lines[0].spans,
        [
            Span::styled(" 1 Main  2 ", muted),
            Span::styled("notes", active),
            Span::styled("  3 reports  4 mail ", muted),
        ]
    );
}

#[test]
fn a_strip_one_cell_too_narrow_is_marked_at_the_cut_end() {
    assert_eq!(
        row(&create_tabs(0), 35),
        " 1 Main  2 notes  3 reports  4 mai…"
    );
    assert_eq!(
        row(&create_tabs(3), 35),
        "… Main  2 notes  3 reports  4 mail "
    );
}

#[test]
fn the_active_tab_is_whole_between_two_cut_ends() {
    assert_eq!(row(&create_tabs(0), 12), " 1 Main  2 …");
    assert_eq!(row(&create_tabs(1), 12), "…n  2 notes…");
    assert_eq!(row(&create_tabs(3), 8), "…4 mail ");
}

#[test]
fn an_active_tab_that_does_not_fit_is_shown_from_its_start() {
    assert_eq!(row(&create_tabs(2), 6), "…3 re…");
    assert_eq!(row(&create_tabs(1), 3), "…2…");
    assert_eq!(row(&create_tabs(1), 2), "……");
    assert_eq!(row(&create_tabs(1), 1), "…");
    assert_eq!(row(&create_tabs(0), 1), "…");
}

#[test]
fn a_wide_character_at_a_cut_end_leaves_a_space() {
    let mut tabs = create_tabs(0);
    tabs.rename(&0, "\u{6F22}\u{5B57}\u{6F22}\u{5B57}");
    tabs.rename(&1, "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} team");
    assert_eq!(row(&tabs, 7), " 1 \u{6F22} …");
    assert_eq!(row(&tabs, 8), " 1 \u{6F22}\u{5B57}…");
    tabs.select(&1);
    assert_eq!(row(&tabs, 13), "…  2 \u{1F468} team…");
    assert_eq!(row(&tabs, 14), "…   2 \u{1F468} team…");
}

#[test]
fn any_label_at_any_width_keeps_the_row_in_its_width() {
    for label in CLUSTERS {
        let mut tabs = create_tabs(0);
        for id in 0..4 {
            tabs.rename(&id, format!("{label}{label}x{label}"));
        }
        for width in 1..40 {
            for active_index in [0, 3, 1, 2] {
                tabs.select(&active_index);
                draw(&mut tabs, width);
                let row = row(&tabs, width);
                assert!(cell_width(&row) <= width.into(), "{row}");
            }
        }
    }
}

#[test]
fn without_a_width_the_labels_are_as_they_were_given() {
    let mut tabs = create_tabs(0);
    let label = "\u{2764}\u{FE0F}\u{200B}\t\u{1F468}\u{200D}\u{1F469}";
    tabs.rename(&1, label);
    let lines = tabs.to_lines(WidthLimit::Natural, &THEME);
    assert_eq!(
        lines[0].to_string(),
        format!(" 1 Main  2 {label}  3 reports  4 mail ")
    );
}

#[test]
fn moving_between_visible_tabs_does_not_shift_the_strip() {
    let mut tabs = create_tabs(0);
    let first_drawing = draw(&mut tabs, 20);
    tabs.select(&1);
    assert_eq!(draw(&mut tabs, 20), first_drawing);
    tabs.select(&3);
    let last_drawing = draw(&mut tabs, 20);
    assert_ne!(last_drawing, first_drawing);
    tabs.select(&2);
    assert_eq!(draw(&mut tabs, 20), last_drawing);
}

#[test]
fn a_wider_row_leaves_no_blank_at_the_end() {
    let mut tabs = create_tabs(3);
    draw(&mut tabs, 8);
    assert!(draw(&mut tabs, 30).ends_with("4 mail "));
    assert!(draw(&mut tabs, 36).starts_with(" 1 Main"));
}

#[test]
fn the_mark_is_a_measured_glyph() {
    assert_eq!(find_unmeasured_glyph(CUT_MARK), None);
}

#[test]
fn a_cut_follows_the_cells_of_portable_text() {
    let mut tabs = create_tabs(1);
    tabs.rename(&0, "\u{2764}\u{FE0F}".repeat(4));
    assert_eq!(row(&tabs, 9), "…2 notes…");
    assert_eq!(row(&tabs, 6), "…2 no…");
}
