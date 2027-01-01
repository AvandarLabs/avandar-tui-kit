//! A log follows its end until the reader scrolls away.

mod common;

use avandar_tui_document::{LineOverflow, LogOutcome, LogSettings, LogState};
use common::{cell, dark_theme, lines_to_text, position};
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::Size;

const SIZE: Size = Size::new(20, 3);

fn number_lines(numbers: std::ops::Range<usize>) -> Vec<String> {
    numbers.map(|number| format!("line {number}")).collect()
}

fn create_log(max_lines: usize, num_lines: usize) -> LogState {
    let mut settings = LogSettings::default();
    settings.max_lines = max_lines;
    let mut log = LogState::new(settings);
    push_lines(&mut log, 0..num_lines);
    log.lay_out(SIZE, &dark_theme());
    log
}

fn push_lines(log: &mut LogState, numbers: std::ops::Range<usize>) {
    for line in number_lines(numbers) {
        log.push_line(line);
    }
}

/// What the view shows now.
fn shown(log: &LogState) -> Vec<String> {
    lines_to_text(&log.to_lines(SIZE, &dark_theme()))
}

#[test]
fn a_new_log_follows_its_end() {
    let mut log = create_log(100, 0);
    assert!(log.is_empty() && log.is_following());
    assert_eq!(shown(&log), [""; 0]);
    push_lines(&mut log, 0..5);
    assert_eq!(shown(&log), number_lines(2..5));
    push_lines(&mut log, 5..9);
    assert_eq!(shown(&log), number_lines(6..9));
    assert_eq!(log.num_lines(), 9);
}

#[test]
fn one_row_up_from_the_end_moves_at_once() {
    let mut log = create_log(100, 9);
    assert_eq!(log.scroll_by(-1), -1);
    assert!(!log.is_following());
    assert_eq!(shown(&log), number_lines(5..8));
    push_lines(&mut log, 9..12);
    assert_eq!(shown(&log), number_lines(5..8));
}

#[test]
fn reaching_the_last_row_follows_again() {
    let mut log = create_log(100, 9);
    log.scroll_by(-4);
    assert_eq!(log.scroll_by(3), 3);
    assert!(!log.is_following());
    assert_eq!(log.scroll_by(9), 1);
    assert!(log.is_following());
    push_lines(&mut log, 9..10);
    assert_eq!(shown(&log), number_lines(7..10));
}

#[test]
fn the_start_and_the_end_are_one_call_away() {
    let mut log = create_log(100, 9);
    push_lines(&mut log, 9..12);
    log.scroll_to_start();
    assert!(!log.is_following());
    assert_eq!(shown(&log), number_lines(0..3));
    log.scroll_to_end();
    assert!(log.is_following());
    assert_eq!(shown(&log), number_lines(9..12));
}

#[test]
fn a_log_can_start_at_its_first_line() {
    let mut log = LogState::new(LogSettings::default());
    push_lines(&mut log, 0..9);
    log.scroll_to_start();
    log.lay_out(SIZE, &dark_theme());
    assert_eq!(shown(&log), number_lines(0..3));
    assert!(!log.is_following());
}

#[test]
fn a_log_that_fits_keeps_following() {
    let mut log = create_log(100, 3);
    assert_eq!(log.scroll_by(-1), 0);
    log.scroll_to_start();
    assert!(log.is_following());
    push_lines(&mut log, 3..4);
    assert_eq!(shown(&log), number_lines(1..4));
}

#[test]
fn the_text_in_view_stays_when_old_lines_go() {
    let mut log = create_log(10, 10);
    log.scroll_by(-3);
    assert_eq!(shown(&log), number_lines(4..7));
    push_lines(&mut log, 10..13);
    assert_eq!(log.num_lines(), 10);
    assert_eq!(shown(&log), number_lines(4..7));
    log.lay_out(SIZE, &dark_theme());
    assert_eq!(log.scroll_offset(), cell(1, 0));
    // The text in view goes, so the oldest line left is shown.
    push_lines(&mut log, 13..19);
    assert_eq!(shown(&log), number_lines(9..12));
    // All of the laid out lines go at once.
    log.lay_out(SIZE, &dark_theme());
    push_lines(&mut log, 19..50);
    assert_eq!(shown(&log), number_lines(40..43));
    assert!(!log.is_following());
}

#[test]
fn a_following_log_shows_its_end_when_old_lines_go() {
    let mut log = create_log(10, 10);
    push_lines(&mut log, 10..15);
    assert_eq!(shown(&log), number_lines(12..15));
    log.lay_out(SIZE, &dark_theme());
    assert_eq!(log.rows().len(), 10);
    assert_eq!(log.rows()[0].document_line(), 0);
}

