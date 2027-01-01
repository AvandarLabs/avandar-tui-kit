# avandar-tui-document

Reading for terminal apps built with [ratatui](https://ratatui.rs) and
crossterm: documents with a cursor, markdown, logs that follow their end, and
opening the file or address under the cursor.

Two of its parts are thin layers over other crates. Use those directly when you
need no more than they do:

| Part | A thin layer over | What this crate adds | Use the base crate instead when |
| --- | --- | --- | --- |
| Markdown (`markdown`) | [`pulldown-cmark`](https://docs.rs/pulldown-cmark) | Styled, wrapped terminal rows with tables measured in cells and the toolkit's color roles | You need HTML, or your own layout from the parser's events |
| Opening | [`open`](https://docs.rs/open) | One trait, revealing a file, an editor in a new tmux window, and command lines a test can read | You only open a file or a URL with the system handler |
| Documents, logs, targets | nothing | The view, the following log and the token parser are this crate's own | A plain `Paragraph` with a scroll offset is enough |

If you only want markdown as a ratatui `Text`, without a view, look at
[`tui-markdown`](https://docs.rs/tui-markdown).

There are no default features. `markdown` adds the parser and `mouse` adds
selecting text with `ratatui-mouse`. Rust 1.88, ratatui 0.30 and crossterm 0.29
are required. The `avandar-tui-kit` umbrella has this crate as
`avandar_tui_kit::document`, behind its `document` feature, and its `markdown`
feature turns on this crate's.

## A document

```rust
use avandar_tui_document::{Document, DocumentMotion, DocumentSettings, DocumentState, MarkdownSettings};
use avandar_tui_widgets::Theme;
use ratatui::layout::Size;

let markdown = "# Notes\n\nSee src/main.rs:12 for the **loop**.";
let document = Document::from_markdown(markdown, MarkdownSettings::default());
let mut state = DocumentState::new(document, DocumentSettings::default());

// In a frame: `frame.render_widget(state.to_widget_mut(&theme), area)`.
let (size, theme) = (Size::new(20, 5), Theme::from_background(None, false));
state.lay_out(size, &theme);
let _ = state.apply(DocumentMotion::Down(2));
let _ = state.apply(DocumentMotion::WordForward(1));
assert_eq!(state.token_under_cursor(), Some("src/main.rs:12"));
```

The app reads its own files and decides which keys reach `handle_key`. A copy
between two cells returns the document's text, never the drawing: a wrapped
paragraph is one line, and an emoji family is whole.

## A log

A log shows its newest lines until the reader scrolls up, and again once the
reader is back at the end. While lines are pushed, the text in view stays in
view until it is itself dropped, and then the oldest line left is shown.
`replace_lines` keeps the line number in view, so the text moves when the start
of a tail does.

```rust
use avandar_tui_document::{LogSettings, LogState, LogTail, TailSettings};

let mut log = LogState::new(LogSettings::default());
log.push_line("started");
assert!(log.is_following());

// For a file: `LogTail::read(path, &TailSettings::default())`.
let tail = LogTail::from_bytes(b"started\nready\n", false, &TailSettings::default());
log.replace_lines(tail.text.lines().map(str::to_owned));
assert_eq!(log.num_lines(), 2);
```

This crate watches no file and has no timer: the app decides when to read.

## Opening

A token is a path, with the line it names, or an `http` or `https` address.
Every other scheme is left alone, so an address in a text cannot start the
handler of another scheme. A path can name a program, and `SystemOpener` runs
one: a macOS `.app` or a Windows `.exe`, for example.

```rust
use std::path::Path;

use avandar_tui_document::{CommandLine, EditorCommand, PathStyle, Target};

let target = Target::from_token("src/main.rs:12:5", PathStyle::Posix).unwrap();
let Target::Path(target) = target.resolved_against(Path::new("/work")) else {
    panic!("a path")
};
let editor = EditorCommand::from_environment_values(None, Some("nvim")).unwrap();
let command = CommandLine::from_tmux_window(&editor, &target.path, target.line);
// Compared as paths: Windows joins with `\`.
let file = Path::new(command.arguments.last().unwrap());
assert_eq!(file, Path::new("/work/src/main.rs"));
```

`SystemOpener` uses the system's own program, `RevealOpener` shows a file in the
file manager, `TmuxWindowOpener` runs the command above, and `CommandOpener`
runs one your app builds. A line reaches the file only through an editor that
takes one. Before the system handler gets a relative path it gets `./` in
front, so a name such as `mailto:a@b.com` is not read as an address.

Some editors read a remote name in an absolute path, such as `/ssh:host:/file`
in emacs. An app that shows text it did not write checks that the file exists
first.

## Limits

- A path with a space in it is not recognized in a text.
- A file is not revealed on Windows yet: `RevealOpener` returns `Unsupported`
  there. The other openers work on macOS, Linux and Windows, and
  `TmuxWindowOpener` needs tmux.
- On Linux a file manager opens the file's directory and does not select it.
  Revealing fails when there is no such directory.
- Opening blocks the caller: `SystemOpener` for a moment, as its rustdoc says,
  and a command until it ends.

How the parts fit together is in the
[guide](https://github.com/AvandarLabs/avandar-tui-kit/blob/main/docs/document.md).

## License

MIT.
