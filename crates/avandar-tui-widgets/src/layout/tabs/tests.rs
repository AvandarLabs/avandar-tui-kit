//! Tests for ids, and for adding, closing and selecting tabs.

use std::collections::HashSet;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::*;
use crate::style::theme::Palette;

/// Tabs with the ids 0 to `num_tabs` - 1, the first one active.
fn create_tabs(num_tabs: u8) -> TabsState<u8> {
    let mut tabs = TabsState::new(Tab::new(0, "tab 0"));
    for id in 1..num_tabs {
        assert!(tabs.insert(Tab::new(id, format!("tab {id}"))));
    }
    tabs
}

fn ids(tabs: &TabsState<u8>) -> Vec<u8> {
    tabs.tabs().iter().map(|tab| tab.id).collect()
}

#[test]
fn ids_never_repeat_and_run_out_with_an_error() {
    let mut source = TabIds::new();
    let issued: Vec<TabId> = (0..100)
        .map(|_| source.issue().expect("ids left"))
        .collect();
    assert_eq!(issued.iter().collect::<HashSet<_>>().len(), 100);

    let mut source = TabIds {
        num_issued: u64::MAX - 1,
    };
    assert_eq!(source.issue().expect("the last id"), TabId(u64::MAX - 1));
    for _ in 0..3 {
        assert!(matches!(source.issue(), Err(WidgetsError::TabIdsExhausted)));
    }
}

#[test]
fn a_new_tab_goes_last_and_does_not_take_the_focus() {
    let mut tabs = create_tabs(2);
    assert!(tabs.insert(Tab::new(7, "seven")));
    assert_eq!(ids(&tabs), [0, 1, 7]);
    assert_eq!((tabs.active_id(), tabs.active_index()), (&0, 0));
}

#[test]
fn a_repeated_id_is_not_inserted() {
    let mut tabs = create_tabs(2);
    assert!(tabs.insert(Tab::new(7, "seven")));
    assert!(!tabs.insert(Tab::new(7, "again")));
    assert_eq!(ids(&tabs), [0, 1, 7]);
    assert_eq!(tabs.tabs()[2].label, "seven");
}

#[test]
fn closing_the_active_tab_selects_the_one_before_it_or_after_the_first() {
    for (closed, active_id, active_index) in [(0, 1, 0), (1, 0, 0), (3, 2, 2)] {
        let mut tabs = create_tabs(4);
        tabs.select(&closed);
        assert_eq!(tabs.close(&closed).map(|tab| tab.id), Some(closed));
        assert_eq!(tabs.active_id(), &active_id);
        assert_eq!(tabs.active_index(), active_index);
    }
}

#[test]
fn closing_another_tab_keeps_the_active_one() {
    for closed in [0, 1, 3] {
        let mut tabs = create_tabs(4);
        tabs.select(&2);
        assert!(tabs.close(&closed).is_some());
        assert_eq!(tabs.active_id(), &2);
    }
}

#[test]
fn a_permanent_unknown_or_only_tab_cannot_be_closed() {
    let mut tabs = TabsState::new(Tab::permanent(0, "Main"));
    tabs.insert(Tab::new(1, "notes"));
    assert_eq!(tabs.close(&0), None);
    assert_eq!(tabs.close(&9), None);
    assert!(tabs.close(&1).is_some());

    let mut only_tab = create_tabs(1);
    assert_eq!(only_tab.close(&0), None);
    assert_eq!(ids(&only_tab), [0]);
}

#[test]
fn a_tab_is_renamed_by_its_id() {
    let mut tabs = create_tabs(2);
    assert!(tabs.rename(&1, "notes"));
    assert!(!tabs.rename(&9, "nothing"));
    assert_eq!(tabs.tabs()[1].label, "notes");
}

#[test]
fn another_set_keeps_the_active_tab_when_it_can() {
    let mut tabs = create_tabs(3);
    tabs.select(&2);
    assert!(tabs.replace_tabs(vec![Tab::new(2, "two"), Tab::new(5, "five")]));
    assert_eq!((tabs.active_id(), tabs.active_index()), (&2, 0));
    assert!(tabs.replace_tabs(vec![Tab::new(8, "eight"), Tab::new(9, "nine")]));
    assert_eq!(tabs.active_id(), &8);
    assert_eq!(ids(&tabs), [8, 9]);
}

#[test]
fn an_empty_or_repeating_set_is_refused() {
    let mut tabs = create_tabs(2);
    tabs.select(&1);
    assert!(!tabs.replace_tabs(Vec::new()));
    assert!(!tabs.replace_tabs(vec![Tab::new(1, "a"), Tab::new(1, "b")]));
    assert_eq!(ids(&tabs), [0, 1]);
    assert_eq!(tabs.active_id(), &1);
}

#[test]
fn selecting_says_whether_the_active_tab_changed() {
    let mut tabs = create_tabs(3);
    assert!(tabs.select(&1));
    assert!(!tabs.select(&1));
    assert!(!tabs.select(&9));
    assert!(tabs.select_number(3));
    assert!(!tabs.select_number(3));
    assert!(!tabs.select_number(0));
    assert!(!tabs.select_number(4));
    assert_eq!(tabs.active_index(), 2);
}

#[test]
fn moving_by_tabs_wraps_at_both_ends() {
    for (steps, active_index) in [
        (1, 2),
        (2, 0),
        (-1, 0),
        (-2, 2),
        (-31, 0),
        (i32::MAX, 2),
        (i32::MIN, 2),
    ] {
        let mut tabs = create_tabs(3);
        tabs.select(&1);
        assert!(tabs.cycle(steps));
        assert_eq!(tabs.active_index(), active_index, "{steps}");
    }
    assert!(!create_tabs(3).cycle(6));
    assert!(!create_tabs(1).cycle(1));
}

#[test]
fn a_draw_without_cells_does_not_scroll_the_strip() {
    let theme = Theme::from_palette(Palette::NoColor);
    let mut tabs = TabsState::new(Tab::permanent("Main", "Main"));
    for label in ["notes", "reports", "mail"] {
        tabs.insert(Tab::new(label, label));
    }
    tabs.select(&"notes");
    let mut draw = |width, height| {
        let area = Rect::new(0, 0, width, height);
        let mut buffer = Buffer::empty(area);
        tabs.to_widget_mut(&theme).render(area, &mut buffer);
        buffer
    };
    let first_buffer = draw(20, 1);
    draw(5, 0);
    assert_eq!(draw(20, 1), first_buffer);
    draw(0, 1);
    assert_eq!(draw(20, 1), first_buffer);
    draw(5, 1);
    assert_ne!(draw(20, 1), first_buffer);
}
