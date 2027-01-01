//! What a token names, and where a token starts and ends.

mod common;

use std::path::{Path, PathBuf};

use avandar_tui_document::{
    Document, DocumentMotion, PathStyle, PathTarget, Target, find_urls, token_at,
};
use common::create_view;

fn create_path_target(path: &str, line: Option<u32>) -> Target {
    Target::Path(PathTarget {
        path: PathBuf::from(path),
        line,
    })
}

fn create_url_target(url: &str) -> Target {
    Target::Url(url.to_owned())
}

#[test]
fn a_line_reference_gives_its_first_line() {
    for (token, path, line) in [
        ("src/main.rs", "src/main.rs", None),
        ("src/main.rs:12", "src/main.rs", Some(12)),
        ("src/main.rs:L12", "src/main.rs", Some(12)),
        ("src/main.rs:L1-L6", "src/main.rs", Some(1)),
        ("src/main.rs:L3-6", "src/main.rs", Some(3)),
        ("src/main.rs:12-20", "src/main.rs", Some(12)),
        ("src/main.rs:12:5", "src/main.rs", Some(12)),
        ("src/main.rs:0", "src/main.rs", Some(1)),
        ("a.rs:99999999999", "a.rs", Some(u32::MAX)),
        ("a.rs:twelve", "a.rs:twelve", None),
        ("a.rs:12:five", "a.rs:12:five", None),
        ("a:b/c.rs:7", "a:b/c.rs", Some(7)),
    ] {
        for style in [PathStyle::Posix, PathStyle::Windows] {
            let target = Target::from_token(token, style);
            assert_eq!(target, Some(create_path_target(path, line)), "{token}");
        }
    }
}

#[test]
fn a_range_of_columns_leaves_the_line() {
    for token in ["a.rs:12:5", "a.rs:12:5-9", "a.rs:12:5-13:1"] {
        for style in [PathStyle::Posix, PathStyle::Windows] {
            let target = Target::from_token(token, style);
            assert_eq!(
                target,
                Some(create_path_target("a.rs", Some(12))),
                "{token}"
            );
        }
    }
}

#[test]
fn a_malformed_column_range_stays_in_the_path() {
    for token in ["a.rs:12:5-", "a.rs:12:-9", "a.rs:12:5-x", "a.rs:12:five"] {
        for style in [PathStyle::Posix, PathStyle::Windows] {
            let target = Target::from_token(token, style);
            assert_eq!(target, Some(create_path_target(token, None)), "{token}");
        }
    }
}

#[test]
fn a_windows_path_keeps_its_drive_and_its_share() {
    for (token, path, line) in [
        (r"C:\a.rs", r"C:\a.rs", None),
        (r"C:\a.rs:12", r"C:\a.rs", Some(12)),
        ("C:/a.rs:12:5", "C:/a.rs", Some(12)),
        (r"\\server\share", r"\\server\share", None),
        (r"\\server\share\a.rs:3", r"\\server\share\a.rs", Some(3)),
        (r"src\main", r"src\main", None),
    ] {
        let target = Target::from_token(token, PathStyle::Windows);
        assert_eq!(target, Some(create_path_target(path, line)), "{token}");
    }
    assert_eq!(Target::from_token(r"src\main", PathStyle::Posix), None);
}

#[test]
fn punctuation_around_a_token_is_dropped() {
    for token in [
        "`a/b.rs:12`",
        "(a/b.rs:12),",
        "[a/b.rs:12]:",
        "<a/b.rs:12>;",
        "\"a/b.rs:12\".",
        "'a/b.rs:12'",
        "**a/b.rs:12**",
        "a/b.rs:12:",
    ] {
        let target = Target::from_token(token, PathStyle::Posix);
        assert_eq!(
            target,
            Some(create_path_target("a/b.rs", Some(12))),
            "{token}"
        );
    }
}

#[test]
fn an_address_is_http_or_https_and_nothing_else() {
    for (token, url) in [
        ("https://example.com/a?b=c#d", "https://example.com/a?b=c#d"),
        ("(http://example.com).", "http://example.com"),
        ("[docs](https://example.com/a)", "https://example.com/a"),
    ] {
        let target = Target::from_token(token, PathStyle::Posix);
        assert_eq!(target, Some(create_url_target(url)), "{token}");
    }
    for token in [
        "ftp://example.com/a",
        "file:///etc/passwd",
        "git+https://example.com/a.git",
        "https://",
        "word",
        "12:30:45",
        "...",
        "",
    ] {
        assert_eq!(Target::from_token(token, PathStyle::Posix), None, "{token}");
    }
}

