//! Every part of `layout` that draws lines: its widget draws its lines and
//! nothing else, at every size, in every palette and with an app's own look.

mod support {
    pub mod drawing;
    pub mod themes;
}

use avandar_tui_widgets::layout::{Banner, FlashEnd, StatusLine, Tab, TabStripSettings, TabsState};
use avandar_tui_widgets::style::WidthLimit;
use avandar_tui_widgets::{Role, Theme};
use ratatui::layout::Size;
use ratatui::style::Stylize;
use ratatui::text::Line;

use support::drawing::{assert_draws_lines, for_each_theme_and_size};

/// Wide, combining, joined and invisible text, a line break, and a pair that is
/// narrower as a string than as two clusters.
const TEXTS: [&str; 5] = [
    "",
    "plain words that go on",
    "\u{6F22}\u{5B57} cafe\u{301} \u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}",
    "tab\tand\nbreak \u{2764}\u{FE0F}\u{200B}",
    "\u{644}\u{627} end",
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

#[test]
fn a_status_line_draws_its_row() {
    for message in TEXTS {
        for pinned in [None, Some(TEXTS[2])] {
            let mut status = StatusLine::new();
            status.set_hint(Some(Line::from(message).italic().centered()));
            status.set_pinned(pinned.map(|text| Line::from(text).centered()));
            for_each_theme_and_size(|theme, size| {
                let lines = status.to_lines(WidthLimit::Cells(size.width), theme);
                assert_eq!(lines.len(), usize::from(size.width.min(1)));
                assert_draws_lines(status.to_widget(theme), &lines, size);
            });
        }
        let mut status = StatusLine::new();
        status.flash(message.into(), FlashEnd::NextKey);
        let theme = Theme::from_background(None, false);
        let lines = status.to_lines(WidthLimit::Cells(9), &theme);
        assert_draws_lines(status.to_widget(&theme), &lines, Size::new(9, 1));
    }
}

#[test]
fn a_banner_draws_its_rows() {
    for message in TEXTS {
        let banner = Banner::new(Role::Error, TEXTS[2], message);
        for_each_theme_and_size(|theme, size| {
            let lines = banner.to_lines(WidthLimit::Cells(size.width), theme);
            assert_eq!(lines.len(), usize::from(banner.num_rows(size.width)));
            assert_draws_lines(banner.to_widget(theme), &lines, size);
        });
    }
}

#[test]
fn the_check_takes_a_pair_that_is_drawn_cluster_by_cluster() {
    let theme = Theme::from_background(None, false);
    let mut status = StatusLine::new();
    let hint = Line::from(vec!["\u{644}\u{627}".red(), "X".blue()]);
    status.set_hint(Some(hint));
    let lines = status.to_lines(WidthLimit::Cells(3), &theme);
    assert_draws_lines(status.to_widget(&theme), &lines, Size::new(3, 1));
}

#[test]
#[should_panic(expected = "is wider than")]
fn the_check_refuses_a_line_of_the_filler_that_is_too_wide() {
    let line = Line::from("~~~");
    assert_draws_lines(Line::from("~"), &[line], Size::new(1, 1));
}

#[test]
#[should_panic(expected = "is wider than")]
fn the_check_refuses_a_line_too_wide_that_is_not_on_screen() {
    let lines = [Line::from("~"), Line::from("~~~")];
    assert_draws_lines(Line::from("~"), &lines, Size::new(1, 1));
}
