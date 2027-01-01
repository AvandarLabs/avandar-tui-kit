//! How many lines a log wraps.

use avandar_tui_widgets::style::{Palette, Theme};
use ratatui::layout::Size;
use ratatui::text::Line;

use super::{LogSettings, LogState};

const DARK: Theme = Theme::from_palette(Palette::Dark);

#[test]
fn a_new_line_wraps_that_line_only() {
    let settings = LogSettings {
        max_lines: 50,
        ..LogSettings::default()
    };
    let mut log = LogState::new(settings);
    log.replace_lines(["one two three"; 50]);
    let size = Size::new(8, 4);
    log.lay_out(size, &DARK);
    assert_eq!(log.num_lines_wrapped, 50);
    log.push_line("four five six");
    log.lay_out(size, &DARK);
    log.lay_out(Size::new(8, 9), &DARK);
    log.scroll_by(-3);
    assert_eq!(log.num_lines_wrapped, 51);
    log.lay_out(Size::new(9, 4), &DARK);
    log.lay_out(Size::new(9, 4), &Theme::from_palette(Palette::Light));
    assert_eq!(log.num_lines_wrapped, 151);
}

#[test]
fn a_view_without_cells_copies_no_line() {
    let mut log = LogState::new(LogSettings::default());
    log.replace_lines(["one two three"; 50]);
    log.lay_out(Size::new(8, 4), &DARK);
    for size in [Size::ZERO, Size::new(0, 4), Size::new(8, 0)] {
        assert_eq!(log.to_lines(size, &DARK), Vec::<Line>::new());
    }
    assert_eq!(log.num_copies.get(), 0);
    assert_eq!(log.to_lines(Size::new(9, 4), &DARK).len(), 4);
    assert_eq!(log.num_copies.get(), 1);
}

#[test]
fn lines_replaced_are_held_at_most_twice_the_cap_and_one() {
    for max_lines in [0, 1, 10] {
        let settings = LogSettings {
            max_lines,
            ..LogSettings::default()
        };
        let mut log = LogState::new(settings);
        log.replace_lines((0..1000).map(|number| number.to_string()));
        assert_eq!(log.num_lines(), max_lines);
        // Gone lines are removed once they outnumber the kept ones.
        let most_held = log.lines.most_held;
        assert!(most_held <= 2 * max_lines + 1, "{max_lines}: {most_held}");
    }
}