#[test]
fn a_wrapped_line_stays_in_view_at_another_width() {
    let mut log = LogState::new(LogSettings::default());
    for _ in 0..4 {
        log.push_line("one two three four five six");
    }
    log.lay_out(Size::new(9, 2), &dark_theme());
    log.scroll_by(-4);
    let first_words = |log: &LogState, width| {
        lines_to_text(&log.to_lines(Size::new(width, 2), &dark_theme()))[0].clone()
    };
    assert_eq!(first_words(&log, 9), "four five");
    assert_eq!(first_words(&log, 14), "four five six");
    log.lay_out(Size::new(0, 0), &dark_theme());
    assert_eq!(first_words(&log, 9), "four five");
}

#[test]
fn replaced_lines_keep_the_place_and_the_following() {
    let mut log = create_log(100, 9);
    log.replace_lines(number_lines(0..12));
    assert!(log.is_following());
    assert_eq!(shown(&log), number_lines(9..12));
    log.scroll_by(-5);
    for num_lines in [12, 20] {
        log.replace_lines(number_lines(0..num_lines));
        assert!(!log.is_following());
        assert_eq!(shown(&log), number_lines(4..7));
    }
    log.replace_lines(number_lines(0..5));
    assert_eq!(shown(&log), number_lines(2..5));
    // The place of the longer log is gone with it.
    log.replace_lines(number_lines(0..20));
    assert_eq!(shown(&log), number_lines(2..5));
    log.clear();
    assert!(log.is_empty() && log.is_following() && log.rows().is_empty());
}

#[test]
fn lines_replaced_while_there_are_no_cells_forget_the_old_place() {
    let mut log = create_log(100, 9);
    log.scroll_by(-2);
    log.lay_out(Size::ZERO, &dark_theme());
    log.replace_lines(number_lines(0..1));
    log.lay_out(SIZE, &dark_theme());
    log.replace_lines(number_lines(0..12));
    assert_eq!(shown(&log), number_lines(0..3));
}

#[test]
fn scrolling_a_log_without_cells_does_not_follow_again() {
    let mut log = create_log(100, 20);
    log.scroll_by(-3);
    log.lay_out(Size::ZERO, &dark_theme());
    assert_eq!(log.scroll_by(-1), 0);
    assert!(!log.is_following());
    push_lines(&mut log, 20..25);
    log.lay_out(SIZE, &dark_theme());
    assert_eq!(shown(&log), number_lines(14..17));

    let mut log = LogState::new(LogSettings::default());
    push_lines(&mut log, 0..9);
    log.scroll_to_start();
    assert_eq!(log.scroll_by(-1), 0);
    assert!(!log.is_following());
}

#[test]
fn going_to_the_start_without_cells_is_kept() {
    let mut log = create_log(100, 20);
    log.scroll_by(-3);
    log.lay_out(Size::ZERO, &dark_theme());
    log.scroll_to_start();
    log.lay_out(SIZE, &dark_theme());
    assert!(!log.is_following());
    assert_eq!(shown(&log), number_lines(0..3));
}

#[test]
fn a_paused_log_in_a_taller_view_does_not_move_as_lines_come() {
    let tall = Size::new(20, 10);
    let mut log = create_log(100, 20);
    log.scroll_by(-5);
    log.lay_out(tall, &dark_theme());
    assert_eq!(log.scroll_offset(), cell(10, 0));
    // Without new lines a smaller view goes back to where it was.
    log.lay_out(SIZE, &dark_theme());
    assert_eq!(log.scroll_offset(), cell(12, 0));

    log.lay_out(tall, &dark_theme());
    push_lines(&mut log, 20..25);
    log.lay_out(tall, &dark_theme());
    assert_eq!(log.scroll_offset(), cell(10, 0));
    assert!(!log.is_following());

    // The same with another width and with lines that were read again.
    let mut log = create_log(100, 20);
    log.scroll_by(-5);
    log.lay_out(tall, &dark_theme());
    push_lines(&mut log, 20..25);
    log.lay_out(Size::new(30, 10), &dark_theme());
    assert_eq!(log.scroll_offset(), cell(10, 0));
    let mut log = create_log(100, 20);
    log.scroll_by(-5);
    log.lay_out(tall, &dark_theme());
    log.replace_lines(number_lines(0..25));
    assert_eq!(log.scroll_offset(), cell(10, 0));
}

#[test]
fn replaced_lines_are_cut_to_the_most_kept() {
    let mut log = create_log(4, 9);
    log.replace_lines(number_lines(0..12));
    assert_eq!(log.num_lines(), 4);
    assert_eq!(shown(&log), number_lines(9..12));
    let mut log = create_log(0, 9);
    assert!(log.is_empty());
    log.replace_lines(number_lines(0..2));
    assert!(log.is_empty());
}

