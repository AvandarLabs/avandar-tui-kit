//! Every part of `layout` that draws: its widget draws its lines and nothing
//! else, at every size, in every palette and with an app's own look.

mod support {
    pub mod drawing;
    pub mod themes;
}

use avandar_tui_widgets::layout::{Tab, TabStripSettings, TabsState};
use avandar_tui_widgets::style::WidthLimit;
use support::drawing::{assert_draws_lines, for_each_theme_and_size};

/// Wide, combining, joined and invisible text, and a line break.
const TEXTS: [&str; 4] = [
    "",
    "plain words that go on",
    "\u{6F22}\u{5B57} cafe\u{301} \u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}",
    "tab\tand\nbreak \u{2764}\u{FE0F}\u{200B}",
];

#[test]
fn a_tab_strip_draws_its_row() {
    let mut tabs = TabsState::new(Tab::permanent(0, TEXTS[0]));
    for (id, text) in TEXTS.into_iter().enumerate().skip(1) {
        tabs.insert(Tab::new(id, text));
    }
    let settings = TabStripSettings::default().with_prefix("\u{5B57}\u{200B}");
    for mut tabs in [tabs.clone(), tabs.with_settings(settings)] {
        for_each_theme_and_size(|theme, size| {
            tabs.cycle(1);
            let lines = tabs.to_lines(WidthLimit::Cells(size.width), theme);
            assert_eq!(lines.len(), usize::from(size.width.min(1)));
            assert_draws_lines(tabs.to_widget_mut(theme), &lines, size);
            // What the draw remembers changes nothing in a second one.
            assert_draws_lines(tabs.to_widget_mut(theme), &lines, size);
        });
    }
}
