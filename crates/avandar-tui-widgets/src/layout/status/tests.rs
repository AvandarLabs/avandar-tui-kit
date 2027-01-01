//! Tests for which message is shown, for how long, and beside what.

use std::time::Duration;

use ratatui::style::{Color, Stylize};

use super::*;
use crate::style::theme::Palette;

const THEME: Theme = Theme::from_palette(Palette::Dark);

fn line(status: &StatusLine, width: u16) -> Line<'static> {
    let mut lines = status.to_lines(WidthLimit::Cells(width), &THEME);
    assert_eq!(lines.len(), 1);
    lines.remove(0)
}

fn row(status: &StatusLine, width: u16) -> String {
    line(status, width).to_string()
}

/// A status line with a message in every tier but the flash.
fn create_busy_status() -> StatusLine {
    let mut status = StatusLine::new();
    status.set_hint(Some("Enter opens".into()));
    status.set_warning(Some("offline".into()));
    status.set_background(Some("reading".into()));
    status
}

#[test]
fn the_strongest_message_is_shown_in_the_style_of_its_tier() {
    let mut status = create_busy_status();
    status.flash("saved".into(), FlashEnd::NextKey);
    let expected = [
        (StatusTier::Flash, "saved", Role::Value),
        (StatusTier::Background, "reading", Role::Info),
        (StatusTier::Warning, "offline", Role::Warning),
        (StatusTier::Hint, "Enter opens", Role::Muted),
    ];
    for (tier, text, role) in expected {
        assert_eq!(status.visible_tier(), Some(tier));
        assert_eq!(line(&status, 40).style, THEME.style(role));
        assert_eq!(row(&status, 40), text);
        match tier {
            StatusTier::Flash => assert_eq!(status.clear_on_key(), StatusOutcome::Expired),
            StatusTier::Background => status.set_background(None),
            StatusTier::Warning => status.set_warning(None),
            StatusTier::Hint => status.set_hint(None),
        }
    }
    assert_eq!(status.visible_tier(), None);
    assert_eq!(row(&status, 40), "");
}

#[test]
fn a_message_with_a_style_keeps_it() {
    let mut status = StatusLine::new();
    let message = Line::from(vec!["3".bold(), " lines".into()]).green();
    status.set_hint(Some(message.clone()));
    assert_eq!(line(&status, 40), message);
}

#[test]
fn a_flash_until_the_next_key_has_no_deadline() {
    let now = Instant::now();
    let mut status = StatusLine::new();
    assert_eq!(status.clear_on_key(), StatusOutcome::Ignored);
    status.flash("saved".into(), FlashEnd::NextKey);
    assert_eq!(status.next_deadline(), None);
    assert_eq!(status.tick(now), StatusOutcome::Ignored);
    assert_eq!(status.clear_on_key(), StatusOutcome::Expired);
    assert_eq!(status.clear_on_key(), StatusOutcome::Ignored);
}

#[test]
fn a_flash_until_a_moment_stays_whatever_is_pressed() {
    let now = Instant::now();
    let deadline = now + Duration::from_secs(3);
    let mut status = StatusLine::new();
    assert_eq!(status.next_deadline(), None);
    status.flash("saved".into(), FlashEnd::At(deadline));
    assert_eq!(status.next_deadline(), Some(deadline));
    assert_eq!(status.clear_on_key(), StatusOutcome::Ignored);
    assert_eq!(status.tick(now), StatusOutcome::Ignored);
    assert_eq!(status.visible_tier(), Some(StatusTier::Flash));
    assert_eq!(status.tick(deadline), StatusOutcome::Expired);
    assert_eq!(status.next_deadline(), None);
    assert_eq!(status.tick(deadline), StatusOutcome::Ignored);
}

#[test]
fn a_new_flash_replaces_the_old_one_and_its_end() {
    let now = Instant::now();
    let mut status = StatusLine::new();
    status.flash("one".into(), FlashEnd::At(now));
    status.flash("two".into(), FlashEnd::NextKey);
    assert_eq!(status.tick(now), StatusOutcome::Ignored);
    assert_eq!(row(&status, 40), "two");
}

#[test]
fn the_pinned_text_is_at_the_right_edge_of_any_message() {
    let mut status = create_busy_status();
    status.set_pinned(Some("F1 all".into()));
    assert_eq!(row(&status, 20), "reading       F1 all");
    assert_eq!(row(&status, 14), "reading F1 all");
    assert_eq!(row(&status, 13), "readi… F1 all");
    assert_eq!(row(&status, 8), "… F1 all");
    status.flash("saved".into(), FlashEnd::NextKey);
    assert_eq!(row(&status, 20), "saved         F1 all");
    assert_eq!(status.clear_on_key(), StatusOutcome::Expired);
    status.set_background(None);
    assert_eq!(row(&status, 20), "offline       F1 all");
    status.set_warning(None);
    assert_eq!(row(&status, 20), "Enter opens   F1 all");
    status.set_background(Some("reading".into()));
    let spans = line(&status, 20).spans;
    assert_eq!(spans[0].style, THEME.style(Role::Info));
    assert_eq!(
        spans.last().map(|span| span.style.fg),
        Some(Some(Color::DarkGray))
    );
}

#[test]
fn the_pinned_text_is_the_last_to_go() {
    let mut status = create_busy_status();
    status.set_pinned(Some("F1 all".into()));
    assert_eq!(row(&status, 7), "F1 all");
    assert_eq!(row(&status, 5), "F1 a…");
    assert_eq!(row(&status, 1), "…");
    assert_eq!(status.to_lines(WidthLimit::Cells(0), &THEME).len(), 0);

    let mut only_pinned = StatusLine::new();
    only_pinned.set_pinned(Some("F1 all".into()));
    assert_eq!(row(&only_pinned, 8), "  F1 all");
    assert_eq!(row(&only_pinned, 6), "F1 all");
    assert_eq!(row(&only_pinned, 4), "F1 …");
}

#[test]
fn without_a_width_every_text_is_as_it_was_given() {
    let message = "\u{2764}\u{FE0F}\u{200B}\tone";
    let mut status = StatusLine::new();
    let natural = |status: &StatusLine| status.to_lines(WidthLimit::Natural, &THEME)[0].to_string();
    status.set_hint(Some(message.into()));
    assert_eq!(natural(&status), message);
    status.set_pinned(Some("\u{1F468}\u{200D}\u{1F469}".into()));
    assert_eq!(
        natural(&status),
        format!("{message}  \u{1F468}\u{200D}\u{1F469}")
    );
    status.set_hint(None);
    assert_eq!(natural(&status), "\u{1F468}\u{200D}\u{1F469}");
}

#[test]
fn without_a_width_equal_neighbors_are_one_span_with_or_without_a_pin() {
    let mut status = StatusLine::new();
    status.set_hint(Some(Line::from(vec!["a".red(), "b".red()]).bold()));
    let merged = Line::from(vec!["ab".red()]).bold();
    assert_eq!(
        status.to_lines(WidthLimit::Natural, &THEME),
        std::slice::from_ref(&merged)
    );
    for pinned in [Line::default(), Line::from(Span::raw(""))] {
        status.set_pinned(Some(pinned));
        assert_eq!(
            status.to_lines(WidthLimit::Natural, &THEME),
            std::slice::from_ref(&merged)
        );
    }
}