#[test]
fn a_long_log_scrolls_past_65535_rows() {
    let mut log = create_log(100_000, 70_000);
    assert_eq!(log.scroll_offset(), cell(69_997, 0));
    assert_eq!(log.scroll_by(-10), -10);
    assert_eq!(shown(&log), number_lines(69_987..69_990));
}

#[test]
fn wide_lines_wrap_or_scroll_sideways() {
    let mut log = LogState::new(LogSettings::default());
    log.push_line("a long line of a log, in rows");
    assert_eq!(shown(&log), ["a long line of a", "log, in rows"]);
    let mut settings = LogSettings::default();
    settings.overflow = LineOverflow::Scroll;
    let mut log = LogState::new(settings);
    log.push_line("a long line of a log, in rows");
    log.push_line("short");
    log.lay_out(SIZE, &dark_theme());
    assert_eq!(shown(&log), ["a long line of a log", "short"]);
    log.scroll_sideways(100);
    assert_eq!(log.scroll_offset(), cell(0, 9));
    assert_eq!(shown(&log), ["ne of a log, in rows", ""]);
}

#[test]
fn the_keys_scroll_by_rows_pages_and_to_the_ends() {
    let mut log = create_log(100, 20);
    assert_eq!(log.page_rows(), 3);
    for (code, first) in [
        (KeyCode::Up, 16),
        (KeyCode::PageUp, 13),
        (KeyCode::Down, 14),
        (KeyCode::PageDown, 17),
        (KeyCode::Home, 0),
        (KeyCode::End, 17),
    ] {
        assert_eq!(log.handle_key(&KeyEvent::from(code)), LogOutcome::Consumed);
        assert_eq!(log.scroll_offset().row, first, "{code}");
        assert_eq!(log.is_following(), first == 17);
    }
}

#[test]
fn every_other_key_is_left_to_the_app() {
    let mut log = create_log(100, 20);
    let release = KeyEvent::new_with_kind(KeyCode::Up, KeyModifiers::NONE, KeyEventKind::Release);
    for key in [
        release,
        KeyEvent::new(KeyCode::Up, KeyModifiers::ALT),
        KeyEvent::new(KeyCode::Home, KeyModifiers::CONTROL),
        KeyEvent::from(KeyCode::Left),
        KeyEvent::from(KeyCode::Char('k')),
    ] {
        assert_eq!(log.handle_key(&key), LogOutcome::Ignored, "{key:?}");
    }
    assert!(log.is_following());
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
fn scrolling_by_no_rows_changes_nothing() {
    let mut log = create_log(100, 10);
    log.scroll_by(-1);
    log.lay_out(Size::new(20, 5), &dark_theme());
    assert_eq!(log.scroll_by(0), 0);
    assert!(!log.is_following());
    push_lines(&mut log, 10..11);
    log.lay_out(Size::new(20, 5), &dark_theme());
    assert_eq!(log.scroll_offset(), cell(5, 0));
}

#[test]
fn going_to_the_start_before_layout_follows_a_log_that_fits() {
    let mut log = LogState::new(LogSettings::default());
    push_lines(&mut log, 0..2);
    log.scroll_to_start();
    log.lay_out(SIZE, &dark_theme());
    assert!(log.is_following());
    push_lines(&mut log, 2..4);
    log.lay_out(SIZE, &dark_theme());
    assert_eq!(shown(&log), number_lines(1..4));

    // A long log starts paused.
    let mut log = LogState::new(LogSettings::default());
    push_lines(&mut log, 0..9);
    log.scroll_to_start();
    log.lay_out(SIZE, &dark_theme());
    assert!(!log.is_following());
    assert_eq!(shown(&log), number_lines(0..3));
}

#[test]
fn the_end_and_clear_cancel_a_start_that_waits_for_a_layout() {
    for is_cleared in [false, true] {
        let mut log = LogState::new(LogSettings::default());
        push_lines(&mut log, 0..9);
        log.scroll_to_start();
        if is_cleared {
            log.clear();
            push_lines(&mut log, 0..9);
        } else {
            log.scroll_to_end();
        }
        log.lay_out(SIZE, &dark_theme());
        assert!(log.is_following(), "{is_cleared}");
        assert_eq!(shown(&log), number_lines(6..9));
    }
}

#[test]
fn a_long_replacement_keeps_its_end_and_the_paused_place() {
    for max_lines in [0, 1, 10] {
        let mut log = create_log(max_lines, 10);
        log.scroll_by(-4);
        let (first, is_following) = (log.scroll_offset(), log.is_following());
        log.replace_lines(number_lines(0..1000));
        assert_eq!(log.num_lines(), max_lines);
        assert_eq!(log.scroll_offset(), first, "{max_lines}");
        assert_eq!(log.is_following(), is_following);
        let kept = log.source_text(position(0, 0)..position(max_lines, 0));
        assert_eq!(kept, number_lines(1000 - max_lines..1000).join("\n"));
    }
}
