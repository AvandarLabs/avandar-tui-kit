//! A log follows its end until the reader scrolls away.

#[path = "../common/mod.rs"]
mod common;

mod old_lines;

use avandar_tui_document::{LineOverflow, LogOutcome, LogSettings, LogState};
use common::{cell, dark_theme, lines_to_text};
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::Size;

const SIZE: Size = Size::new(20, 3);

fn build_numbered_lines(numbers: std::ops::Range<usize>) -> Vec<String> {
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
    for line in build_numbered_lines(numbers) {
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
    assert_eq!(shown(&log), build_numbered_lines(2..5));
    push_lines(&mut log, 5..9);
    assert_eq!(shown(&log), build_numbered_lines(6..9));
    assert_eq!(log.num_lines(), 9);
}

#[test]
fn one_row_up_from_the_end_moves_at_once() {
    let mut log = create_log(100, 9);
    assert_eq!(log.scroll_by(-1), -1);
    assert!(!log.is_following());
    assert_eq!(shown(&log), build_numbered_lines(5..8));
    push_lines(&mut log, 9..12);
    assert_eq!(shown(&log), build_numbered_lines(5..8));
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
    assert_eq!(shown(&log), build_numbered_lines(7..10));
}

#[test]
fn the_start_and_the_end_are_one_call_away() {
    let mut log = create_log(100, 9);
    push_lines(&mut log, 9..12);
    log.scroll_to_start();
    assert!(!log.is_following());
    assert_eq!(shown(&log), build_numbered_lines(0..3));
    log.scroll_to_end();
    assert!(log.is_following());
    assert_eq!(shown(&log), build_numbered_lines(9..12));
}

#[test]
fn a_log_can_start_at_its_first_line() {
    let mut log = LogState::new(LogSettings::default());
    push_lines(&mut log, 0..9);
    log.scroll_to_start();
    log.lay_out(SIZE, &dark_theme());
    assert_eq!(shown(&log), build_numbered_lines(0..3));
    assert!(!log.is_following());
}

#[test]
fn a_log_that_fits_keeps_following() {
    let mut log = create_log(100, 3);
    assert_eq!(log.scroll_by(-1), 0);
    log.scroll_to_start();
    assert!(log.is_following());
    push_lines(&mut log, 3..4);
    assert_eq!(shown(&log), build_numbered_lines(1..4));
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
fn scrolling_a_log_without_cells_does_not_follow_again() {
    let mut log = create_log(100, 20);
    log.scroll_by(-3);
    log.lay_out(Size::ZERO, &dark_theme());
    assert_eq!(log.scroll_by(-1), 0);
    assert!(!log.is_following());
    push_lines(&mut log, 20..25);
    log.lay_out(SIZE, &dark_theme());
    assert_eq!(shown(&log), build_numbered_lines(14..17));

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
    assert_eq!(shown(&log), build_numbered_lines(0..3));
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
    log.replace_lines(build_numbered_lines(0..25));
    assert_eq!(log.scroll_offset(), cell(10, 0));
}

#[test]
fn a_long_log_scrolls_past_65535_rows() {
    let mut log = create_log(100_000, 70_000);
    assert_eq!(log.scroll_offset(), cell(69_997, 0));
    assert_eq!(log.scroll_by(-10), -10);
    assert_eq!(shown(&log), build_numbered_lines(69_987..69_990));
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
    assert_eq!(shown(&log), build_numbered_lines(1..4));

    // A long log starts paused.
    let mut log = LogState::new(LogSettings::default());
    push_lines(&mut log, 0..9);
    log.scroll_to_start();
    log.lay_out(SIZE, &dark_theme());
    assert!(!log.is_following());
    assert_eq!(shown(&log), build_numbered_lines(0..3));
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
        assert_eq!(shown(&log), build_numbered_lines(6..9));
    }
}
