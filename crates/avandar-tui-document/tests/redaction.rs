//! `Debug` shows counts and places, and never a document's text.

mod common;

use std::error::Error;
use std::fmt::Debug;
use std::path::Path;

use avandar_tui_document::{
    CommandLine, CommandOpener, Document, DocumentMotion, DocumentOutcome, EditorCommand,
    LogSettings, LogState, LogTail, Opener, PathStyle, Platform, RevealAction, TailSettings,
    Target, TmuxWindowOpener,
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
fn a_target_and_what_opens_it_show_no_path() {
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
    let path = Path::new("/").join(MARKER).join("a.rs");
    let editor = EditorCommand::new("vim").with_argument(MARKER);
    assert_no_marker(&editor);
    assert_no_marker(&editor.to_command_line(&path, Some(12)));
    assert_no_marker(&CommandLine::from_tmux_window(&editor, &path, Some(12)));
    assert_no_marker(&TmuxWindowOpener::new(editor));
    for platform in [Platform::MacOs, Platform::Linux, Platform::Windows] {
        assert_no_marker(&RevealAction::from_path(platform, &path));
    }
}

#[test]
fn a_failed_launch_does_not_show_its_target() {
    let opener = CommandOpener::new(|target: &Target| match target {
        Target::Url(url) => CommandLine::new("no-such-program-anywhere", [url]),
        _ => CommandLine::new("no-such-program-anywhere", [""]),
    });
    let target = Target::Url(format!("https://{MARKER}.example"));
    let error = opener.open(&target).unwrap_err();
    let cause = error.source().unwrap();
    // No number is asked for: on Windows the cause has no code.
    for shown in [
        format!("{error:?}"),
        format!("{error:#?}"),
        error.to_string(),
        cause.to_string(),
    ] {
        assert!(!shown.contains(MARKER), "{shown}");
    }
}
