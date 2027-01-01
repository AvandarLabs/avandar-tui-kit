//! What stays as old lines go and as a log is replaced, and the text of the
//! lines that are kept.

use avandar_tui_document::{LogSettings, LogState};
use ratatui::layout::Size;

use super::common::{cell, dark_theme, position};
use super::{SIZE, build_numbered_lines, create_log, push_lines, shown};

#[test]
fn the_text_in_view_stays_when_old_lines_go() {
    let mut log = create_log(10, 10);
    log.scroll_by(-3);
    assert_eq!(shown(&log), build_numbered_lines(4..7));
    push_lines(&mut log, 10..13);
    assert_eq!(log.num_lines(), 10);
    assert_eq!(shown(&log), build_numbered_lines(4..7));
    log.lay_out(SIZE, &dark_theme());
    assert_eq!(log.scroll_offset(), cell(1, 0));
    // The text in view goes, so the oldest line left is shown.
    push_lines(&mut log, 13..19);
    assert_eq!(shown(&log), build_numbered_lines(9..12));
    // All of the laid out lines go at once.
    log.lay_out(SIZE, &dark_theme());
    push_lines(&mut log, 19..50);
    assert_eq!(shown(&log), build_numbered_lines(40..43));
    assert!(!log.is_following());
}

#[test]
fn a_following_log_shows_its_end_when_old_lines_go() {
    let mut log = create_log(10, 10);
    push_lines(&mut log, 10..15);
    assert_eq!(shown(&log), build_numbered_lines(12..15));
    log.lay_out(SIZE, &dark_theme());
    assert_eq!(log.rows().len(), 10);
    assert_eq!(log.rows()[0].document_line(), 0);
}

#[test]
fn replaced_lines_keep_the_place_and_the_following() {
    let mut log = create_log(100, 9);
    log.replace_lines(build_numbered_lines(0..12));
    assert!(log.is_following());
    assert_eq!(shown(&log), build_numbered_lines(9..12));
    log.scroll_by(-5);
    for num_lines in [12, 20] {
        log.replace_lines(build_numbered_lines(0..num_lines));
        assert!(!log.is_following());
        assert_eq!(shown(&log), build_numbered_lines(4..7));
    }
    log.replace_lines(build_numbered_lines(0..5));
    assert_eq!(shown(&log), build_numbered_lines(2..5));
    // The place of the longer log is gone with it.
    log.replace_lines(build_numbered_lines(0..20));
    assert_eq!(shown(&log), build_numbered_lines(2..5));
    log.clear();
    assert!(log.is_empty() && log.is_following() && log.rows().is_empty());
}

#[test]
fn lines_replaced_while_there_are_no_cells_forget_the_old_place() {
    let mut log = create_log(100, 9);
    log.scroll_by(-2);
    log.lay_out(Size::ZERO, &dark_theme());
    log.replace_lines(build_numbered_lines(0..1));
    log.lay_out(SIZE, &dark_theme());
    log.replace_lines(build_numbered_lines(0..12));
    assert_eq!(shown(&log), build_numbered_lines(0..3));
}

#[test]
fn replaced_lines_are_cut_to_the_most_kept() {
    let mut log = create_log(4, 9);
    log.replace_lines(build_numbered_lines(0..12));
    assert_eq!(log.num_lines(), 4);
    assert_eq!(shown(&log), build_numbered_lines(9..12));
    let mut log = create_log(0, 9);
    assert!(log.is_empty());
    log.replace_lines(build_numbered_lines(0..2));
    assert!(log.is_empty());
}

#[test]
fn text_is_read_from_the_lines_kept() {
    let mut log = LogState::new(LogSettings::default());
    log.push_line("one two  three");
    log.push_line("four");
    log.lay_out(Size::new(8, 3), &dark_theme());
    let range = log.positions_between(cell(0, 4), cell(2, 1));
    assert_eq!(range, position(0, 4)..position(1, 2));
    assert_eq!(log.source_text(range), "two  three\nfo");
    assert_eq!(log.source_text(position(1, 0)..position(9, 0)), "four");
    assert_eq!(log.source_text(position(1, 0)..position(0, 3)), "");
}

#[test]
fn positions_count_from_the_oldest_line_kept() {
    let mut log = create_log(3, 3);
    let first_word = (cell(1, 0), cell(1, 5));
    push_lines(&mut log, 3..4);
    let range = log.positions_between(first_word.0, first_word.1);
    assert_eq!(range, position(0, 0)..position(0, 6));
    assert_eq!(log.source_text(range), "line 1");
    push_lines(&mut log, 4..5);
    let range = log.positions_between(first_word.0, first_word.1);
    assert_eq!(log.source_text(range), "");
}

#[test]
fn a_long_replacement_keeps_its_end_and_the_paused_place() {
    for max_lines in [0, 1, 10] {
        let mut log = create_log(max_lines, 10);
        log.scroll_by(-4);
        let (first, is_following) = (log.scroll_offset(), log.is_following());
        log.replace_lines(build_numbered_lines(0..1000));
        assert_eq!(log.num_lines(), max_lines);
        assert_eq!(log.scroll_offset(), first, "{max_lines}");
        assert_eq!(log.is_following(), is_following);
        let kept = log.source_text(position(0, 0)..position(max_lines, 0));
        assert_eq!(
            kept,
            build_numbered_lines(1000 - max_lines..1000).join("\n")
        );
    }
}
