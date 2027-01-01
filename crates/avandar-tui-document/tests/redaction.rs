//! `Debug` shows counts and places, and never a document's text.

mod common;

use std::fmt::Debug;

use avandar_tui_document::{
    Document, DocumentMotion, DocumentOutcome, LogSettings, LogState, LogTail, PathStyle,
    TailSettings, Target,
};
use common::{create_view, dark_theme};
use ratatui::layout::Size;
use ratatui::text::Line;

const MARKER: &str = "s3cr3t";

fn assert_no_marker(value: &impl Debug) {
    for shown in [format!("{value:?}"), format!("{value:#?}")] {
        assert!(!shown.contains(MARKER), "{shown}");
        assert!(shown.contains(char::is_numeric), "{shown}");
    }
}

fn assert_document_is_redacted(document: Document) {
    assert_no_marker(&document);
    let mut state = create_view(document, 20, 5);
    assert_eq!(
        state.apply(DocumentMotion::Right(1)),
        DocumentOutcome::Consumed
    );
    assert_no_marker(&state);
    assert_no_marker(&state.rows()[0]);
    assert_no_marker(&state.to_widget_mut(&dark_theme()));
    #[cfg(feature = "mouse")]
    assert_no_marker(&state.to_surface_mut());
}

#[test]
fn no_type_shows_the_text_it_holds() {
    let text = format!("before {MARKER} after\nsecond {MARKER}");
    assert_document_is_redacted(Document::from_text(text.as_str()));
    assert_document_is_redacted(Document::from_lines([Line::from(text)]));
    #[cfg(feature = "markdown")]
    assert_document_is_redacted(Document::from_markdown(
        format!("# {MARKER}\n\n| {MARKER} |\n| --- |\n| [{MARKER}](https://{MARKER}) |"),
        avandar_tui_document::MarkdownSettings::default(),
    ));
}

#[test]
fn a_log_shows_no_text() {
    let mut log = LogState::new(LogSettings::default());
    log.push_line(format!("a line with {MARKER}"));
    log.lay_out(Size::new(20, 5), &dark_theme());
    assert_no_marker(&log);
    assert_no_marker(&log.rows()[0]);
    assert_no_marker(&log.to_widget_mut(&dark_theme()));
    #[cfg(feature = "mouse")]
    assert_no_marker(&log.to_surface_mut());
    let settings = TailSettings::default();
    assert_no_marker(&LogTail::from_bytes(MARKER.as_bytes(), false, &settings));
}

#[test]
fn a_target_shows_no_path() {
    for token in [
        format!("/{MARKER}/a.rs:12"),
        format!("https://{MARKER}.example"),
    ] {
        let target = Target::from_token(&token, PathStyle::Posix).unwrap();
        assert_no_marker(&target);
        if let Target::Path(target) = &target {
            assert_no_marker(target);
        }
    }
}