#[test]
fn a_relative_path_is_joined_to_a_directory() {
    let base = Path::new("/work");
    let resolve = |token| {
        Target::from_token(token, PathStyle::Posix)
            .unwrap()
            .resolved_against(base)
    };
    let expected = Target::Path(PathTarget {
        path: base.join("src/a.rs"),
        line: Some(3),
    });
    assert_eq!(resolve("src/a.rs:3"), expected);
    assert_eq!(
        resolve("/etc/hosts"),
        create_path_target("/etc/hosts", None)
    );
    assert_eq!(
        resolve("https://example.com"),
        create_url_target("https://example.com")
    );
}

#[test]
fn the_path_style_is_that_of_the_system() {
    let expected = if cfg!(windows) {
        PathStyle::Windows
    } else {
        PathStyle::Posix
    };
    assert_eq!(PathStyle::native(), expected);
}

#[test]
fn a_token_is_found_from_each_of_its_cells() {
    let line = "in 漢字/a.rs, now";
    for column in 0..2 {
        assert_eq!(token_at(line, column), Some("in"));
    }
    assert_eq!(token_at(line, 2), None);
    // Both halves of a wide character, and the comma after the path.
    for column in 3..13 {
        assert_eq!(token_at(line, column), Some("漢字/a.rs"), "{column}");
    }
    assert_eq!(token_at(line, 13), None);
    for column in 14..17 {
        assert_eq!(token_at(line, column), Some("now"));
    }
    assert_eq!(token_at(line, 17), None);
    assert_eq!(token_at("", 0), None);
    assert_eq!(token_at("a ,, b", 2), None);
}

#[test]
fn the_cursor_finds_a_token_that_two_rows_share() {
    let text = "see src/document/state.rs:12 now";
    let mut state = create_view(Document::from_text(text), 12, 9);
    assert_eq!(state.token_under_cursor(), Some("see"));
    assert_eq!(state.target_under_cursor(PathStyle::Posix), None);
    for num_down in 1..=2 {
        let _ = state.apply(DocumentMotion::Down(1));
        assert_eq!(
            state.target_under_cursor(PathStyle::Posix),
            Some(create_path_target("src/document/state.rs", Some(12))),
            "{num_down}"
        );
    }
    let _ = state.apply(DocumentMotion::Down(1));
    assert_eq!(state.token_under_cursor(), Some("now"));
}

#[test]
fn the_logical_cursor_names_a_target_before_layout() {
    let document = Document::from_text("src/main.rs:12");
    let state = avandar_tui_document::DocumentState::new(
        document,
        avandar_tui_document::DocumentSettings::default(),
    );
    assert_eq!(state.cursor(), Some(common::position(0, 0)));
    assert_eq!(state.cursor_cell(), None);
    assert_eq!(state.token_under_cursor(), Some("src/main.rs:12"));
    assert_eq!(
        state.target_under_cursor(PathStyle::Posix),
        Some(create_path_target("src/main.rs", Some(12)))
    );
}

#[test]
fn a_view_without_a_cursor_has_no_token() {
    let state = common::create_view_without_cursor(Document::from_text("a/b"), 12, 9);
    assert_eq!(state.token_under_cursor(), None);
    assert_eq!(state.target_under_cursor(PathStyle::Posix), None);
}

#[cfg(feature = "markdown")]
#[test]
fn a_hidden_header_does_not_open_its_file() {
    let table = "| src/hidden.rs | B |\n|-|-|\n| src/shown.rs | x |";
    let document =
        Document::from_markdown(table, avandar_tui_document::MarkdownSettings::default());
    let mut state = create_view(document, 40, 10);
    let saved = state.cursor();
    for (width, path) in [
        (40, "src/hidden.rs"),
        (8, "src/shown.rs"),
        (40, "src/hidden.rs"),
    ] {
        state.lay_out(ratatui::layout::Size::new(width, 10), &common::dark_theme());
        assert_eq!(state.cursor(), saved);
        assert_eq!(state.token_under_cursor(), Some(path));
        assert_eq!(
            state.target_under_cursor(PathStyle::Posix),
            Some(create_path_target(path, None))
        );
    }
    let empty = "| src/hidden.rs | B |\n|-|-|\n| | |";
    let document =
        Document::from_markdown(empty, avandar_tui_document::MarkdownSettings::default());
    let state = create_view(document, 8, 10);
    assert_eq!(state.target_under_cursor(PathStyle::Posix), None);
}

#[cfg(feature = "markdown")]
#[test]
fn a_cut_table_cell_still_names_its_whole_path() {
    let markdown = "| File |\n| --- |\n| src/document/state.rs |";
    let settings = avandar_tui_document::MarkdownSettings::default();
    let mut state = create_view(Document::from_markdown(markdown, settings), 12, 9);
    let _ = state.apply(DocumentMotion::End);
    assert_eq!(
        state.target_under_cursor(PathStyle::Posix),
        Some(create_path_target("src/document/state.rs", None))
    );
}

#[test]
fn addresses_are_found_in_order_and_once() {
    let text = "https://b.example, (http://a.example/x) and https://b.example!\n\
        See [it](https://c.example/a_(b)) \"https://d.example/?q=1&r=2\" «https://e.example…»";
    assert_eq!(
        find_urls(text),
        [
            "https://b.example",
            "http://a.example/x",
            "https://c.example/a_",
            "https://d.example/?q=1&r=2",
            "https://e.example"
        ]
    );
}

#[test]
fn what_only_looks_like_an_address_is_left_out() {
    for text in [
        "http://",
        "https://...",
        "shttp://a.example",
        "git+https://a.example",
        "http:/a.example",
        "https",
        "",
    ] {
        assert!(find_urls(text).is_empty(), "{text}");
    }
}

#[test]
fn an_address_in_quoting_marks_is_found() {
    assert_eq!(find_urls("`https://a.example`"), ["https://a.example"]);
    assert_eq!(
        find_urls("\u{ab}https://é.example\u{bb}"),
        ["https://é.example"]
    );
}

/// The token after moving `num_right` at one width and laying out at another.
fn token_after_resize(
    document: Document,
    first_width: u16,
    num_right: u16,
    width: u16,
) -> Option<String> {
    let mut state = create_view(document, first_width, 9);
    if num_right > 0 {
        let _ = state.apply(DocumentMotion::Right(num_right));
    }
    state.lay_out(ratatui::layout::Size::new(width, 9), &common::dark_theme());
    state.token_under_cursor().map(str::to_owned)
}

#[test]
fn a_resize_names_the_token_shown_under_the_cursor() {
    let path = Some("src/main.rs".to_owned());
    // Onto a space the wrap drops, and past the end of a line.
    for (text, num_right) in [("see src/main.rs", 3), ("src/main.rs", 20)] {
        let document = Document::from_text(text);
        assert_eq!(
            token_after_resize(document, 30, num_right, 11),
            path,
            "{text}"
        );
    }
    let visible = Document::from_text("see src/main.rs");
    assert_eq!(token_after_resize(visible, 30, 3, 30), None);
}

#[cfg(feature = "markdown")]
#[test]
fn an_empty_first_field_names_the_token_shown_under_the_cursor() {
    for width in [30, 8] {
        let document = Document::from_markdown(
            "| | src/main.rs |\n|-|-|",
            avandar_tui_document::MarkdownSettings::default(),
        );
        let token = token_after_resize(document, width, 0, width);
        assert_eq!(token.as_deref(), Some("src/main.rs"), "{width}");
    }
}

#[test]
fn a_token_with_whitespace_is_not_a_path() {
    for token in [
        "src/my file.rs",
        r"C:\my docs\a.rs",
        "foo.rs\tbar.rs",
        "foo.rs\nbar.rs",
        "foo.rs\u{2003}bar.rs",
    ] {
        for style in [PathStyle::Posix, PathStyle::Windows] {
            assert_eq!(Target::from_token(token, style), None, "{token:?}");
        }
    }
    for style in [PathStyle::Posix, PathStyle::Windows] {
        assert_eq!(
            Target::from_token("src/main.rs:12:5", style),
            Some(create_path_target("src/main.rs", Some(12)))
        );
        assert_eq!(
            Target::from_token("https://example.com", style),
            Some(create_url_target("https://example.com"))
        );
    }
}

#[test]
fn a_word_and_a_file_address_name_nothing() {
    for token in ["word", "file:///tmp/a.rs"] {
        for style in [PathStyle::Posix, PathStyle::Windows] {
            assert_eq!(Target::from_token(token, style), None, "{token:?}");
        }
    }
}
