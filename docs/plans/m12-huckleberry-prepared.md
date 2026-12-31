# `m12-huckleberry-prepared` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** a command of huckleberry-cli's shell goes from its first question to
the end of its work in the toolkit's session, its result is held and scrolled by
the toolkit, and nothing reads escape codes back into styles any more. This ends
the app's M12.

**Architecture:** `PreparedCommand` keeps what the network gave and makes a
`PreparedForm` on the thread that draws. `prepared/session.rs` puts it in a
`FormSession`, with this app's keys, clock and look. The session gives its work
away once. What a command printed is a `Receipt` (`tui/job/receipt.rs`) over the
toolkit's `ResultHold`: it says what leaving leads to, and it holds the view that
may be shown again. Every text a command shows is a styled `Line`, painted only
where it goes to a stream.

**Tech Stack:** Rust edition 2024, ratatui 0.30, crossterm 0.29, tokio 1, and
`avandar-tui-kit` with the features it already has, from one commit.

**Repository:** `jpsyx/huckleberry-cli`, from the branch `feat/toolkit`. Every
path is relative to that repository.

**Specs:** [roadmap, M12](../specs/roadmap.md#m12-widgets-input),
[behavior that changes on purpose](../specs/roadmap.md#behavior-that-changes-on-purpose),
[a form with its work](../specs/avandar-tui-widgets.md#a-form-with-its-work) and
[the adoption](../specs/avandar-tui-widgets.md#huckleberry-cli).

---

## Before you start

| Needs | Command | Expected |
| --- | --- | --- |
| `m12-huckleberry-forms`, on `feat/toolkit` | `git fetch origin && git show origin/feat/toolkit:src/prompt/flow/form.rs \| grep -c "FormState"` | `1` or more |
| `FormSession` and `ResultHold` of the toolkit (`m12-form`), at the commit the app is pinned to | `cargo doc -p avandar-tui-widgets --no-deps && ls target/doc/avandar_tui_widgets/input \| grep -E "struct.(PreparedForm\|FormSession\|ResultHold)"` | Three files |
| The app passes at its base | `git switch -c feat/toolkit-prepared origin/feat/toolkit && cargo test --locked` | 1,458 tests pass |
| The build from before the change | `cargo build && mkdir -p "$BEFORE" && cp target/debug/huckleberry-cli "$BEFORE/"`, after `export BEFORE="$(mktemp -d)"` | The copy is there, outside this repository |

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| Only the shell reads painted text back | `grep -rln "painted_to_lines" src tests` | Give a caller that is not in Task 1 styled lines in the same way. |
| `is_read_view` names every command that only reads | `grep -n "fn is_read_view" -A25 src/interactive/operation.rs` | Keep the list as it is. A command that is not in it is never offered again. |
| `interactive::options` is reached by no command | `grep -rn "options::" src \| grep -v "options::fields\\\|^src/interactive/options"` | Its `pause` moves to where it is called. |
| A form in the shell is a `tui::forms::Forms` | `grep -rln "tui::forms\|super::forms" src tests` | Every one of them becomes a `CommandSession`. |

## Interfaces

### Consumes

```rust
// avandar_tui_kit::widgets::input
impl<C, W> PreparedForm<C, W> {
    pub fn new<M: FormModel<Context = C> + 'static>(form: FormState<M>, work: impl FnOnce(M::Output) -> W + 'static) -> Self;
}
pub enum SessionPhase { Collecting, Suspended, Ready, Working, Finished }
pub enum SessionOutcome { Ignored, Consumed, Moved, Suspended, WentHome, Cancelled, Ready }
pub enum WorkResult<C, W> { Done { should_go_home: bool }, AskAgain(PreparedForm<C, W>) }
impl<K, C, W> FormSession<K, C, W> {
    pub fn new(key: K, form: PreparedForm<C, W>, context: &C) -> Self;
    pub const fn key(&self) -> &K;
    pub const fn phase(&self) -> SessionPhase;
    pub fn resume(&mut self, key: &K) -> bool;
    pub fn take_work(&mut self) -> Option<W>;
    pub fn finish(&mut self, result: WorkResult<C, W>, context: &C);
    pub const fn should_go_home(&self) -> bool;
    pub fn error(&self) -> Option<&str>;
    pub fn handle_key(&mut self, key: &KeyEvent, context: &C) -> SessionOutcome;
    pub fn handle_paste(&mut self, text: &str, context: &C) -> SessionOutcome;
    pub fn refresh(&mut self, context: &C);
    pub fn record_size(&mut self, size: Size);
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
}

pub enum Retry { Offered, Never }
pub enum HoldOutcome { Ignored, Consumed, Dismissed, WentHome, RetryRequested }
impl ResultHold {
    pub fn success(lines: Vec<Line<'static>>) -> Self;
    pub fn failure(lines: Vec<Line<'static>>, retry: Retry) -> Self;
    pub fn with_hint(self, hint: impl Into<String>) -> Self;
    pub fn handle_key(&mut self, key: &KeyEvent) -> HoldOutcome;
    pub fn record_size(&mut self, size: Size);
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
}

// avandar_tui_kit::widgets::style
pub fn wrapped_height(lines: &[Line<'_>], width: u16) -> usize;
```

### Produces

```rust
// src/theme.rs
impl Theme {
    pub fn span(self, tone: Tone, text: impl Into<String>) -> Span<'static>;
    pub fn line(self, tone: Tone, text: impl Into<String>) -> Line<'static>;
    pub fn error_line(self, label: &str, message: &str) -> Line<'static>;
    pub fn paint_line(self, line: &Line<'_>) -> String;
    pub fn paint_lines(self, lines: &[Line<'_>]) -> String;
}

// src/render/mod.rs
pub fn print(lines: &[Line<'_>], theme: Theme);
pub fn print_text(text: &str);
pub fn note(line: &Line<'_>, theme: Theme);
pub fn note_text(text: &str);

// src/commands/prepared/mod.rs
pub type CommandForm = PreparedForm<FormContext, Execution>;
pub enum CommandProgress { Finished { home: bool }, Continue(Box<PreparedCommand>), Show(Box<CommandView>) }
impl PreparedCommand { pub fn open(self) -> CommandForm; }

// src/commands/prepared/session.rs
pub type CommandSession = FormSession<CommandPath, FormContext, Execution>;
pub fn create_session(path: CommandPath, command: PreparedCommand, now: f64) -> CommandSession;
pub fn apply(session: &mut CommandSession, input: &Input, now: f64) -> SessionOutcome;
pub fn draw(session: &mut CommandSession, now: f64, size: Size, theme: Theme) -> Vec<Line<'static>>;

// src/tui/job.rs and src/tui/mod.rs
impl Job {
    pub fn resume(session: CommandSession, theme: Theme) -> Self;
    pub fn visible(&self, panel: Size) -> Vec<Line<'static>>;
    pub const fn take_new_receipt(&mut self) -> bool;
    pub fn finish(self) -> (Landing, Option<CommandSession>);
}
pub fn draw_job(shell: &mut Shell, app: &mut App, job: Option<&mut Job>, now: f64) -> Result<bool>;

// src/interactive/operation.rs
pub struct CommandView { /* private */ }
impl CommandView {
    pub fn from_menu(path: &CommandPath, globals: &SessionOptions, theme: Theme) -> Result<Self>;
    pub async fn show(&self) -> Result<()>;
    pub fn can_show_again(&self) -> bool;
}
```

Gone: `theme::painted_to_lines`, `Theme::paint`, `tui::forms`,
`prepared::OpenForm`, `prepared::OpenCommand`, `interactive::pause` with the
questions `Ready?` and `Anything else?`, and `CommandDraft::is_unchanged_edit`.

## Files

This slice deletes `src/theme/painted.rs`, `src/tui/forms.rs` and
`src/commands/prepared/forms.rs`.

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/theme/painted.rs` | delete | The reader of escape codes |
| `src/theme.rs`, `src/theme/sgr.rs`, `src/render/*.rs`, `src/render/summary/view.rs` | change | Styled lines, painted where they go to a stream |
| `src/main.rs`, `src/session.rs`, `src/listing/mod.rs`, `src/prompt/mod.rs`, `src/prompt/host.rs`, `src/prompt/field.rs`, `src/commands/delete.rs`, `src/commands/export.rs`, `src/commands/views.rs`, `src/interactive/interrupt.rs`, `src/interactive/session_menu.rs`, `src/tui/draw/mod.rs` | change | What prints them |
| `src/commands/prepared/session.rs` | create | A command's session, with this app's keys and look |
| `src/commands/prepared/mod.rs`, `src/commands/prepared/utilities.rs` | change | A prepared command on the toolkit's form |
| `src/commands/prepared/forms.rs`, `src/tui/forms.rs` | delete | `PreparedForm` and `FormSession` |
| `src/tui/job/receipt.rs` | create | A result on the screen until it has been read |
| `src/tui/job.rs`, `src/tui/job/work.rs`, `src/tui/mod.rs`, `src/tui/input.rs`, `src/tui/draw/flow.rs` | change | A command from its first question to its result |
| `src/interactive/operation.rs`, `src/interactive/mod.rs`, `src/interactive/draft.rs`, `src/interactive/options/mod.rs` | change | A view that can be shown again, and no questions after a result |
| `src/prompt/flow/form.rs`, `src/prompt/flow/mod.rs` | change | What a session shares with a form outside the shell |
| `tests/command_results.rs` | create | What a result does in the shell |
| `src/commands/prepared/tests/*.rs`, `src/interactive/operation/summary_tests.rs`, `src/render/now/layout_tests.rs`, `tests/form_*.rs`, `tests/friendly_output.rs`, `tests/interactive_options.rs`, `tests/mixed_diapers.rs`, `tests/public_api.rs`, `tests/volume_units.rs`, `tests/support/interactive_pty.py`, `tests/support/prompt_driver.rs` | change | Their tests |
| `docs/architecture.md`, `docs/cli.md`, `docs/decisions.md`, `docs/tui.md` | change | What a result does now |

What this slice covers of [the inventory](../inventory/huckleberry-cli.md):

| Entry | Where it goes |
| --- | --- |
| Prepared commands | `PreparedForm` and `FormSession` |
| Retained form drafts | `FormSession`, one draft at a time, as today |
| Result hold and safe retry | `ResultHold`. The list of commands that only read stays here. |
| ANSI-to-spans parser | Deleted with its last producer |

## Rules for this slice

- **A pipe gets the same bytes**, and a terminal the same lines, as before the
  slice. So do exit codes and what a command says without a terminal.
- **Work is taken once.** Nothing may start a write a second time: not a held
  Enter, not a key that was waiting, not a retry.
- **Only a view that failed is offered again**, by the list of read-only commands
  that is there already. A write, an export and anything that may have done half
  of its work are not, and `r` does nothing there.
- **Only a fresh press counts** on a result: no repeat, no release, and no key
  that was typed before the result was on the screen.
- **Left, `h` and `a` go back from a result**, as from a question. Ctrl+C and
  Ctrl+D do too.
- **Leaving a view says nothing**, also when a sign-in or a setup question came
  before it. A question that is cancelled still says `Cancelled.`, and Home and
  errors stay as they are.
- **Esc during a write** waits for its result, and then leads home.
- **Every line of a result can be reached**, also after the panel changes its
  size.
- What a command prints is a `Line`. Nothing builds a string with escape codes
  but `Theme::paint_line`.

---

### Task 1: Styled lines, and no reader of escape codes

**Files:**

- Delete: `src/theme/painted.rs`
- Change: `src/theme.rs`, `src/theme/sgr.rs`, `src/prompt/host.rs`, the modules
  in `src/render/`, and everything that prints
- Test: `src/theme.rs`, `src/prompt/host.rs`, `tests/friendly_output.rs`,
  `tests/public_api.rs` and the tests that compared painted text

- [ ] **Step 1: Write the failing tests**

In `src/prompt/host.rs`, replace:

```rust
            crate::render::print(&["a receipt".to_owned()]);
            crate::render::note("and a word about it");
```

with:

```rust
            crate::render::print_text("a receipt");
            crate::render::note_text("and a word about it");
```

In `src/prompt/host.rs`, replace:

```rust
            crate::render::print(&[theme.success("Saved")]);
            crate::render::note(&theme.muted("in ml"));
```

with:

```rust
            crate::render::print(&[theme.line(Tone::Success, "Saved")], theme);
            crate::render::note(&theme.line(Tone::Muted, "in ml"), theme);
```

In `src/prompt/host.rs`, replace:

```rust
            assert_eq!(lines, [Line::from(styled)]);
```

with:

```rust
            assert_eq!(lines, [Line::from(styled)]);
            reply.send(Reply::Shown).expect("the writer is listening");
        }
        printing.join().expect("printing ends");
        remove();
    }

    #[test]
    fn a_host_gets_a_row_for_every_line_of_a_text() {
        let _serial = one_at_a_time();
        let channel = install();
        let theme = Theme::dark(true);
        let printing = std::thread::spawn(move || {
            crate::render::print_text("{\n  \"days\": 7\n}");
            let failure = theme.error_line("error:", "line 1\n  |\n^ expected");
            crate::render::note(&failure, theme);
        });
        let value = |text: &'static str| theme.line(Tone::Value, text);
        let failure = theme.error_line("error:", "line 1");
        for rows in [
            vec![Line::from("{"), "  \"days\": 7".into(), "}".into()],
            vec![failure, value("  |"), value("^ expected")],
        ] {
            let (request, reply) = channel.requests.recv().expect("output");
            let Request::Show(lines) = request else {
                panic!("output does not wait for a key");
            };
            assert_eq!(lines, rows);
```

In `src/theme.rs`, replace:

```rust
            assert_eq!(theme.paint(tone, "hello"), "hello");
```

with:

```rust
            let line = theme.line(tone, "hello");
            assert_eq!(theme.paint_line(&line), "hello");
```

In `src/theme.rs`, replace:

```rust
                theme.heading("hi") != "hi"
```

with:

```rust
                theme.paint_line(&theme.line(Tone::Heading, "hi")) != "hi"
```

In `src/theme.rs`, replace:

```rust
        assert_eq!(theme.accent("hi"), "\x1b[96mhi\x1b[0m");
        assert_eq!(theme.heading("hi"), "\x1b[1;95mhi\x1b[0m");
```

with:

```rust
        for (tone, painted) in [
            (Tone::Accent, "\x1b[96mhi\x1b[0m"),
            (Tone::Heading, "\x1b[1;95mhi\x1b[0m"),
        ] {
            assert_eq!(theme.paint_line(&theme.line(tone, "hi")), painted);
        }
```

In `src/theme.rs`, delete:

```rust
        }
    }

    #[test]
    fn a_painted_line_and_a_widget_look_the_same_in_every_palette() {
        for theme in every_theme() {
            for tone in Tone::ALL {
                let line = painted_to_line(&theme.paint(tone, "hello"));
                assert_eq!(line.spans[0].style, theme.style(tone), "{tone:?}");
                assert_eq!(line.spans[0].content, "hello");
            }
```

In `src/theme.rs`, replace:

```rust
            Theme::dark(true).muted("the keys")
```

with:

```rust
            "\x1b[90mthe keys\x1b[0m"
        );
        assert_eq!(
            Theme::dark(false).paint_lines(&[line, hint]),
            "10 ml \nthe keys"
```

In `src/theme.rs`, replace:

```rust
        assert_eq!(
            Theme::dark(false).error_line("error:", "no such file"),
            "error: no such file"
        );
```

with:

```rust
        let theme = Theme::dark(true);
        let line = theme.error_line("error:", "no such file");
        let painted = "\x1b[91merror:\x1b[0m \x1b[97mno such file\x1b[0m";
        assert_eq!(theme.paint_line(&line), painted);
```

- [ ] **Step 2: Run them**

Run: `cargo test --lib theme::`

Expected: FAIL. It does not compile: `cannot find function 'print_text' in module
'crate::render'`, and `no method named 'paint_lines'` among the errors.

- [ ] **Step 3: Make lines, and paint them where they are printed**

In `src/theme.rs`, replace:

```rust
//! `theme.success(...)`, a command name is `theme.accent(...)`, a hint is
//! `theme.muted(...)`. Eleven of the roles are the ones every terminal app
```

with:

```rust
//! `theme.line(Tone::Success, ...)`, and a command name in the middle of a line
//! is `theme.span(Tone::Accent, ...)`. Eleven of the roles are the ones every terminal app
```

In `src/theme.rs`, replace:

```rust
//! A full-screen view draws with [`Theme::style`], and a line that is printed
//! is painted with [`Theme::paint`]. Prompt colours follow stderr;
```

with:

```rust
//! Everything this tool says is a line of styled spans. A view and the shell draw
//! it as it is, and [`Theme::paint_line`] makes the text of it for a stream. Prompt colours follow stderr;
```

In `src/theme.rs`, replace:

```rust
mod painted;
mod sgr;

pub use painted::{painted_to_line, painted_to_lines};
```

with:

```rust
mod sgr;
```

In `src/theme.rs`, replace:

```rust
    /// Wraps `text` in the tone's escape sequence, or returns it unchanged
    /// when color is off.
    #[must_use]
    pub fn paint(self, tone: Tone, text: &str) -> String {
        if self.has_escapes {
            paint_styled(self.style(tone), text)
        } else {
            text.to_owned()
        }
    }

    /// A line of one role, for a screen.
    #[must_use]
    pub fn line(self, tone: Tone, text: impl Into<String>) -> Line<'static> {
        Line::from(Span::styled(text.into(), self.style(tone)))
    }

    /// A line that a part of the toolkit drew, with each span in its own
    /// escape sequence, or as plain text when color is off.
```

with:

```rust
    /// Some text of one role, for a line with several.
    #[must_use]
    pub fn span(self, tone: Tone, text: impl Into<String>) -> Span<'static> {
        Span::styled(text.into(), self.style(tone))
    }

    /// A line of one role.
    #[must_use]
    pub fn line(self, tone: Tone, text: impl Into<String>) -> Line<'static> {
        Line::from(self.span(tone, text))
    }

    /// One labelled failure line, as the binary prints it.
    #[must_use]
    pub fn error_line(self, label: &str, message: &str) -> Line<'static> {
        let label = self.span(Tone::Error, label);
        Line::from(vec![label, " ".into(), self.span(Tone::Value, message)])
    }

    /// A line as a stream takes it: each span in its own escape sequence, or
    /// plain text when color is off.
```

In `src/theme.rs`, replace:

```rust
    /// A section title.
    #[must_use]
    pub fn heading(self, text: &str) -> String {
        self.paint(Tone::Heading, text)
    }

    /// A key, a command name, a label.
    #[must_use]
    pub fn accent(self, text: &str) -> String {
        self.paint(Tone::Accent, text)
    }

    /// A value, or text that carries the answer.
    #[must_use]
    pub fn value(self, text: &str) -> String {
        self.paint(Tone::Value, text)
    }

    /// Secondary text: hints, units, anything the eye may skip.
    #[must_use]
    pub fn muted(self, text: &str) -> String {
        self.paint(Tone::Muted, text)
    }

    /// Something finished and worked.
    #[must_use]
    pub fn success(self, text: &str) -> String {
        self.paint(Tone::Success, text)
    }

    /// Something worked but deserves a second look.
    #[must_use]
    pub fn warning(self, text: &str) -> String {
        self.paint(Tone::Warning, text)
    }

    /// Something failed.
    #[must_use]
    pub fn error(self, text: &str) -> String {
        self.paint(Tone::Error, text)
    }

    /// A neutral note about what is happening.
    #[must_use]
    pub fn info(self, text: &str) -> String {
        self.paint(Tone::Info, text)
    }

    /// An interactive question waiting on an answer.
    #[must_use]
    pub fn prompt(self, text: &str) -> String {
        self.paint(Tone::Prompt, text)
    }

    /// The row that is today.
    #[must_use]
    pub fn today(self, text: &str) -> String {
        self.paint(Tone::Today, text)
    }

    /// A figure inside what is typical for this age.
    #[must_use]
    pub fn good(self, text: &str) -> String {
        self.paint(Tone::Good, text)
    }

    /// A figure outside it. Yellow, never red.
    #[must_use]
    pub fn attention(self, text: &str) -> String {
        self.paint(Tone::Attention, text)
    }

    /// One labelled failure line, as the binary prints it.
    #[must_use]
    pub fn error_line(self, label: &str, message: &str) -> String {
        format!("{} {}", self.error(label), self.value(message))
```

with:

```rust
    /// Lines as a stream takes them, one below the other.
    #[must_use]
    pub fn paint_lines(self, lines: &[Line<'_>]) -> String {
        let painted: Vec<String> = lines.iter().map(|line| self.paint_line(line)).collect();
        painted.join("\n")
```

In `src/theme/sgr.rs`, replace:

```rust
//! Styles as the escape codes of a painted line, and back.
//!
//! Prompts and lists print painted lines, and the shell draws the same lines as
//! spans. Going through one style in both directions is what keeps the two
//! from looking different.
```

with:

```rust
//! Styles as the escape codes of a painted line.
//!
//! The shell draws lines as they are. A stream has no cells to style, so what
//! goes to one is painted with these.
```

In `src/theme/sgr.rs`, delete:

```rust
/// The style that an escape sequence's body asks for. A code this tool never
/// writes changes nothing.
pub(super) fn sgr_to_style(body: &str) -> Style {
    let mut codes = body.split(';').filter_map(|code| code.parse::<u8>().ok());
    let mut style = Style::new();
    while let Some(code) = codes.next() {
        style = match code {
            0 => Style::new(),
            38 => read_color(&mut codes).map_or(style, |color| style.fg(color)),
            48 => read_color(&mut codes).map_or(style, |color| style.bg(color)),
            30..=37 => style.fg(NAMED[usize::from(code - 30)]),
            40..=47 => style.bg(NAMED[usize::from(code - 40)]),
            90..=97 => style.fg(NAMED[usize::from(code - 90) + 8]),
            100..=107 => style.bg(NAMED[usize::from(code - 100) + 8]),
            _ => MODIFIERS
                .into_iter()
                .find(|(_, known)| *known == code)
                .map_or(style, |(modifier, _)| style.add_modifier(modifier)),
        };
    }
    style
}

/// The color after a 38 or a 48.
fn read_color(codes: &mut impl Iterator<Item = u8>) -> Option<Color> {
    match codes.next()? {
        5 => codes.next().map(Color::Indexed),
        2 => Some(Color::Rgb(codes.next()?, codes.next()?, codes.next()?)),
        _ => None,
    }
}

```

In `src/theme/sgr.rs`, replace:

```rust
    fn a_style_and_its_codes_say_the_same() {
```

with:

```rust
    fn a_style_has_the_codes_of_its_modifiers_and_colors() {
```

In `src/theme/sgr.rs`, replace:

```rust
            assert_eq!(sgr_to_style(body), style, "{body}");
        }
    }

    #[test]
    fn a_reset_and_an_unknown_code_leave_no_style() {
        assert_eq!(sgr_to_style("0"), Style::new());
        assert_eq!(sgr_to_style("96;0"), Style::new());
        assert_eq!(sgr_to_style("53"), Style::new());
        assert_eq!(sgr_to_style("38;2;1"), Style::new());
    }
```

with:

```rust
        }
    }
```

Delete `src/theme/painted.rs`.

In `src/render/mod.rs`, replace:

```rust
//! returns `Vec<String>`: no printing, no clock, no network. That is what lets
//! a screen be asserted line by line rather than looked at, and it is why the
//! tests in this directory read like descriptions of what the screen says.
```

with:

```rust
//! returns lines of styled text: no printing, no clock, no network. That is what
//! lets a screen be asserted line by line rather than looked at, and it is why
//! the tests in this directory read like descriptions of what the screen says.
```

In `src/render/mod.rs`, replace:

```rust
use crate::theme::{painted_to_line, painted_to_lines};
```

with:

```rust
use avandar_tui_kit::widgets::style::line_to_portable;
use ratatui::text::{Line, Span};

use crate::prompt::host;
use crate::theme::Theme;
```

In `src/render/mod.rs`, replace:

```rust
pub fn print(lines: &[String]) {
    if crate::prompt::host::hosted() {
        crate::prompt::host::show(painted_to_lines(lines));
        return;
    }
    for line in lines {
        println!("{line}");
```

with:

```rust
pub fn print(lines: &[Line<'_>], theme: Theme) {
    if host::hosted() {
        host::show(lines.iter().flat_map(line_to_rows).collect());
    } else if !lines.is_empty() {
        println!("{}", theme.paint_lines(lines));
    }
}

/// Writes what another program reads to stdout, byte for byte.
pub fn print_text(text: &str) {
    if host::hosted() {
        host::show(text.lines().map(text_to_row).collect());
    } else {
        println!("{text}");
```

In `src/render/mod.rs`, replace:

```rust
pub fn note(line: &str) {
    if crate::prompt::host::hosted() {
        crate::prompt::host::show(vec![painted_to_line(line)]);
        return;
    }
    eprintln!("{line}");
}
```

with:

```rust
pub fn note(line: &Line<'_>, theme: Theme) {
    if host::hosted() {
        host::show(line_to_rows(line));
    } else {
        eprintln!("{}", theme.paint_line(line));
    }
}

/// The same for words without a look of their own.
pub fn note_text(text: &str) {
    if host::hosted() {
        host::show(text.lines().map(text_to_row).collect());
    } else {
        eprintln!("{text}");
    }
}

/// A line as a panel shows it: a row for each line of its text.
fn line_to_rows(line: &Line<'_>) -> Vec<Line<'static>> {
    let mut rows = vec![Line::default()];
    for span in &line.spans {
        for (position, text) in span.content.split('\n').enumerate() {
            if position > 0 {
                rows.push(Line::default());
            }
            if let Some(row) = rows.last_mut().filter(|_| !text.is_empty()) {
                let style = line.style.patch(span.style);
                row.push_span(Span::styled(text.to_owned(), style));
            }
        }
    }
    rows.iter().map(line_to_portable).collect()
}

fn text_to_row(text: &str) -> Line<'static> {
    line_to_portable(&Line::raw(text))
}
```

In `src/render/output.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::WidthLimit;
```

with:

```rust
use avandar_tui_kit::widgets::style::WidthLimit;
use ratatui::text::Line;
```

In `src/render/output.rs`, delete:

```rust

/// Chooses the terminal presentation or the original pipe payload.
#[must_use]
pub fn select(terminal: bool, human: Vec<String>, machine: &[String]) -> Vec<String> {
    if terminal { human } else { machine.to_vec() }
}
```

In `src/render/output.rs`, replace:

```rust
) -> Vec<String> {
```

with:

```rust
) -> Vec<Line<'static>> {
```

In `src/render/output.rs`, delete:

```rust
        .iter()
        .map(|line| theme.paint_line(line))
        .collect()
```

- [ ] **Step 4: Give every view its lines**

In `src/render/log.rs`, replace:

```rust
//! date on every one is harder to scan than the same rows under four dates.
```

with:

```rust
//! date on every one is harder to scan than the same rows under four dates.

use ratatui::text::Line;
```

In `src/render/log.rs`, replace:

```rust
) -> Vec<String> {
    if entries.is_empty() {
        return vec![theme.muted("nothing logged in this window")];
```

with:

```rust
) -> Vec<Line<'static>> {
    if entries.is_empty() {
        return vec![theme.line(Tone::Muted, "nothing logged in this window")];
```

In `src/render/log.rs`, replace:

```rust
                lines.push(String::new());
```

with:

```rust
                lines.push(Line::default());
```

In `src/render/log.rs`, replace:

```rust
            lines.push(if day == today {
                theme.today(&label)
            } else {
                theme.heading(&label)
            });
```

with:

```rust
            let tone = if day == today {
                Tone::Today
            } else {
                Tone::Heading
            };
            lines.push(theme.line(tone, label));
```

In `src/render/log.rs`, replace:

```rust
            lines.push(theme.muted(&format!("{}{notes}", " ".repeat(TITLE_WIDTH + 10))));
```

with:

```rust
            let indent = " ".repeat(TITLE_WIDTH + 10);
            lines.push(theme.line(Tone::Muted, format!("{indent}{notes}")));
```

In `src/render/log.rs`, replace:

```rust
        lines.push(String::new());
        lines.push(theme.muted(&format!(
            "{} more · pass --limit to see them",
            entries.len() - limit
        )));
```

with:

```rust
        let num_left = entries.len() - limit;
        let more = format!("{num_left} more · pass --limit to see them");
        lines.extend([Line::default(), theme.line(Tone::Muted, more)]);
```

In `src/render/log.rs`, replace:

```rust
pub fn row(entry: &Entry, calendar: &Calendar, theme: Theme) -> String {
    format!(
        "  {}  {}  {}",
        theme.muted(&format::pad_left(&format::clock(entry.start, calendar), 8)),
        theme.paint(
            tone_for(entry.kind),
            &format::pad(&entry.title, TITLE_WIDTH)
        ),
        theme.value(&entry.description)
    )
```

with:

```rust
pub fn row(entry: &Entry, calendar: &Calendar, theme: Theme) -> Line<'static> {
    let time = format::pad_left(&format::clock(entry.start, calendar), 8);
    let title = format::pad(&entry.title, TITLE_WIDTH);
    Line::from(vec![
        "  ".into(),
        theme.span(Tone::Muted, time),
        "  ".into(),
        theme.span(tone_for(entry.kind), title),
        "  ".into(),
        theme.span(Tone::Value, entry.description.clone()),
    ])
```

In `src/render/log.rs`, replace:

```rust
        lines(
            &entries(data),
            &calendar(),
            Theme::dark(false),
            limit,
            AFTERNOON,
        )
        .join("\n")
```

with:

```rust
        let theme = Theme::dark(false);
        theme.paint_lines(&lines(&entries(data), &calendar(), theme, limit, AFTERNOON))
```

In `src/render/log.rs`, replace:

```rust
        let plain = listing.lines(Theme::dark(false));
        let bottle_at = plain
            .iter()
            .find_map(|line| line.find("Bottle"))
            .expect("the bottle row");
        let diaper_at = plain
            .iter()
            .find_map(|line| line.find("Diaper"))
            .expect("the diaper row");
        assert_eq!(bottle_at, diaper_at, "{plain:?}");
```

with:

```rust
        let theme = Theme::dark(false);
        let plain = theme.paint_lines(&listing.lines(theme));
        let start_of = |kind| plain.lines().find_map(|line| line.find(kind));
        let bottle_at = start_of("Bottle").expect("the bottle row");
        assert_eq!(Some(bottle_at), start_of("Diaper"), "{plain}");
```

In `src/render/log.rs`, replace:

```rust
        let painted: Vec<String> = entries
            .iter()
            .map(|entry| row(entry, &calendar(), Theme::dark(true)))
            .collect();
        for (entry, line) in entries.iter().zip(&painted) {
            assert!(
                line.contains(&Theme::dark(true).sgr(tone_for(entry.kind))),
                "{:?} is not in its own colour: {line:?}",
                entry.kind
            );
```

with:

```rust
        let theme = Theme::dark(true);
        for entry in &entries {
            let line = row(entry, &calendar(), theme);
            let title = format::pad(&entry.title, TITLE_WIDTH);
            let title = theme.span(tone_for(entry.kind), title);
            assert!(line.spans.contains(&title), "{:?}: {line:?}", entry.kind);
```

In `src/render/now.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::cell_width;
```

with:

```rust
use avandar_tui_kit::widgets::style::cell_width;
use ratatui::text::Line;
```

In `src/render/now.rs`, replace:

```rust
/// The screen as lines of text, ready for stdout.
```

with:

```rust
/// The screen as lines, ready for stdout.
```

In `src/render/now.rs`, replace:

```rust
) -> Vec<String> {
    paint_rows(screen(view, dataset, calendar, units, now, width), theme)
```

with:

```rust
) -> Vec<Line<'static>> {
    rows_to_lines(screen(view, dataset, calendar, units, now, width), theme)
```

In `src/render/now.rs`, replace:

```rust
) -> Vec<String> {
    paint_rows(
```

with:

```rust
) -> Vec<Line<'static>> {
    rows_to_lines(
```

In `src/render/now.rs`, replace:

```rust
fn paint_rows(rows: Vec<Row>, theme: Theme) -> Vec<String> {
    rows.into_iter()
        .map(|row| {
            row.into_iter()
                .map(|piece| theme.paint(piece.tone, &piece.text))
                .collect()
        })
```

with:

```rust
fn rows_to_lines(rows: Vec<Row>, theme: Theme) -> Vec<Line<'static>> {
    let to_span = |piece: Piece| theme.span(piece.tone, piece.text);
    rows.into_iter()
        .map(|row| row.into_iter().map(to_span).collect())
```

In `src/render/now.rs`, replace:

```rust
        lines(
            &view,
            dataset,
            &calendar,
            Theme::dark(false),
            Units::Ml,
            at,
            None,
        )
```

with:

```rust
        let theme = Theme::dark(false);
        let lines = lines(&view, dataset, &calendar, theme, Units::Ml, at, None);
        lines.iter().map(ToString::to_string).collect()
```

In `src/render/now.rs`, replace:

```rust
        let summary =
            crate::render::summary::lines(&[], data, calendar, Theme::dark(false), Units::Ml, now)
                .join("\n");
```

with:

```rust
        let theme = Theme::dark(false);
        let lines = crate::render::summary::lines(&[], data, calendar, theme, Units::Ml, now);
        let summary = theme.paint_lines(&lines);
```

In `src/render/now.rs`, replace:

```rust
        let text = lines(&view, &data, &calendar, theme, Units::Ml, AFTERNOON, None).join("\n");
        assert!(text.contains("currently sleeping for 30m"), "{text}");
        assert!(
            text.contains(&theme.muted("(previous sleep finished 2h 10m ago · slept for 1h 20m)")),
```

with:

```rust
        let lines = lines(&view, &data, &calendar, theme, Units::Ml, AFTERNOON, None);
        let text = theme.paint_lines(&lines);
        assert!(text.contains("currently sleeping for 30m"), "{text}");
        let previous = "(previous sleep finished 2h 10m ago · slept for 1h 20m)";
        let previous = theme.span(Tone::Muted, previous);
        assert!(
            lines.iter().any(|line| line.spans.contains(&previous)),
```

In `src/render/now.rs`, replace:

```rust
        let text = lines(
            &view,
            &data,
            &calendar,
            Theme::dark(false),
            Units::Oz,
            AFTERNOON,
            None,
        )
        .join("\n");
```

with:

```rust
        let theme = Theme::dark(false);
        let lines = lines(&view, &data, &calendar, theme, Units::Oz, AFTERNOON, None);
        let text = theme.paint_lines(&lines);
```

In `src/render/now.rs`, replace:

```rust
        lines(
            &view,
            data,
            &calendar,
            Theme::dark(false),
            Units::Ml,
            at,
            None,
        )
        .join("\n")
```

with:

```rust
        let theme = Theme::dark(false);
        theme.paint_lines(&lines(&view, data, &calendar, theme, Units::Ml, at, None))
```

In `src/render/now.rs`, replace:

```rust
        let view = now::build(data, &calendar, rule(), at);
        lines(
```

with:

```rust
        let view = now::build(data, &calendar, rule(), at);
        let theme = Theme::dark(false);
        theme.paint_lines(&lines(
```

In `src/render/now.rs`, replace:

```rust
            &view,
            data,
            &calendar,
            Theme::dark(false),
            Units::Ml,
            at,
            Some(170),
```

with:

```rust
            &view,
            data,
            &calendar,
            theme,
            Units::Ml,
            at,
            Some(170),
```

In `src/render/now.rs`, replace:

```rust
            Some(170),
        )
        .join("\n")
```

with:

```rust
            Some(170),
        ))
```

In `src/render/now.rs`, replace:

```rust
        let text = lines(
            &view,
            &data,
            &calendar,
            Theme::dark(false),
            Units::Ml,
            AFTERNOON,
            None,
        )
        .join("\n");
```

with:

```rust
        let theme = Theme::dark(false);
        let lines = lines(&view, &data, &calendar, theme, Units::Ml, AFTERNOON, None);
        let text = theme.paint_lines(&lines);
```

In `src/render/now/layout_tests.rs`, replace:

```rust
    lines(
        &view,
        data,
        &calendar,
        Theme::dark(false),
        Units::Ml,
        AFTERNOON,
        width,
    )
```

with:

```rust
    let theme = Theme::dark(false);
    let lines = lines(&view, data, &calendar, theme, Units::Ml, AFTERNOON, width);
    lines.iter().map(ToString::to_string).collect()
```

In `src/render/now/layout_tests.rs`, replace:

```rust
            let rows = panel_lines(
                &view,
                &data,
                &calendar,
                Theme::dark(false),
                Units::Ml,
                AFTERNOON,
                Some(width),
            );
            let drawn = rows.join("\n");
```

with:

```rust
            let theme = Theme::dark(false);
            let width = Some(width);
            let rows = panel_lines(&view, &data, &calendar, theme, Units::Ml, AFTERNOON, width);
            let drawn = theme.paint_lines(&rows);
```

In `src/render/now/layout_tests.rs`, replace:

```rust
                !rows
```

with:

```rust
                !drawn
                    .lines()
```

In `src/render/stripes.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::WidthLimit;
```

with:

```rust
use avandar_tui_kit::widgets::style::WidthLimit;
use ratatui::text::Line;
```

In `src/render/stripes.rs`, replace:

```rust
pub fn lines(rows: &[StripeRow], theme: Theme) -> Vec<String> {
```

with:

```rust
pub fn lines(rows: &[StripeRow], theme: Theme) -> Vec<Line<'static>> {
```

In `src/render/stripes.rs`, replace:

```rust
    let drawn = chart.to_lines(WidthLimit::Natural, &theme.shared());
    let mut lines = vec![theme.heading("Where sleep lands"), String::new()];
    lines.extend(drawn.iter().map(|line| theme.paint_line(line)));
    lines.push(String::new());
    lines.push(theme.muted(LEGEND));
```

with:

```rust
    let mut lines = vec![
        theme.line(Tone::Heading, "Where sleep lands"),
        Line::default(),
    ];
    lines.extend(chart.to_lines(WidthLimit::Natural, &theme.shared()));
    lines.extend([Line::default(), theme.line(Tone::Muted, LEGEND)]);
```

In `src/render/stripes.rs`, replace:

```rust
        let drawn = lines(&rows(&data, 3), Theme::dark(false)).join("\n");
```

with:

```rust
        let theme = Theme::dark(false);
        let drawn = theme.paint_lines(&lines(&rows(&data, 3), theme));
```

In `src/render/stripes.rs`, replace:

```rust
        let evening = lines(&days, Theme::dark(false)).remove(2);
```

with:

```rust
        let evening = lines(&days, Theme::dark(false)).remove(2).to_string();
```

In `src/render/stripes.rs`, replace:

```rust
        let drawn = lines(&rows(&dataset(), 3), Theme::dark(false)).join("\n");
```

with:

```rust
        let theme = Theme::dark(false);
        let drawn = theme.paint_lines(&lines(&rows(&dataset(), 3), theme));
```

In `src/render/summary.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::WidthLimit;
```

with:

```rust
use avandar_tui_kit::widgets::style::WidthLimit;
use ratatui::text::Line;
```

In `src/render/summary.rs`, replace:

```rust
    now: f64,
) -> Vec<String> {
    let mut lines = table_lines(rows, units, theme);
```

with:

```rust
    now: f64,
) -> Vec<Line<'static>> {
    let mut lines = table_lines(rows, units, theme);
```

In `src/render/summary.rs`, replace:

```rust
        lines.push(theme.muted(&format!("{} is {age} old", dataset.child.name)));
    }
    lines.extend(footer(rows, dataset, calendar, theme, units, now));
    lines.push(theme.muted(&super::now::as_of(dataset, now)));
```

with:

```rust
        let age = format!("{} is {age} old", dataset.child.name);
        lines.push(theme.line(Tone::Muted, age));
    }
    lines.extend(footer(rows, dataset, calendar, theme, units, now));
    lines.push(theme.line(Tone::Muted, super::now::as_of(dataset, now)));
```

In `src/render/summary.rs`, replace:

```rust
    now: f64,
) -> Vec<String> {
    let age = age_in_days(dataset, calendar, now);
```

with:

```rust
    now: f64,
) -> Vec<Line<'static>> {
    let age = age_in_days(dataset, calendar, now);
```

In `src/render/summary.rs`, replace:

```rust
) -> Vec<String> {
    let mut lines = vec![String::new()];
    lines.extend(
        night_note(dataset)
            .into_iter()
            .map(|line| theme.muted(&line)),
    );
    lines.extend(averages(rows, theme, units, age));
```

with:

```rust
) -> Vec<Line<'static>> {
    let mut lines = vec![
        Line::default(),
        theme.line(Tone::Muted, night_note(dataset)),
    ];
    lines.push(averages(rows, theme, units, age));
```

In `src/render/summary.rs`, replace:

```rust
fn night_note(dataset: &Dataset) -> Vec<String> {
```

with:

```rust
fn night_note(dataset: &Dataset) -> String {
```

In `src/render/summary.rs`, replace:

```rust
    let label = |(hour, minute)| crate::domain::clock::TimeOfDay { hour, minute }.label();
    vec![format!(
```

with:

```rust
    let label = |(hour, minute)| crate::domain::clock::TimeOfDay { hour, minute }.label();
    format!(
```

In `src/render/summary.rs`, replace:

```rust
        dataset.timezone
    )]
```

with:

```rust
        dataset.timezone
    )
```

In `src/render/summary.rs`, replace:

```rust
fn table_lines(rows: &[DaySummary], units: Units, theme: Theme) -> Vec<String> {
    let table = create_table(rows, units, theme);
    let lines = table.to_lines(WidthLimit::Natural, &theme.shared());
    lines.iter().map(|line| theme.paint_line(line)).collect()
```

with:

```rust
fn table_lines(rows: &[DaySummary], units: Units, theme: Theme) -> Vec<Line<'static>> {
    let table = create_table(rows, units, theme);
    table.to_lines(WidthLimit::Natural, &theme.shared())
```

In `src/render/summary.rs`, replace:

```rust
    lines.into_iter().next_back().unwrap_or_default()
```

with:

```rust
    lines.last().map(ToString::to_string).unwrap_or_default()
```

In `src/render/summary.rs`, replace:

```rust
fn averages(rows: &[DaySummary], theme: Theme, units: Units, age: Option<i64>) -> Vec<String> {
```

with:

```rust
fn averages(rows: &[DaySummary], theme: Theme, units: Units, age: Option<i64>) -> Line<'static> {
```

In `src/render/summary.rs`, replace:

```rust
        return vec![theme.muted("no complete days with anything logged yet")];
    }

    let painted: Vec<String> = AVERAGED
        .iter()
        .filter_map(|figure| {
            let (pick, render, _) = figure;
            let mean = summaries::average(rows, pick)?;
            let standing = standing_of(rows, figure, age);
            Some(theme.paint(tone_for(standing), &render(mean, units)))
        })
        .collect();

    vec![format!(
        "{}{}",
        theme.muted(&format!(
            "average over {counted} complete day{}: ",
            if counted == 1 { "" } else { "s" }
        )),
        painted.join(&theme.muted(" · "))
    )]
```

with:

```rust
        return theme.line(Tone::Muted, "no complete days with anything logged yet");
    }

    let figures = AVERAGED.iter().filter_map(|figure| {
        let (pick, render, _) = figure;
        let mean = summaries::average(rows, pick)?;
        let standing = standing_of(rows, figure, age);
        Some(theme.span(tone_for(standing), render(mean, units)))
    });
    let days = if counted == 1 { "day" } else { "days" };
    let mut line = theme.line(
        Tone::Muted,
        format!("average over {counted} complete {days}: "),
    );
    for (position, figure) in figures.enumerate() {
        let dot = (position > 0).then(|| theme.span(Tone::Muted, " · "));
        line.spans.extend(dot.into_iter().chain([figure]));
    }
    line
```

In `src/render/summary.rs`, replace:

```rust
fn bands(rows: &[DaySummary], theme: Theme, age: Option<i64>) -> Vec<String> {
```

with:

```rust
fn bands(rows: &[DaySummary], theme: Theme, age: Option<i64>) -> Vec<Line<'static>> {
```

In `src/render/summary.rs`, replace:

```rust
        lines.push(theme.paint(tone_for(standing), &format!("  {}{aside}", band.label)));
```

with:

```rust
        lines.push(theme.line(tone_for(standing), format!("  {}{aside}", band.label)));
```

In `src/render/summary.rs`, replace:

```rust
    lines.push(String::new());
    lines.push(theme.muted(&format!("  {}", reference::PEDIATRICIAN_NOTE)));
```

with:

```rust
    lines.push(Line::default());
    lines.push(theme.line(Tone::Muted, format!("  {}", reference::PEDIATRICIAN_NOTE)));
```

In `src/render/summary.rs`, replace:

```rust
        lines(
            &rows,
            data,
            &calendar,
            Theme::dark(false),
            Units::Ml,
            AFTERNOON,
        )
        .join("\n")
```

with:

```rust
        let theme = Theme::dark(false);
        theme.paint_lines(&lines(&rows, data, &calendar, theme, Units::Ml, AFTERNOON))
```

In `src/render/summary.rs`, replace:

```rust
        lines(
            &rows,
            data,
            &calendar,
            Theme::dark(true),
            Units::Ml,
            AFTERNOON,
        )
        .join("\n")
```

with:

```rust
        let theme = Theme::dark(true);
        theme.paint_lines(&lines(&rows, data, &calendar, theme, Units::Ml, AFTERNOON))
```

In `src/render/summary.rs`, replace:

```rust
        let painted = lines(
            &rows,
            &data,
            &calendar,
            Theme::dark(true),
            Units::Ml,
            AFTERNOON,
        )
        .join("\n");
```

with:

```rust
        let theme = Theme::dark(true);
        let lines = lines(&rows, &data, &calendar, theme, Units::Ml, AFTERNOON);
        let painted = theme.paint_lines(&lines);
```

In `src/render/summary/view.rs`, replace:

```rust
    theme::{Theme, Tone, painted_to_lines},
```

with:

```rust
    theme::{Theme, Tone},
```

In `src/render/summary/view.rs`, replace:

```rust
        let notes = if self.is_hosted {
```

with:

```rust
        if self.is_hosted {
```

In `src/render/summary/view.rs`, replace:

```rust
        };
        painted_to_lines(&notes)
```

with:

```rust
        }
```

In `src/render/trends.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::WidthLimit;
```

with:

```rust
use avandar_tui_kit::widgets::style::WidthLimit;
use ratatui::text::Line;
```

In `src/render/trends.rs`, replace:

```rust
pub fn lines(rows: &[DaySummary], metric: TrendMetric, theme: Theme, units: Units) -> Vec<String> {
    let mut lines = vec![theme.heading(metric.title()), String::new()];
    let chart = create_chart(rows, metric, theme, units);
    let Some(peak) = chart.peak() else {
        lines.push(theme.muted("nothing logged in this window"));
        return lines;
    };
    let drawn = chart.to_lines(WidthLimit::Natural, &theme.shared());
    lines.extend(drawn.iter().map(|line| theme.paint_line(line)));

    lines.push(String::new());
    if let Some(mean) = summaries::average(rows, |row| metric.of(row)) {
        lines.push(theme.muted(&format!(
            "average {} · peak {}",
            metric.render(mean, units),
            metric.render(peak, units)
        )));
    }
    let values: Vec<_> = rows.iter().rev().map(|row| Some(metric.of(row))).collect();
    lines.push(theme.muted(&format!(
        "{} {}",
        format::pad("", usize::from(LABEL_WIDTH)),
        build_sparkline(&values, WidthLimit::Natural)
    )));
```

with:

```rust
pub fn lines(
    rows: &[DaySummary],
    metric: TrendMetric,
    theme: Theme,
    units: Units,
) -> Vec<Line<'static>> {
    let mut lines = vec![theme.line(Tone::Heading, metric.title()), Line::default()];
    let chart = create_chart(rows, metric, theme, units);
    let Some(peak) = chart.peak() else {
        lines.push(theme.line(Tone::Muted, "nothing logged in this window"));
        return lines;
    };
    lines.extend(chart.to_lines(WidthLimit::Natural, &theme.shared()));

    lines.push(Line::default());
    if let Some(mean) = summaries::average(rows, |row| metric.of(row)) {
        let (mean, peak) = (metric.render(mean, units), metric.render(peak, units));
        lines.push(theme.line(Tone::Muted, format!("average {mean} · peak {peak}")));
    }
    let values: Vec<_> = rows.iter().rev().map(|row| Some(metric.of(row))).collect();
    let indent = format::pad("", usize::from(LABEL_WIDTH));
    let sparkline = build_sparkline(&values, WidthLimit::Natural);
    lines.push(theme.line(Tone::Muted, format!("{indent} {sparkline}")));
```

In `src/render/trends.rs`, replace:

```rust
        lines(&rows(data, 3), metric, Theme::dark(false), Units::Ml).join("\n")
```

with:

```rust
        let theme = Theme::dark(false);
        theme.paint_lines(&lines(&rows(data, 3), metric, theme, Units::Ml))
```

In `src/listing/mod.rs`, replace:

```rust
use ratatui::style::Style;
```

with:

```rust
use ratatui::{style::Style, text::Line};
```

In `src/listing/mod.rs`, replace:

```rust
    pub fn lines(&self, theme: Theme) -> Vec<String> {
```

with:

```rust
    pub fn lines(&self, theme: Theme) -> Vec<Line<'static>> {
```

In `src/listing/mod.rs`, replace:

```rust
        lines.iter().map(|line| theme.paint_line(line)).collect()
```

with:

```rust
        lines
```

In `src/listing/mod.rs`, replace:

```rust
        crate::render::print(
            &row.detail
                .iter()
                .map(|(label, value)| {
                    format!(
                        "{}  {}",
                        theme.accent(&format::pad(label, width)),
                        theme.value(&text_to_portable(value))
                    )
                })
                .collect::<Vec<_>>(),
        );
```

with:

```rust
        let to_line = |(label, value): &(String, String)| {
            Line::from(vec![
                theme.span(Tone::Accent, format::pad(label, width)),
                "  ".into(),
                theme.span(Tone::Value, text_to_portable(value)),
            ])
        };
        let lines: Vec<Line<'static>> = row.detail.iter().map(to_line).collect();
        crate::render::print(&lines, theme);
```

In `src/listing/mod.rs`, replace:

```rust
            crate::render::note(&theme.muted(&self.empty));
```

with:

```rust
            crate::render::note(&theme.line(Tone::Muted, &*self.empty), theme);
```

In `src/listing/mod.rs`, replace:

```rust
            crate::render::print(&self.lines(theme));
```

with:

```rust
            crate::render::print(&self.lines(theme), theme);
```

In `src/listing/mod.rs`, replace:

```rust
    #[test]
    fn the_plain_rendering_is_the_title_the_count_the_headings_and_the_rows() {
        let lines = listing().lines(Theme::dark(false));
        let text = lines.join("\n");
```

with:

```rust
    /// What a pipe gets.
    fn plain(listing: &Listing<'_>) -> String {
        let theme = Theme::dark(false);
        theme.paint_lines(&listing.lines(theme))
    }

    #[test]
    fn the_plain_rendering_is_the_title_the_count_the_headings_and_the_rows() {
        let text = plain(&listing());
```

In `src/listing/mod.rs`, replace:

```rust
        let piped = listing.lines(Theme::dark(false)).join("\n");
```

with:

```rust
        let piped = plain(&listing);
```

In `src/listing/mod.rs`, replace:

```rust
            assert_eq!(*line, format!("  {name}{first}{kind}{second}{detail}"));
```

with:

```rust
            assert_eq!(
                line.to_string(),
                format!("  {name}{first}{kind}{second}{detail}")
            );
```

In `src/listing/mod.rs`, replace:

```rust
        let text = listing.lines(theme).join("\n");
```

with:

```rust
        let text = theme.paint_lines(&listing.lines(theme));
```

In `src/listing/mod.rs`, replace:

```rust
        assert_eq!(
            listing.lines(Theme::dark(false)),
            vec!["nothing logged yet".to_owned()]
        );
```

with:

```rust
        assert_eq!(plain(&listing), "nothing logged yet");
```

In `src/listing/mod.rs`, replace:

```rust
        let listing = listing().query(Some("badger"));
        let text = listing.lines(Theme::dark(false)).join("\n");
```

with:

```rust
        let listing = listing().query(Some("badger"));
        let text = plain(&listing);
```

In `src/listing/mod.rs`, replace:

```rust
        let listing = listing().query(Some("diaper"));
        let text = listing.lines(Theme::dark(false)).join("\n");
```

with:

```rust
        let listing = listing().query(Some("diaper"));
        let text = plain(&listing);
```

- [ ] **Step 5: Say everything else in lines too**

In `src/main.rs`, replace:

```rust
            eprintln!("{}", theme.error_line("error:", &format!("{error}")));
```

with:

```rust
            report(theme, &format!("{error}"));
```

In `src/main.rs`, replace:

```rust
            eprintln!("{}", theme.error_line("error:", &format!("{error:#}")));
```

with:

```rust
            report(theme, &format!("{error:#}"));
```

In `src/main.rs`, replace:

```rust
}
```

with:

```rust
}

fn report(theme: Theme, message: &str) {
    eprintln!("{}", theme.paint_line(&theme.error_line("error:", message)));
}
```

In `src/session.rs`, replace:

```rust
use crate::theme::Theme;
```

with:

```rust
use crate::theme::{Theme, Tone};
```

In `src/session.rs`, replace:

```rust
        crate::render::note(&self.theme.info(message));
```

with:

```rust
        self.say(Tone::Info, message);
```

In `src/session.rs`, replace:

```rust
            crate::render::note(&self.theme.muted(message));
```

with:

```rust
            self.say(Tone::Muted, message);
```

In `src/session.rs`, replace:

```rust
    pub fn table(&self, title: &str, headers: &[&str], rows: &[Vec<String>], machine: &[String]) {
```

with:

```rust
    pub fn table(&self, title: &str, headers: &[&str], rows: &[Vec<String>], machine: &[String]) {
        if !self.human_output() {
            for line in machine {
                crate::render::print_text(line);
            }
            return;
        }
```

In `src/session.rs`, replace:

```rust
        let human = crate::render::output::table_with_width(
            title,
            headers,
            rows,
            self.output_theme(),
            available,
        );
        crate::render::print(&crate::render::output::select(
            self.human_output(),
            human,
            machine,
        ));
```

with:

```rust
        let theme = self.output_theme();
        let table = crate::render::output::table_with_width(title, headers, rows, theme, available);
        crate::render::print(&table, theme);
```

In `src/session.rs`, replace:

```rust
        crate::render::note(&self.theme.success(&format!("{prefix}{message}")));
```

with:

```rust
        self.say(Tone::Success, &format!("{prefix}{message}"));
```

In `src/session.rs`, replace:

```rust
        crate::render::note(&self.theme.warning(message));
```

with:

```rust
        self.say(Tone::Warning, message);
```

In `src/session.rs`, replace:

```rust
        crate::render::note(&self.theme.attention(message));
```

with:

```rust
        self.say(Tone::Attention, message);
    }

    fn say(&self, tone: Tone, message: &str) {
        crate::render::note(&self.theme.line(tone, message), self.theme);
```

In `src/commands/delete.rs`, replace:

```rust
    crate::render::print(&[format!("deleted\t{}", edit::token_for(&answer.at))]);
```

with:

```rust
    crate::render::print_text(&format!("deleted\t{}", edit::token_for(&answer.at)));
```

In `src/commands/delete.rs`, replace:

```rust
            crate::render::print(&[format!("{}\t{}", row.key, row.cells.join("\t"))]);
```

with:

```rust
            crate::render::print_text(&format!("{}\t{}", row.key, row.cells.join("\t")));
```

In `src/commands/delete.rs`, replace:

```rust
                crate::render::print(&[format!(
```

with:

```rust
                crate::render::print_text(&format!(
```

In `src/commands/delete.rs`, replace:

```rust
                )]);
```

with:

```rust
                ));
```

In `src/commands/export.rs`, replace:

```rust
        None => crate::render::print(std::slice::from_ref(&text)),
```

with:

```rust
        None => crate::render::print_text(&text),
```

In `src/commands/views.rs`, replace:

```rust
        crate::render::print(&[serde_json::to_string_pretty(&as_json(&view, &dataset, at))?]);
```

with:

```rust
        render::print_text(&serde_json::to_string_pretty(&as_json(
            &view, &dataset, at,
        ))?);
```

In `src/commands/views.rs`, replace:

```rust
    render::print(&render_lines(
```

with:

```rust
    let theme = context.output_theme();
    let lines = render_lines(
```

In `src/commands/views.rs`, replace:

```rust
        &calendar,
        context.output_theme(),
```

with:

```rust
        &calendar,
        theme,
```

In `src/commands/views.rs`, replace:

```rust
        context.screen_width(),
    ));
```

with:

```rust
        context.screen_width(),
    );
    render::print(&lines, theme);
```

In `src/commands/views.rs`, replace:

```rust
        let painted: Vec<_> = lines.iter().map(|line| theme.paint_line(line)).collect();
        render::print(&painted);
    } else if json {
        render::print(&[serde_json::to_string_pretty(&rows_as_json(view.rows))?]);
```

with:

```rust
        render::print(&lines, theme);
    } else if json {
        render::print_text(&serde_json::to_string_pretty(&rows_as_json(view.rows))?);
```

In `src/commands/views.rs`, replace:

```rust
        render::print(&render::summary::lines(
```

with:

```rust
        let lines = render::summary::lines(
```

In `src/commands/views.rs`, replace:

```rust
        ));
```

with:

```rust
        );
        render::print(&lines, theme);
```

In `src/commands/views.rs`, replace:

```rust
    render::print(&render::trends::lines(
        &rows,
        metric,
        context.output_theme(),
        units(context),
    ));
```

with:

```rust
    let theme = context.output_theme();
    let lines = render::trends::lines(&rows, metric, theme, units(context));
    render::print(&lines, theme);
```

In `src/commands/views.rs`, replace:

```rust
    render::print(&render::stripes::lines(&rows, context.output_theme()));
```

with:

```rust
    let theme = context.output_theme();
    render::print(&render::stripes::lines(&rows, theme), theme);
```

In `src/interactive/interrupt.rs`, replace:

```rust
            crate::render::note("Stopped waiting. A submitted request may have completed; check logs before retrying.");
```

with:

```rust
            crate::render::note_text("Stopped waiting. A submitted request may have completed; check logs before retrying.");
```

In `src/interactive/mod.rs`, replace:

```rust
                crate::render::note(&help);
```

with:

```rust
                crate::render::note_text(&help);
```

In `src/interactive/operation.rs`, replace:

```rust
                crate::render::note(&theme.error_line("error:", &format!("{error:#}")));
```

with:

```rust
                let line = theme.error_line("error:", &format!("{error:#}"));
                crate::render::note(&line, theme);
```

In `src/interactive/operation.rs`, replace:

```rust
        crate::render::note("The entry is unchanged.");
```

with:

```rust
        crate::render::note_text("The entry is unchanged.");
```

In `src/interactive/options/mod.rs`, replace:

```rust
                crate::render::note(
```

with:

```rust
                crate::render::note_text(
```

In `src/interactive/options/mod.rs`, replace:

```rust
                crate::render::note(&command.render_long_help().to_string());
```

with:

```rust
                crate::render::note_text(&command.render_long_help().to_string());
```

In `src/interactive/options/mod.rs`, replace:

```rust
            crate::render::note(env!("CARGO_PKG_VERSION"));
```

with:

```rust
            crate::render::note_text(env!("CARGO_PKG_VERSION"));
```

In `src/interactive/session_menu.rs`, replace:

```rust
            crate::render::note(&format!("{error:#}"));
```

with:

```rust
            crate::render::note_text(&format!("{error:#}"));
```

In `src/prompt/field.rs`, replace:

```rust
        let painted: Vec<String> = lines.iter().map(|line| theme.paint_line(line)).collect();
        assert_eq!(
            painted,
            [
                theme.prompt("When?"),
                theme.muted(help),
                format!("{}{}", theme.value("[now] > "), theme.value("1pm")),
```

with:

```rust
        let answer = ["[now] > ", "1pm"].map(|text| theme.span(Tone::Value, text));
        assert_eq!(
            lines,
            [
                theme.line(Tone::Prompt, "When?"),
                theme.line(Tone::Muted, help),
                Line::from(answer.to_vec()),
```

In `src/prompt/mod.rs`, replace:

```rust
use crate::theme::Theme;
```

with:

```rust
use crate::theme::{Theme, Tone};
```

In `src/prompt/mod.rs`, replace:

```rust
        match question.read_reply(&typed) {
            QuestionReply::Accepted(value) => return Ok(value),
            _ => crate::render::note(&theme.warning("An answer is required.")),
        }
```

with:

```rust
        if let QuestionReply::Accepted(value) = question.read_reply(&typed) {
            return Ok(value);
        }
        let warning = theme.line(Tone::Warning, "An answer is required.");
        crate::render::note(&warning, theme);
```

In `src/tui/draw/mod.rs`, replace:

```rust
            for line in printed.iter().filter(|line| !line.trim().is_empty()) {
```

with:

```rust
            let printed = printed.iter().map(ToString::to_string);
            for line in printed.filter(|line| !line.trim().is_empty()) {
```

In `src/tui/job.rs`, replace:

```rust
            crate::render::note(&theme.error_line("error:", &format!("{error:#}")));
```

with:

```rust
            crate::render::note(&theme.error_line("error:", &format!("{error:#}")), theme);
```

- [ ] **Step 6: Compare lines in the tests**

`tests/friendly_output.rs` gets one that runs the program with a pipe: what a
script reads has no escape code and no extra line.

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
                crate::render::note(&format!("Saved {note}"));
```

with:

```rust
                crate::render::note_text(&format!("Saved {note}"));
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
                crate::render::note("Saved exactly once");
```

with:

```rust
                crate::render::note_text("Saved exactly once");
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
                crate::render::note("Prerequisite saved once");
```

with:

```rust
                crate::render::note_text("Prerequisite saved once");
```

In `tests/form_controls.rs`, replace:

```rust
    theme::Theme,
```

with:

```rust
    theme::{Theme, Tone},
```

In `tests/form_controls.rs`, replace:

```rust
    assert_eq!(theme.paint_line(&lines[3]), theme.warning(trouble));
```

with:

```rust
    assert_eq!(lines[3], theme.line(Tone::Warning, trouble));
```

In `tests/friendly_output.rs`, replace:

```rust
    output::table_with_width(title, headers, rows, Theme::dark(false), 80)
```

with:

```rust
    table(title, headers, rows, 80)
}

fn table(title: &str, headers: &[&str], rows: &[Vec<String>], width: usize) -> Vec<String> {
    let lines = output::table_with_width(title, headers, rows, Theme::dark(false), width);
    lines.iter().map(ToString::to_string).collect()
```

In `tests/friendly_output.rs`, replace:

```rust
fn pipes_keep_the_original_machine_payload_exactly() {
    let machine = vec!["start\t1790564400".into(), "duration_seconds\t9000".into()];
    let human = vec!["😴 Sleep recorded".into(), "Duration  2h 30m".into()];
    assert_eq!(output::select(false, human.clone(), &machine), machine);
    assert_eq!(output::select(true, human.clone(), &machine), human);
```

with:

```rust
fn a_pipe_gets_the_machine_payload_and_nothing_else() {
    let config = std::env::temp_dir().join(format!("h-piped-{}.toml", std::process::id()));
    std::fs::write(&config, "timezone = 'UTC'\nunits = 'oz'\n").unwrap();
    let shown = std::process::Command::new(env!("CARGO_BIN_EXE_huckleberry-cli"))
        .args(["config", "show", "--config"])
        .arg(&config)
        .output()
        .unwrap();
    std::fs::remove_file(&config).unwrap();
    let shown = String::from_utf8(shown.stdout).unwrap();
    let expected = app::config::Config {
        timezone: "UTC".to_owned(),
        units: "oz".to_owned(),
        ..Default::default()
    };
    let expected = app::commands::settings::lines(&expected).join("\n");
    assert_eq!(shown, format!("{expected}\n"));
```

In `tests/friendly_output.rs`, replace:

```rust
    let lines = output::table_with_width(
        "Bottles",
        &["Child", "Notes"],
        &rows,
        Theme::dark(false),
        28,
    );
```

with:

```rust
    let lines = table("Bottles", &["Child", "Notes"], &rows, 28);
```

In `tests/friendly_output.rs`, replace:

```rust
    let lines = output::table_with_width(
        "Settings",
        &["Detail", "Value"],
        &[vec![
            "Measurements".into(),
            "Kilograms and centimetres".into(),
        ]],
        Theme::dark(false),
        28,
    );
```

with:

```rust
    let rows = [vec![
        "Measurements".into(),
        "Kilograms and centimetres".into(),
    ]];
    let lines = table("Settings", &["Detail", "Value"], &rows, 28);
```

In `tests/mixed_diapers.rs`, replace:

```rust
        let text = render::now::lines(
            &view,
            &data,
            &calendar,
            Theme::dark(false),
            Units::Ml,
            NOW,
            Some(120),
        )
        .join("\n");
```

with:

```rust
        let theme = Theme::dark(false);
        let lines = render::now::lines(&view, &data, &calendar, theme, Units::Ml, NOW, Some(120));
        let text = theme.paint_lines(&lines);
```

In `tests/public_api.rs`, replace:

```rust
        &calendar,
        app::domain::today::DayRule::discrete(6.0, 19.5),
        AFTERNOON,
    );
    let screen = render::now::lines(
        &view,
        &dataset,
        &calendar,
        Theme::dark(false),
```

with:

```rust
        &calendar,
        app::domain::today::DayRule::discrete(6.0, 19.5),
        AFTERNOON,
    );
    let lines = render::now::lines(
        &view,
        &dataset,
        &calendar,
        Theme::dark(false),
```

In `tests/public_api.rs`, replace:

```rust
        None,
    )
    .join("\n");

```

with:

```rust
        None,
    );
    let screen = Theme::dark(false).paint_lines(&lines);

```

In `tests/public_api.rs`, replace:

```rust
    assert_eq!(plain.paint(Tone::Success, "done"), "done");
```

with:

```rust
    let line = plain.line(Tone::Success, "done");
    assert_eq!(plain.paint_line(&line), "done");
```

In `tests/public_api.rs`, replace:

```rust
        &calendar,
        app::domain::today::DayRule::discrete(6.0, 19.5),
        AFTERNOON,
    );
    let screen = render::now::lines(
        &view,
        &dataset,
        &calendar,
        plain,
```

with:

```rust
        &calendar,
        app::domain::today::DayRule::discrete(6.0, 19.5),
        AFTERNOON,
    );
    let lines = render::now::lines(
        &view,
        &dataset,
        &calendar,
        plain,
```

In `tests/public_api.rs`, replace:

```rust
        None,
    )
    .join("\n");
    assert!(!screen.contains('\u{1b}'), "{screen}");
```

with:

```rust
        None,
    );
    let screen = plain.paint_lines(&lines);
    assert!(!screen.contains('\u{1b}'), "{screen}");
```

In `tests/public_api.rs`, replace:

```rust
    let painted = render::summary::lines(
```

with:

```rust
    let lines = render::summary::lines(
```

In `tests/public_api.rs`, replace:

```rust
        AFTERNOON,
    )
    .join("\n");
```

with:

```rust
        AFTERNOON,
    );
    let painted = Theme::dark(true).paint_lines(&lines);
```

In `tests/support/prompt_driver.rs`, replace:

```rust
                                app::render::note("DIAPER_ACCEPTED_ONCE");
```

with:

```rust
                                app::render::note_text("DIAPER_ACCEPTED_ONCE");
```

In `tests/volume_units.rs`, replace:

```rust
        let lines =
            render::log::lines(&entries, &Calendar::utc(), Theme::dark(false), 40, NOW).join("\n");
```

with:

```rust
        let theme = Theme::dark(false);
        let lines = render::log::lines(&entries, &Calendar::utc(), theme, 40, NOW);
        let lines = theme.paint_lines(&lines);
```

- [ ] **Step 7: Run the tests**

Run: `cargo test --tests`

Expected: PASS, 1,450 tests.

- [ ] **Step 8: Commit**

```sh
git add src tests
git commit -m "refactor: print styled lines and never read escape codes"
```

### Task 2: A command's session

**Files:**

- Create: `src/commands/prepared/session.rs`
- Change: `src/commands/prepared/mod.rs`, `src/prompt/flow/form.rs`,
  `src/prompt/flow/mod.rs`, `src/tui/input.rs`, `src/tui/job.rs`,
  `src/tui/mod.rs`
- Delete: `src/commands/prepared/forms.rs`, `src/tui/forms.rs`
- Test: `src/commands/prepared/tests/*.rs`, `tests/form_journeys.rs`,
  `tests/form_lifecycle.rs`, `tests/support/prompt_driver.rs`

- [ ] **Step 1: Write the failing tests**

In `tests/form_lifecycle.rs`, replace:

```rust
    commands::prepared::{CommandProgress, PreparedCommand},
    interactive::catalog::CommandPath,
    prompt::{
        flow::{
            Answer, BoxedControl, FormContext, FormModel, FormOutcome, FormValue, Page, ViewId,
        },
```

with:

```rust
    commands::prepared::{
        CommandProgress, PreparedCommand,
        session::{self, CommandSession, SessionOutcome, SessionPhase, create_session},
    },
    interactive::catalog::CommandPath,
    prompt::{
        flow::{Answer, BoxedControl, FormContext, FormModel, FormValue, Page, ViewId},
```

In `tests/form_lifecycle.rs`, delete:

```rust
    tui::forms::{Forms, Phase},
```

In `tests/form_lifecycle.rs`, replace:

```rust
fn form(calls: Arc<AtomicUsize>) -> Forms {
```

with:

```rust
fn note(calls: Arc<AtomicUsize>) -> CommandSession {
```

In `tests/form_lifecycle.rs`, replace:

```rust
    Forms::create_forms(path("note"), prepared)
}
fn press(form: &mut Forms, code: KeyCode) -> FormOutcome<()> {
    form.apply(&Input::Key(code.into()), 1000.0)
}
fn paste(form: &mut Forms, text: &str) {
    let _ = form.apply(&Input::Pasted(text.into()), 1000.0);
}
fn shown(form: &mut Forms) -> String {
    let lines = form.draw(1000.0, Size::new(80, 24), Theme::dark(false));
```

with:

```rust
    create_session(path("note"), prepared, 1000.0)
}
fn press(session: &mut CommandSession, code: KeyCode) -> SessionOutcome {
    session::apply(session, &Input::Key(code.into()), 1000.0)
}
fn paste(session: &mut CommandSession, text: &str) {
    let _ = session::apply(session, &Input::Pasted(text.into()), 1000.0);
}
fn shown(session: &mut CommandSession) -> String {
    let lines = session::draw(session, 1000.0, Size::new(80, 24), Theme::dark(false));
```

In `tests/form_lifecycle.rs`, replace:

```rust
    let mut form = form(calls.clone());
    assert_eq!(press(&mut form, KeyCode::Left), FormOutcome::Suspended);
    assert_eq!(form.phase(), Phase::Suspended);
    assert!(form.take_execution().is_none());
```

with:

```rust
    let mut session = note(calls.clone());
    assert_eq!(
        press(&mut session, KeyCode::Left),
        SessionOutcome::Suspended
    );
    assert_eq!(session.phase(), SessionPhase::Suspended);
    assert!(session.take_work().is_none());
```

In `tests/form_lifecycle.rs`, replace:

```rust
    let mut form = form(Arc::new(AtomicUsize::new(0)));
    paste(&mut form, "unfinished note");
    let _ = press(&mut form, KeyCode::Left);
    assert!(form.resume(&path("note")));
    assert_eq!(form.phase(), Phase::Collecting);
    assert!(shown(&mut form).contains("unfinished note"));
```

with:

```rust
    let mut session = note(Arc::new(AtomicUsize::new(0)));
    paste(&mut session, "unfinished note");
    let _ = press(&mut session, KeyCode::Left);
    assert!(session.resume(&path("note")));
    assert_eq!(session.phase(), SessionPhase::Collecting);
    assert!(shown(&mut session).contains("unfinished note"));
```

In `tests/form_lifecycle.rs`, replace:

```rust
    let mut form = form(Arc::new(AtomicUsize::new(0)));
    let _ = press(&mut form, KeyCode::Left);
    assert!(!form.resume(&path("diaper")));
    assert!(!form.resume(&path("note")));
    assert!(shown(&mut form).is_empty());
```

with:

```rust
    let mut session = note(Arc::new(AtomicUsize::new(0)));
    let _ = press(&mut session, KeyCode::Left);
    assert!(!session.resume(&path("diaper")));
    assert!(!session.resume(&path("note")));
    assert!(shown(&mut session).is_empty());
```

In `tests/form_lifecycle.rs`, replace:

```rust
    let mut form = form(calls.clone());
    assert_eq!(press(&mut form, KeyCode::Enter), FormOutcome::Completed(()));
    let execution = form.take_execution().unwrap();
    for code in [KeyCode::Enter, KeyCode::Left, KeyCode::Enter] {
        let _ = press(&mut form, code);
    }
    assert!(form.take_execution().is_none());
    form.complete(execution.await.unwrap());
    assert!(form.take_execution().is_none());
```

with:

```rust
    let mut session = note(calls.clone());
    assert_eq!(press(&mut session, KeyCode::Enter), SessionOutcome::Ready);
    let execution = session.take_work().unwrap();
    for code in [KeyCode::Enter, KeyCode::Left, KeyCode::Enter] {
        let _ = press(&mut session, code);
    }
    assert!(session.take_work().is_none());
    execution.await.unwrap();
```

In `tests/form_lifecycle.rs`, replace:

```rust
    let mut form = Forms::create_forms(path("note"), prepared);
    let _ = press(&mut form, KeyCode::Enter);
    let execution = tokio::spawn(form.take_execution().unwrap());
    let _ = press(&mut form, KeyCode::Esc);
    assert_eq!(form.phase(), Phase::Executing);
    assert!(!execution.is_finished());
    release.send(()).unwrap();
    form.complete(execution.await.unwrap().unwrap());
    assert_eq!(form.phase(), Phase::Result);
    assert!(form.go_home());
}

struct Complete;
```

with:

```rust
    let mut session = create_session(path("note"), prepared, 1000.0);
    let _ = press(&mut session, KeyCode::Enter);
    let execution = tokio::spawn(session.take_work().unwrap());
    assert_eq!(press(&mut session, KeyCode::Esc), SessionOutcome::WentHome);
    assert_eq!(session.phase(), SessionPhase::Working);
    assert!(!execution.is_finished());
    release.send(()).unwrap();
    assert!(execution.await.unwrap().is_ok());
    assert!(session.should_go_home());
}

/// A command that asks nothing: all it needs is there, or it cannot start.
struct Complete {
    missing: Option<&'static str>,
}
```

In `tests/form_lifecycle.rs`, replace:

```rust
    fn output(&self, _: &FormContext) -> Result<(), String> {
        Ok(())
    }
```

with:

```rust
    fn output(&self, _: &FormContext) -> Result<(), String> {
        self.missing.map_or(Ok(()), |reason| Err(reason.into()))
    }
}
fn cancel(missing: Option<&'static str>) -> anyhow::Result<PreparedCommand> {
    PreparedCommand::create_prepared(Complete { missing }, 1000.0, |()| async {
        Ok(CommandProgress::Finished { home: true })
    })
```

In `tests/form_lifecycle.rs`, replace:

```rust
    let prepared = PreparedCommand::create_prepared(Complete, 1000.0, |()| async {
        Ok(CommandProgress::Finished { home: true })
    })
    .unwrap();
    let mut form = Forms::create_forms(path("cancel"), prepared);
    let execution = form.take_execution().expect("no unanswered fields");
    assert!(form.take_execution().is_none());
    form.complete(execution.await.unwrap());
    assert!(form.go_home());
```

with:

```rust
    let mut session = create_session(path("cancel"), cancel(None).unwrap(), 1000.0);
    assert_eq!(session.phase(), SessionPhase::Ready);
    let execution = session.take_work().expect("no unanswered fields");
    assert!(session.take_work().is_none());
    let progress = execution.await.unwrap();
    assert!(matches!(progress, CommandProgress::Finished { home: true }));
}
#[test]
fn a_command_without_a_question_says_at_once_why_it_cannot_start() {
    let error = cancel(Some("no sleep is running")).err().expect("a reason");
    assert_eq!(error.to_string(), "no sleep is running");
```

In `tests/form_lifecycle.rs`, replace:

```rust
    let mut form = form(Arc::new(AtomicUsize::new(0)));
    paste(&mut form, "unfinished note");
    let _ = press(&mut form, KeyCode::Left);
    let mut suspended = Some(form);
```

with:

```rust
    let mut session = note(Arc::new(AtomicUsize::new(0)));
    paste(&mut session, "unfinished note");
    let _ = press(&mut session, KeyCode::Left);
    let mut suspended = Some(session);
```

In `tests/form_lifecycle.rs`, replace:

```rust
        let mut form = form(Arc::new(AtomicUsize::new(0)));
        let _ = press(&mut form, KeyCode::Left);
        let mut suspended = Some(form);
```

with:

```rust
        let mut session = note(Arc::new(AtomicUsize::new(0)));
        let _ = press(&mut session, KeyCode::Left);
        let mut suspended = Some(session);
```

In `tests/form_journeys.rs`, replace:

```rust
        prepared::{CommandProgress, PreparedCommand},
```

with:

```rust
        prepared::{CommandProgress, PreparedCommand, session::create_session},
```

In `tests/form_journeys.rs`, replace:

```rust
    tui::{
        forms::Forms,
        job::{Job, Landing},
    },
```

with:

```rust
    tui::job::{Job, Landing},
```

In `tests/form_journeys.rs`, replace:

```rust
        Forms::create_forms(CommandPath(vec!["diaper".into()]), prepared),
```

with:

```rust
        create_session(CommandPath(vec!["diaper".into()]), prepared, 10000.0),
```

In `src/tui/job.rs`, replace:

```rust
        Job::resume(Forms::create_forms(path, prepared), THEME)
```

with:

```rust
        Job::resume(session::create_session(path, prepared, 0.0), THEME)
```

In `src/commands/prepared/tests/support.rs`, replace:

```rust
    commands::prepared::{Execution, PreparedCommand},
    interactive::catalog::CommandPath,
    prompt::{
        flow::FormOutcome,
        host::{self, Input, Reply, Request},
    },
    session::Context,
    theme::Theme,
    tui::forms::{Forms, Phase},
```

with:

```rust
    commands::prepared::{
        Execution, PreparedCommand,
        session::{self, CommandSession, SessionOutcome, SessionPhase},
    },
    interactive::catalog::CommandPath,
    prompt::host::{self, Input, Reply, Request},
    session::Context,
    theme::Theme,
```

In `src/commands/prepared/tests/support.rs`, replace:

```rust
    forms: Forms,
```

with:

```rust
    session: CommandSession,
```

In `src/commands/prepared/tests/support.rs`, replace:

```rust
            forms: Forms::create_forms(CommandPath(Vec::new()), command),
```

with:

```rust
            session: session::create_session(CommandPath(Vec::new()), command, 10000.0),
```

In `src/commands/prepared/tests/support.rs`, replace:

```rust
    pub fn press(&mut self, code: KeyCode) -> FormOutcome<()> {
        if self.forms.phase() == Phase::Suspended {
            assert!(self.forms.resume(&CommandPath(Vec::new())));
        }
        self.forms.apply(&Input::Key(code.into()), self.now)
```

with:

```rust
    pub fn press(&mut self, code: KeyCode) -> SessionOutcome {
        if self.session.phase() == SessionPhase::Suspended {
            assert!(self.session.resume(&CommandPath(Vec::new())));
        }
        session::apply(&mut self.session, &Input::Key(code.into()), self.now)
```

In `src/commands/prepared/tests/support.rs`, replace:

```rust
        let _ = self.forms.apply(&Input::Pasted(text.into()), self.now);
```

with:

```rust
        let _ = session::apply(&mut self.session, &Input::Pasted(text.into()), self.now);
```

In `src/commands/prepared/tests/support.rs`, replace:

```rust
        let lines = self.forms.draw(self.now, size, Theme::dark(false));
```

with:

```rust
        let lines = session::draw(&mut self.session, self.now, size, Theme::dark(false));
```

In `src/commands/prepared/tests/support.rs`, replace:

```rust
        self.forms.phase() == Phase::Ready
```

with:

```rust
        self.session.phase() == SessionPhase::Ready
```

In `src/commands/prepared/tests/support.rs`, replace:

```rust
        self.forms.take_execution().expect("every answer is there")
```

with:

```rust
        self.session.take_work().expect("every answer is there")
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
    commands::prepared::{CommandProgress, PreparedCommand},
```

with:

```rust
    commands::prepared::{CommandProgress, PreparedCommand, session::create_session},
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
    tui::{
        forms::Forms,
        job::{Job, Landing},
    },
```

with:

```rust
    tui::job::{Job, Landing},
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
        Forms::create_forms(CommandPath(vec!["note".into()]), prepared),
```

with:

```rust
        create_session(CommandPath(vec!["note".into()]), prepared, 1000.0),
```

In `src/commands/prepared/tests/diaper.rs`, replace:

```rust
use crate::{
    commands::{diaper, diaper_form::DiaperInput},
    prompt::flow::FormOutcome,
};
```

with:

```rust
use crate::commands::{diaper, diaper_form::DiaperInput, prepared::session::SessionOutcome};
```

In `src/commands/prepared/tests/diaper.rs`, replace:

```rust
            form.press_times(KeyCode::Enter, 6);
            assert_eq!(form.press(KeyCode::Enter), FormOutcome::Completed(()));
```

with:

```rust
            form.press_times(KeyCode::Enter, 6);
            assert_eq!(form.press(KeyCode::Enter), SessionOutcome::Ready);
```

In `src/commands/prepared/tests/diaper.rs`, replace:

```rust
                    FormOutcome::Suspended | FormOutcome::WentHome
```

with:

```rust
                    SessionOutcome::Suspended | SessionOutcome::WentHome
```

In `src/commands/prepared/tests/diaper.rs`, replace:

```rust
            form.press_times(KeyCode::Enter, 3);
            assert_eq!(form.press(KeyCode::Enter), FormOutcome::Completed(()));
```

with:

```rust
            form.press_times(KeyCode::Enter, 3);
            assert_eq!(form.press(KeyCode::Enter), SessionOutcome::Ready);
```

In `src/commands/prepared/tests/entries.rs`, replace:

```rust
        },
```

with:

```rust
        },
        prepared::session::SessionOutcome,
```

In `src/commands/prepared/tests/entries.rs`, delete:

```rust
    prompt::flow::FormOutcome,
```

In `src/commands/prepared/tests/entries.rs`, replace:

```rust
            let _ = form.press(KeyCode::Char('1'));
            assert_eq!(form.press(KeyCode::Enter), FormOutcome::Completed(()));
```

with:

```rust
            let _ = form.press(KeyCode::Char('1'));
            assert_eq!(form.press(KeyCode::Enter), SessionOutcome::Ready);
```

In `src/commands/prepared/tests/entries.rs`, replace:

```rust
            let _ = form.press(KeyCode::Down);
            assert_eq!(form.press(KeyCode::Enter), FormOutcome::Completed(()));
```

with:

```rust
            let _ = form.press(KeyCode::Down);
            assert_eq!(form.press(KeyCode::Enter), SessionOutcome::Ready);
```

In `src/commands/prepared/tests/feed.rs`, replace:

```rust
    commands::feed::prepare::prepare_with_client,
    prompt::flow::FormOutcome,
```

with:

```rust
    commands::{feed::prepare::prepare_with_client, prepared::session::SessionOutcome},
```

In `src/commands/prepared/tests/feed.rs`, replace:

```rust
        assert_eq!(form.press(KeyCode::Enter),FormOutcome::Completed(()));
```

with:

```rust
        assert_eq!(form.press(KeyCode::Enter),SessionOutcome::Ready);
```

In `src/commands/prepared/tests/feed.rs`, replace:

```rust
                assert_eq!(form.press(KeyCode::Enter),FormOutcome::Completed(()));
            } else {
                let _ = form.press(KeyCode::Left); // hours
                assert_eq!(form.press(KeyCode::Left),FormOutcome::Suspended);
                assert_eq!(form.press(KeyCode::Enter),FormOutcome::Completed(()));
```

with:

```rust
                assert_eq!(form.press(KeyCode::Enter),SessionOutcome::Ready);
            } else {
                let _ = form.press(KeyCode::Left); // hours
                assert_eq!(form.press(KeyCode::Left),SessionOutcome::Suspended);
                assert_eq!(form.press(KeyCode::Enter),SessionOutcome::Ready);
```

In `src/commands/prepared/tests/measurements.rs`, replace:

```rust
    commands::{feed::prepare, growth, growth_form::GrowthInput},
    prompt::flow::FormOutcome,
```

with:

```rust
    commands::{
        feed::prepare, growth, growth_form::GrowthInput, prepared::session::SessionOutcome,
    },
```

In `src/commands/prepared/tests/measurements.rs`, replace:

```rust
            let _ = form.press(KeyCode::Enter);
            assert_eq!(form.press(KeyCode::Enter), FormOutcome::Completed(()));
            assert_eq!(stub.requests().await.len(), 1);
```

with:

```rust
            let _ = form.press(KeyCode::Enter);
            assert_eq!(form.press(KeyCode::Enter), SessionOutcome::Ready);
            assert_eq!(stub.requests().await.len(), 1);
```

In `src/commands/prepared/tests/measurements.rs`, replace:

```rust
            let _ = form.press(KeyCode::Enter);
            assert_eq!(form.press(KeyCode::Enter), FormOutcome::Completed(()));
            assert!(stub.requests().await.is_empty());
```

with:

```rust
            let _ = form.press(KeyCode::Enter);
            assert_eq!(form.press(KeyCode::Enter), SessionOutcome::Ready);
            assert!(stub.requests().await.is_empty());
```

In `src/commands/prepared/tests/pump.rs`, replace:

```rust
    commands::pump::prepare::prepare_with_client,
    prompt::flow::FormOutcome,
```

with:

```rust
    commands::{prepared::session::SessionOutcome, pump::prepare::prepare_with_client},
```

In `src/commands/prepared/tests/pump.rs`, replace:

```rust
            assert_eq!(form.press(KeyCode::Enter), FormOutcome::Completed(()));
```

with:

```rust
            assert_eq!(form.press(KeyCode::Enter), SessionOutcome::Ready);
```

In `src/commands/prepared/tests/pump.rs`, replace:

```rust
        assert_eq!(form.press(KeyCode::Enter),FormOutcome::Completed(()));
```

with:

```rust
        assert_eq!(form.press(KeyCode::Enter),SessionOutcome::Ready);
```

In `src/commands/prepared/tests/pump.rs`, replace:

```rust
                        assert_eq!(form.press(KeyCode::Enter), FormOutcome::Completed(()));
```

with:

```rust
                        assert_eq!(form.press(KeyCode::Enter), SessionOutcome::Ready);
```

In `src/commands/prepared/tests/resume.rs`, replace:

```rust
    commands::edit::{
        prepare,
        retained::{EditForm, EditTarget},
```

with:

```rust
    commands::{
        edit::{
            prepare,
            retained::{EditForm, EditTarget},
        },
        prepared::session::SessionOutcome,
```

In `src/commands/prepared/tests/resume.rs`, delete:

```rust
    prompt::flow::FormOutcome,
```

In `src/commands/prepared/tests/resume.rs`, replace:

```rust
                    assert_eq!(form.press(KeyCode::Enter), FormOutcome::Completed(()));
```

with:

```rust
                    assert_eq!(form.press(KeyCode::Enter), SessionOutcome::Ready);
```

In `src/commands/prepared/tests/setup.rs`, replace:

```rust
use crate::{
    commands::prepared::{self, CommandProgress},
    prompt::flow::FormOutcome,
};
```

with:

```rust
use crate::commands::prepared::{self, CommandProgress, session::SessionOutcome};
```

In `src/commands/prepared/tests/setup.rs`, replace:

```rust
    assert_eq!(command.press(KeyCode::Esc), FormOutcome::WentHome);
```

with:

```rust
    assert_eq!(command.press(KeyCode::Esc), SessionOutcome::WentHome);
```

In `src/commands/prepared/tests/setup.rs`, replace:

```rust
    let _ = command.press(KeyCode::Enter);
    assert_eq!(command.press(KeyCode::Enter), FormOutcome::Completed(()));
    assert!(!config_path.exists());
```

with:

```rust
    let _ = command.press(KeyCode::Enter);
    assert_eq!(command.press(KeyCode::Enter), SessionOutcome::Ready);
    assert!(!config_path.exists());
```

In `src/commands/prepared/tests/setup.rs`, replace:

```rust
    command.paste("test-secret");
    let _ = command.press(KeyCode::Enter);
    assert_eq!(command.press(KeyCode::Enter), FormOutcome::Completed(()));
    assert_eq!(authentications.load(Ordering::SeqCst), 0);
```

with:

```rust
    command.paste("test-secret");
    let _ = command.press(KeyCode::Enter);
    assert_eq!(command.press(KeyCode::Enter), SessionOutcome::Ready);
    assert_eq!(authentications.load(Ordering::SeqCst), 0);
```

In `src/commands/prepared/tests/setup.rs`, replace:

```rust
    assert_eq!(command.press(KeyCode::Left), FormOutcome::Suspended);
```

with:

```rust
    assert_eq!(command.press(KeyCode::Left), SessionOutcome::Suspended);
```

In `src/commands/prepared/tests/setup.rs`, replace:

```rust
    let _ = command.press(KeyCode::Enter);
    let _ = command.press(KeyCode::Enter);
    assert_eq!(command.press(KeyCode::Enter), FormOutcome::Completed(()));
    assert_eq!(authentications.load(Ordering::SeqCst), 0);
```

with:

```rust
    let _ = command.press(KeyCode::Enter);
    let _ = command.press(KeyCode::Enter);
    assert_eq!(command.press(KeyCode::Enter), SessionOutcome::Ready);
    assert_eq!(authentications.load(Ordering::SeqCst), 0);
```

In `src/commands/prepared/tests/setup.rs`, replace:

```rust
    let _ = command.press(KeyCode::Char('2'));
    assert_eq!(command.press(KeyCode::Enter), FormOutcome::Completed(()));
```

with:

```rust
    let _ = command.press(KeyCode::Char('2'));
    assert_eq!(command.press(KeyCode::Enter), SessionOutcome::Ready);
```

In `src/commands/prepared/tests/sleep.rs`, replace:

```rust
    commands::sleep::prepare,
```

with:

```rust
    commands::{prepared::session::create_session, sleep::prepare},
```

In `src/commands/prepared/tests/sleep.rs`, replace:

```rust
    tui::{forms::Forms, job::Job},
```

with:

```rust
    tui::job::Job,
```

In `src/commands/prepared/tests/sleep.rs`, replace:

```rust
            Forms::create_forms(CommandPath(vec!["sleep".into(), "manual".into()]), prepared),
```

with:

```rust
            create_session(
                CommandPath(vec!["sleep".into(), "manual".into()]),
                prepared,
                2000.0,
            ),
```

- [ ] **Step 2: Run them**

Run: `cargo test --test form_lifecycle`

Expected: FAIL. It does not compile: `could not find 'session' in 'prepared'`.

- [ ] **Step 3: Write the session**

Create `src/commands/prepared/session.rs`:

```rust
//! A command from its first question to the end of its work.
//!
//! What a session is, when its work may be taken and that this happens once,
//! is the toolkit's [`FormSession`]. Here it gets this tool's keys, clock and
//! look, the same ones as a form that is asked outside the shell.
use avandar_tui_kit::widgets::input::FormSession;
pub use avandar_tui_kit::widgets::input::{SessionOutcome, SessionPhase};
use ratatui::{layout::Size, text::Line};

use super::{Execution, PreparedCommand};
use crate::{
    interactive::catalog::CommandPath,
    prompt::{
        flow::{self, FormContext},
        host::Input,
    },
    theme::Theme,
};

/// A command of the menu while it is filled in and run.
pub type CommandSession = FormSession<CommandPath, FormContext, Execution>;

/// Asks the first question of a command, or goes past one that asks nothing.
#[must_use]
pub fn create_session(path: CommandPath, command: PreparedCommand, now: f64) -> CommandSession {
    FormSession::new(path, command.open(), &FormContext { now })
}

/// Gives a session one key or one paste.
pub fn apply(session: &mut CommandSession, input: &Input, now: f64) -> SessionOutcome {
    let context = FormContext { now };
    match input {
        Input::Key(key) if !flow::is_for_form(key) => SessionOutcome::Ignored,
        Input::Key(key) => session.handle_key(key, &context),
        Input::Pasted(text) => session.handle_paste(text, &context),
    }
}

/// The question as it is now, without blank lines below it.
#[must_use]
pub fn draw(
    session: &mut CommandSession,
    now: f64,
    size: Size,
    theme: Theme,
) -> Vec<Line<'static>> {
    session.refresh(&FormContext { now });
    session.record_size(size);
    flow::trim(session.to_lines(size, &flow::form_theme(theme)))
}
```

In `src/commands/prepared/mod.rs`, replace:

```rust
mod forms;
mod gates;
mod utilities;
use forms::FormWithWork;
pub use forms::OpenForm;
pub use gates::{prepare, startup};

use crate::prompt::flow::{self, Questions};
use anyhow::Result;
```

with:

```rust
mod gates;
pub mod session;
mod utilities;
pub use gates::{prepare, startup};

use crate::prompt::flow::{self, FormContext, Questions};
use anyhow::Result;
use avandar_tui_kit::widgets::input::PreparedForm;
```

In `src/commands/prepared/mod.rs`, replace:

```rust

/// A command with what it still has to ask, ready to be shown.
```

with:

```rust

/// A form with the work that its answers start.
pub type CommandForm = PreparedForm<FormContext, Execution>;

/// A command with what it still has to ask, ready to be shown.
```

In `src/commands/prepared/mod.rs`, replace:

```rust
pub struct PreparedCommand(Start);

enum Start {
    /// Everything was given. The work can begin.
    Work(Execution),
    /// Opens the form.
    Form(Box<dyn FnOnce() -> Box<dyn OpenForm> + Send>),
}

/// A command on the thread that draws it.
pub enum OpenCommand {
    /// Everything was given. The work can begin.
    Work(Execution),
    /// The form asks for the rest.
    Form(Box<dyn OpenForm>),
}
```

with:

```rust
pub struct PreparedCommand(Box<dyn FnOnce() -> CommandForm + Send>);
```

In `src/commands/prepared/mod.rs`, replace:

```rust
        let execute = move |output| -> Execution { Box::pin(execute(output)) };
        if model.route().is_empty() {
            let output = flow::answer_of(&model, now)?;
            return Ok(Self(Start::Work(execute(output))));
        }
        Ok(Self(Start::Form(Box::new(move || {
            Box::new(FormWithWork {
                form: flow::open(model, now),
                output: None,
                execute,
            })
        }))))
    }

    /// Opens the form, if there is one.
    #[must_use]
    pub fn open(self) -> OpenCommand {
        match self.0 {
            Start::Work(work) => OpenCommand::Work(work),
            Start::Form(open) => OpenCommand::Form(open()),
        }
```

with:

```rust
        if model.route().is_empty() {
            // Nobody is asked, so what is missing is said here, in full.
            flow::answer_of(&model, now)?;
        }
        let execute = move |output| -> Execution { Box::pin(execute(output)) };
        let open = move || PreparedForm::new(flow::open(model, now), execute);
        Ok(Self(Box::new(open)))
    }

    /// The form, on the thread that draws it.
    #[must_use]
    pub fn open(self) -> CommandForm {
        (self.0)()
```

In `src/prompt/flow/form.rs`, replace:

```rust
const fn is_for_form(key: &KeyEvent) -> bool {
```

with:

```rust
pub const fn is_for_form(key: &KeyEvent) -> bool {
```

In `src/prompt/flow/form.rs`, replace:

```rust
const fn form_theme(theme: Theme) -> SharedTheme {
```

with:

```rust
pub const fn form_theme(theme: Theme) -> SharedTheme {
```

In `src/prompt/flow/form.rs`, replace:

```rust
fn trim(mut lines: Vec<Line<'static>>) -> Vec<Line<'static>> {
```

with:

```rust
/// The lines without the blank ones at the end.
pub fn trim(mut lines: Vec<Line<'static>>) -> Vec<Line<'static>> {
```

In `src/prompt/flow/mod.rs`, replace:

```rust
pub(crate) use form::answer_of;
pub use form::{FormContext, Questions, apply, draw, in_words, keep, open, to_control};
```

with:

```rust
pub use form::{FormContext, Questions, apply, draw, in_words, keep, open, to_control};
pub(crate) use form::{answer_of, form_theme, is_for_form, trim};
```

- [ ] **Step 4: Run the shell on it**

In `src/tui/job.rs`, replace:

```rust
    widgets::command::is_press,
```

with:

```rust
    widgets::{
        command::is_press,
        input::{SessionPhase, WorkResult},
    },
```

In `src/tui/job.rs`, replace:

```rust
use super::forms::{Forms, Phase};
use work::Outcome;

use crate::commands::prepared::CommandProgress;
use crate::interactive::catalog::CommandPath;
use crate::interactive::session::SessionOptions;
```

with:

```rust
use work::Outcome;

use crate::commands::prepared::{
    CommandProgress, PreparedCommand,
    session::{self, CommandSession},
};
use crate::interactive::catalog::CommandPath;
use crate::interactive::session::SessionOptions;
use crate::prompt::flow::FormContext;
```

In `src/tui/job.rs`, replace:

```rust
    forms: Option<Forms>,
```

with:

```rust
    /// The questions of the command, and that its work is done once.
    session: Option<CommandSession>,
```

In `src/tui/job.rs`, replace:

```rust
            forms: None,
```

with:

```rust
            session: None,
```

In `src/tui/job.rs`, replace:

```rust
    pub fn resume(forms: Forms, theme: Theme) -> Self {
        let path = forms.path().clone();
        let title = crate::render::output::words(&path.0.join(" "));
        let mut job = Self::create_job(title, path, theme, host::install(), AsyncTask::new());
        job.forms = Some(forms);
```

with:

```rust
    pub fn resume(session: CommandSession, theme: Theme) -> Self {
        let path = session.key().clone();
        let title = crate::render::output::words(&path.0.join(" "));
        let mut job = Self::create_job(title, path, theme, host::install(), AsyncTask::new());
        job.session = Some(session);
```

In `src/tui/job.rs`, replace:

```rust
            TaskStatus::Finished(outcome) => self.accept_outcome(outcome),
            TaskStatus::Failed(_) => self.accept_outcome(Outcome::Finished(Landing::Failed)),
```

with:

```rust
            TaskStatus::Finished(outcome) => self.accept_outcome(outcome, now),
            TaskStatus::Failed(_) => self.accept_outcome(Outcome::Finished(Landing::Failed), now),
```

In `src/tui/job.rs`, replace:

```rust
    fn accept_outcome(&mut self, outcome: Outcome) {
        match outcome {
            Outcome::Continue(_) if self.num_escapes > 0 && self.forms.is_none() => {
```

with:

```rust
    fn accept_outcome(&mut self, outcome: Outcome, now: f64) {
        match outcome {
            Outcome::Continue(command) => self.go_on(*command, now),
            Outcome::Finished(landing) => {
                let ends_at_home = self.num_escapes > 0
                    || self
                        .session
                        .as_ref()
                        .is_some_and(CommandSession::should_go_home);
                self.landing = Some(if ends_at_home { Landing::Home } else { landing });
            }
        }
    }

    /// Asks what a command has to know, unless Home was asked for meanwhile.
    fn go_on(&mut self, command: PreparedCommand, now: f64) {
        match self.session.as_mut() {
            None if self.num_escapes > 0 => {
```

In `src/tui/job.rs`, replace:

```rust
            Outcome::Continue(_) if self.forms.as_ref().is_some_and(Forms::go_home) => {
```

with:

```rust
            None => {
                self.session = Some(session::create_session(self.path.clone(), command, now));
            }
            Some(session) if session.should_go_home() => {
```

In `src/tui/job.rs`, replace:

```rust
            Outcome::Continue(prepared) => {
                if let Some(forms) = self.forms.as_mut() {
                    forms.complete(CommandProgress::Continue(prepared));
                } else {
                    self.forms = Some(Forms::create_forms(self.path.clone(), *prepared));
                }
            }
            Outcome::Finished(landing) => {
                let home_requested =
                    self.num_escapes > 0 || self.forms.as_ref().is_some_and(Forms::go_home);
                self.landing = Some(if home_requested {
                    Landing::Home
                } else {
                    landing
                });
```

with:

```rust
            Some(session) => {
                session.finish(WorkResult::AskAgain(command.open()), &FormContext { now });
```

In `src/tui/job.rs`, replace:

```rust
        let Some(forms) = self.forms.as_mut() else {
            return;
        };
        if !matches!(forms.phase(), Phase::Collecting | Phase::Ready) {
            return;
        }
        let (width, height) = host::size();
        let theme = self.theme;
        let draw = |forms: &mut Forms| forms.draw(now, Size::new(width, height), theme);
        if forms.phase() == Phase::Collecting {
            self.exchange.show(draw(forms));
            if let Some(input) = self.exchange.take() {
                let is_escape = asks_for_home(&input);
                let _ = forms.apply(&input, now);
                if is_escape && forms.phase() == Phase::Collecting {
```

with:

```rust
        let Some(session) = self.session.as_mut() else {
            return;
        };
        let (width, height) = host::size();
        let theme = self.theme;
        let draw = |session: &mut CommandSession| {
            session::draw(session, now, Size::new(width, height), theme)
        };
        if session.phase() == SessionPhase::Collecting {
            self.exchange.show(draw(session));
            if let Some(input) = self.exchange.take() {
                let _ = session::apply(session, &input, now);
                if asks_for_home(&input) && session.phase() == SessionPhase::Collecting {
```

In `src/tui/job.rs`, replace:

```rust
        if let Some(execution) = forms.take_execution() {
            self.exchange = InputQueue::new();
            self.task = run(work::execute(execution, self.theme));
        } else if forms.phase() == Phase::Collecting {
            self.exchange.show(draw(forms));
```

with:

```rust
        if let Some(execution) = session.take_work() {
            self.exchange = InputQueue::new();
            self.task = run(work::execute(execution, self.theme));
        } else if session.phase() == SessionPhase::Collecting {
            self.exchange.show(draw(session));
```

In `src/tui/job.rs`, replace:

```rust
        if !std::mem::take(&mut self.has_given_escape) {
            return;
        }
        self.num_escapes = self.num_escapes.saturating_sub(1);
        if self.num_escapes == 0
            && let Some(forms) = self.forms.as_mut()
        {
            forms.cancel_home();
```

with:

```rust
        if std::mem::take(&mut self.has_given_escape) {
            self.num_escapes = self.num_escapes.saturating_sub(1);
```

In `src/tui/job.rs`, replace:

```rust
        self.num_escapes += usize::from(asks_for_home(&input));
        if let Some(forms) = self.forms.as_mut()
            && forms.phase() == Phase::Executing
        {
            let _ = forms.apply(&input, now);
            if self.reply.is_none() {
                return;
            }
        }
```

with:

```rust
        if self.reply.is_none()
            && let Some(session) = self.session.as_mut()
            && session.phase() == SessionPhase::Working
        {
            // Nobody asks, and the work does not stop. It can only end at Home.
            let _ = session::apply(session, &input, now);
            return;
        }
        self.num_escapes += usize::from(asks_for_home(&input));
```

In `src/tui/job.rs`, replace:

```rust
            || self
                .forms
                .as_ref()
                .is_some_and(|forms| matches!(forms.phase(), Phase::Suspended | Phase::Result))
```

with:

```rust
            || self.session.as_ref().is_some_and(|session| {
                matches!(
                    session.phase(),
                    SessionPhase::Suspended | SessionPhase::Finished
                )
            })
```

In `src/tui/job.rs`, replace:

```rust
    pub fn finish(self) -> (Landing, Option<Forms>) {
```

with:

```rust
    pub fn finish(self) -> (Landing, Option<CommandSession>) {
```

In `src/tui/job.rs`, replace:

```rust
        match self.forms {
            Some(forms) if forms.phase() == Phase::Suspended => (Landing::Stay, Some(forms)),
            Some(forms) if forms.go_home() => (Landing::Home, None),
```

with:

```rust
        match self.session {
            Some(session) if session.phase() == SessionPhase::Suspended => {
                (Landing::Stay, Some(session))
            }
            Some(session) if session.should_go_home() => (Landing::Home, None),
```

In `src/tui/input.rs`, replace:

```rust
use crate::prompt::host::Input;
```

with:

```rust
use crate::{commands::prepared::session::CommandSession, prompt::host::Input};
```

In `src/tui/input.rs`, replace:

```rust
    suspended: &mut Option<super::forms::Forms>,
```

with:

```rust
    suspended: &mut Option<CommandSession>,
```

In `src/tui/mod.rs`, delete:

```rust
pub mod forms;
```

In `src/tui/mod.rs`, replace:

```rust
use crate::cli::Cli;
```

with:

```rust
use crate::cli::Cli;
use crate::commands::prepared::session::CommandSession;
```

In `src/tui/mod.rs`, replace:

```rust
    let mut suspended: Option<forms::Forms> = None;
```

with:

```rust
    let mut suspended: Option<CommandSession> = None;
```

In `tests/support/prompt_driver.rs`, replace:

```rust
            prepared::{CommandProgress, PreparedCommand},
```

with:

```rust
            prepared::{
                CommandProgress, PreparedCommand,
                session::{CommandSession, create_session},
            },
```

In `tests/support/prompt_driver.rs`, replace:

```rust
        tui::{App, Intent, forms::Forms, job::Job, shell::Shell},
```

with:

```rust
        tui::{App, Intent, job::Job, shell::Shell},
```

In `tests/support/prompt_driver.rs`, replace:

```rust
        let mut draft: Option<Forms> = None;
```

with:

```rust
        let mut draft: Option<CommandSession> = None;
```

In `tests/support/prompt_driver.rs`, replace:

```rust
                    let forms = if let Some(mut saved) = draft.take() {
```

with:

```rust
                    let session = if let Some(mut saved) = draft.take() {
```

In `tests/support/prompt_driver.rs`, replace:

```rust
                        Forms::create_forms(path, prepared)
                    };
                    job = Some(Job::resume(forms, theme));
```

with:

```rust
                        create_session(path, prepared, 10000.0)
                    };
                    job = Some(Job::resume(session, theme));
```

In `tests/support/prompt_driver.rs`, replace:

```rust
        commands::{prepared::PreparedCommand, utility_form::ReadyForm},
```

with:

```rust
        commands::{
            prepared::{PreparedCommand, session::create_session},
            utility_form::ReadyForm,
        },
```

In `tests/support/prompt_driver.rs`, delete:

```rust
            forms::Forms,
```

In `tests/support/prompt_driver.rs`, replace:

```rust
        let forms = Forms::create_forms(CommandPath(vec!["diaper".into()]), command);
        let mut job = Some(Job::resume(forms, Theme::dark(false)));
```

with:

```rust
        let session = create_session(CommandPath(vec!["diaper".into()]), command, 10000.0);
        let mut job = Some(Job::resume(session, Theme::dark(false)));
```

- [ ] **Step 5: Delete the app's own**

Delete `src/commands/prepared/forms.rs`.

Delete `src/tui/forms.rs`.

- [ ] **Step 6: Run the tests**

Run: `cargo test --lib && cargo test --test form_journeys --test form_lifecycle`

Expected: PASS, 1,053 tests in all.

- [ ] **Step 7: Commit**

```sh
git add src tests
git commit -m "refactor: run a prepared command in the toolkit's session"
```

### Task 3: A result until it has been read

**Files:**

- Create: `src/tui/job/receipt.rs`
- Change: `src/interactive/operation.rs`, `src/interactive/mod.rs`,
  `src/interactive/draft.rs`, `src/interactive/options/mod.rs`,
  `src/commands/prepared/mod.rs`, `src/commands/prepared/utilities.rs`,
  `src/tui/job.rs`, `src/tui/job/work.rs`, `src/tui/mod.rs`,
  `src/tui/draw/flow.rs`
- Test: `tests/command_results.rs`, `src/tui/job/receipt.rs`,
  `src/commands/prepared/tests/*.rs`, `tests/form_viewers.rs`,
  `tests/interactive_options.rs`, `tests/support/interactive_pty.py`,
  `tests/support/prompt_driver.rs`

- [ ] **Step 1: Write a failing test of how a view ends**

A view that a setup question came before, left with its own key. Nobody cancelled
anything there:

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
        assert_eq!(job.finish().0, Landing::Home);
    });
}
```

with:

```rust
        assert_eq!(job.finish().0, Landing::Home);
    });
}

#[test]
fn a_view_that_a_question_came_before_is_left_like_any_other() {
    use crate::commands::prepared::{self, tests::support::Fixture};
    let _serial = host::one_at_a_time();
    let fixture = Fixture::create_fixture("view-after-setup");
    let mut context = fixture.context();
    let snapshot_path = context.config_path.with_extension("json");
    let snapshot = crate::dataset::Snapshot {
        version: crate::dataset::SNAPSHOT_VERSION,
        dataset: crate::domain::fixtures::dataset(),
    };
    std::fs::write(&snapshot_path, serde_json::to_string(&snapshot).unwrap()).unwrap();
    context.offline = Some(snapshot_path);
    let cli = <crate::cli::Cli as clap::Parser>::try_parse_from(["h", "summary"]);
    let command = cli.unwrap().command.unwrap();
    tokio::runtime::Runtime::new().unwrap().block_on(async {
        let prepared = prepared::prepare(context, command, 1000.0).await.unwrap();
        let mut job = job(prepared.unwrap());
        for _ in 0..3 {
            job.feed(key(KeyCode::Enter), 1000.0);
            job.collect(1000.0);
        }
        drive_until(&mut job, |job| {
            Text::from(job.visible(24))
                .to_string()
                .contains("Enter graph")
        });
        job.feed(key(KeyCode::Char('q')), 1000.0);
        drive_until(&mut job, Job::finished);
        assert_eq!(job.finish().0, Landing::Stay);
    });
}
```

- [ ] **Step 2: Run it**

Run: `cargo test --lib a_view_that_a_question`

Expected: FAIL. The view ends as `Cancelled`, and the test wants `Stay`.

- [ ] **Step 3: Write the failing tests of a result**

How a result is read:

Create `src/tui/job/receipt.rs`:

```rust
//! What a command printed, on the screen until it has been read.
//!
//! The lines, how they scroll and which keys leave them are the toolkit's
//! [`ResultHold`]. Here are this tool's Back letters, what each key leads to,
//! and that nothing but a view that failed is ever offered again.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::interactive::{catalog::CommandPath, session::SessionOptions};
    use crossterm::event::KeyEventKind;

    const THEME: Theme = Theme::dark(false);
    const PANEL: Size = Size::new(40, 6);

    fn numbered(num_lines: usize) -> Vec<Line<'static>> {
        let to_line = |number| Line::from(format!("line {number}"));
        (1..=num_lines).map(to_line).collect()
    }

    fn shown(receipt: &mut Receipt, panel: Size) -> Vec<String> {
        receipt.record_size(panel);
        let lines = receipt.to_lines(panel, THEME);
        lines.iter().map(ToString::to_string).collect()
    }

    fn failed_view() -> Receipt {
        let path = CommandPath(vec!["now".into()]);
        let view = CommandView::from_menu(&path, &SessionOptions::default(), THEME).unwrap();
        Receipt::with_retry(numbered(1), Landing::Stay, Box::new(view))
    }

    /// Where a key leads, if it leads away from the result at all.
    fn landing_of(receipt: &mut Receipt, key: KeyEvent) -> Option<Landing> {
        match receipt.handle_key(key) {
            ReceiptOutcome::Left(landing) => Some(landing),
            ReceiptOutcome::Stayed => None,
            ReceiptOutcome::Retried(_) => panic!("no other try"),
        }
    }

    const fn chord(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
        KeyEvent::new(code, modifiers)
    }

    #[test]
    fn a_short_result_has_its_keys_right_under_it_and_a_long_one_opens_on_its_first_line() {
        let mut short = Receipt::new(numbered(2), Landing::Stay);
        assert_eq!(shown(&mut short, PANEL), ["line 1", "line 2", "", HINT]);
        let mut long = Receipt::new(numbered(9), Landing::Stay);
        let expected = ["line 1", "line 2", "line 3", "line 4", "line 5", HINT];
        assert_eq!(shown(&mut long, PANEL), expected);
    }

    #[test]
    fn every_line_of_a_long_result_can_be_reached_at_every_size() {
        let words = "one two three four five six seven eight nine ten";
        let mut lines = vec![Line::from(words)];
        lines.extend(numbered(9));
        let mut receipt = Receipt::new(lines, Landing::Stay);
        for (code, top) in [
            (KeyCode::Down, "nine ten"),
            (KeyCode::Char('j'), "line 1"),
            (KeyCode::Char('w'), "nine ten"),
            (KeyCode::PageDown, "line 5"),
            (KeyCode::End, "line 6"),
            (KeyCode::Down, "line 6"),
            (KeyCode::Home, "one two three four five six seven eight"),
        ] {
            let _ = shown(&mut receipt, PANEL);
            assert_eq!(landing_of(&mut receipt, KeyEvent::from(code)), None);
            assert_eq!(shown(&mut receipt, PANEL)[0], top, "{code:?}");
        }
        let _ = landing_of(&mut receipt, KeyEvent::from(KeyCode::End));
        assert_eq!(shown(&mut receipt, PANEL)[3..], ["line 9", "", HINT]);
        let narrow = Size::new(12, 4);
        let _ = shown(&mut receipt, narrow);
        let _ = landing_of(&mut receipt, KeyEvent::from(KeyCode::Home));
        assert_eq!(shown(&mut receipt, narrow)[0], "one two");
        let _ = landing_of(&mut receipt, KeyEvent::from(KeyCode::End));
        let bottom = shown(&mut receipt, narrow);
        assert_eq!(bottom[..3], ["line 8", "line 9", ""], "{bottom:?}");
        assert!(bottom[3].starts_with("Enter"), "{bottom:?}");
    }

    #[test]
    fn every_key_that_leaves_a_question_leaves_a_result_when_it_is_pressed() {
        let none = KeyModifiers::NONE;
        for (key, landing) in [
            (chord(KeyCode::Enter, none), Landing::Failed),
            (chord(KeyCode::Left, none), Landing::Failed),
            (chord(KeyCode::Backspace, none), Landing::Failed),
            (chord(KeyCode::Char('h'), none), Landing::Failed),
            (
                chord(KeyCode::Char('A'), KeyModifiers::SHIFT),
                Landing::Failed,
            ),
            (
                chord(KeyCode::Char('c'), KeyModifiers::CONTROL),
                Landing::Failed,
            ),
            (chord(KeyCode::Esc, none), Landing::Home),
        ] {
            let mut receipt = Receipt::new(numbered(1), Landing::Failed);
            for kind in [KeyEventKind::Repeat, KeyEventKind::Release] {
                let other = KeyEvent { kind, ..key };
                assert_eq!(landing_of(&mut receipt, other), None, "{other:?}");
            }
            assert_eq!(landing_of(&mut receipt, key), Some(landing), "{key:?}");
        }
        for key in [
            chord(KeyCode::Left, KeyModifiers::SHIFT),
            chord(KeyCode::Esc, KeyModifiers::ALT),
            chord(KeyCode::Char('h'), KeyModifiers::ALT),
            chord(KeyCode::Char('x'), none),
        ] {
            let mut receipt = Receipt::new(numbered(1), Landing::Stay);
            assert_eq!(landing_of(&mut receipt, key), None, "{key:?}");
        }
    }

    #[test]
    fn only_a_view_that_failed_is_shown_again_and_only_for_a_key_that_is_pressed() {
        let retry = KeyEvent::from(KeyCode::Char('r'));
        for landing in [Landing::Home, Landing::Stay, Landing::Failed] {
            let mut receipt = Receipt::new(numbered(1), landing);
            assert_eq!(landing_of(&mut receipt, retry), None, "{landing:?}");
            assert_eq!(shown(&mut receipt, PANEL)[2], HINT);
        }
        let mut receipt = failed_view();
        assert_eq!(shown(&mut receipt, PANEL), ["line 1", "", RETRY_HINT]);
        for kind in [KeyEventKind::Repeat, KeyEventKind::Release] {
            assert_eq!(landing_of(&mut receipt, KeyEvent { kind, ..retry }), None);
        }
        assert!(matches!(
            receipt.handle_key(retry),
            ReceiptOutcome::Retried(_)
        ));
        let enter = KeyEvent::from(KeyCode::Enter);
        assert_eq!(landing_of(&mut failed_view(), enter), Some(Landing::Stay));
    }

    #[test]
    fn the_keys_are_muted_and_a_failure_keeps_its_color() {
        let theme = Theme::dark(true);
        let failure = theme.error_line("error:", "no wifi");
        let mut receipt = Receipt::new(vec![failure.clone()], Landing::Failed);
        receipt.record_size(PANEL);
        let lines = receipt.to_lines(PANEL, theme);
        assert_eq!(lines[0], failure);
        let muted = theme.style(crate::theme::Tone::Muted);
        assert_eq!(lines[2], Line::styled(HINT, muted), "{:?}", lines[2]);
    }
}
```

Create `tests/command_results.rs`:

```rust
//! What a command shows when it is over, and the keys that leave it.
use std::path::{Path, PathBuf};
use std::sync::{
    Arc, Mutex, MutexGuard, PoisonError,
    atomic::{AtomicUsize, Ordering},
};
use std::time::{Duration, Instant};

use app::{
    commands::prepared::{CommandProgress, PreparedCommand, session::create_session},
    dataset::{SNAPSHOT_VERSION, Snapshot},
    interactive::{catalog::CommandPath, session::SessionOptions},
    prompt::{
        flow::{Answer, BoxedControl, FormContext, FormModel, ViewId},
        host::{self, Input},
    },
    theme::Theme,
    tui::job::{Job, Landing},
};
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::{layout::Size, text::Text};
use tokio::runtime::Runtime;

const PANEL: Size = Size::new(80, 24);
const THEME: Theme = Theme::dark(false);
const SETTINGS: &str = "timezone = 'UTC'\nday_start = '07:00'\nday_end = '20:00'\n\
                        day_mode = 'discrete'\n";

/// Settings of their own, and a snapshot that is not there yet.
struct Fixture {
    directory: PathBuf,
    globals: SessionOptions,
}

impl Fixture {
    fn create_fixture(name: &str) -> Self {
        let directory =
            std::env::temp_dir().join(format!("h-results-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let config = directory.join("config.toml");
        std::fs::write(&config, SETTINGS).unwrap();
        let globals = SessionOptions {
            config: Some(config),
            offline: Some(directory.join("snapshot.json")),
            ..Default::default()
        };
        Self { directory, globals }
    }

    fn write_snapshot(&self) {
        let dataset = serde_json::from_value(serde_json::json!({
            "fetched_at": 10000.0, "timezone": "UTC", "days": 1,
            "child": {"cid": "test", "name": "Baby", "birthdate": null,
                "night_start_hour": 20.0, "morning_cutoff_hour": 7.0},
            "growth": null, "sleep": [], "feeds": [], "diapers": [], "pumps": [],
            "milestones": [], "live": {}, "notes": []
        }));
        let snapshot = Snapshot {
            version: SNAPSHOT_VERSION,
            dataset: dataset.unwrap(),
        };
        let path: &Path = self.globals.offline.as_ref().unwrap();
        std::fs::write(path, serde_json::to_string(&snapshot).unwrap()).unwrap();
    }

    fn start(&self, words: &[&str]) -> Job {
        let path = CommandPath(words.iter().map(|word| (*word).to_owned()).collect());
        Job::start(&path, &self.globals, THEME)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

/// The host is one for the whole program, so one test has it at a time.
fn lock_host() -> MutexGuard<'static, ()> {
    static HOST: Mutex<()> = Mutex::new(());
    let lock = HOST.lock().unwrap_or_else(PoisonError::into_inner);
    host::set_size(PANEL.width, PANEL.height);
    lock
}

fn shown(job: &Job) -> String {
    Text::from(job.visible(PANEL)).to_string()
}

/// Lets the job work until its panel has the text.
#[track_caller]
fn wait_for(job: &mut Job, text: &str) -> String {
    let started = Instant::now();
    loop {
        job.collect(1000.0);
        let panel = shown(job);
        if panel.contains(text) {
            return panel;
        }
        assert!(
            !job.finished(),
            "the command ended before {text:?}: {panel}"
        );
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "no {text:?}: {panel}"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn press(job: &mut Job, code: KeyCode) {
    job.feed(Input::Key(KeyEvent::from(code)), 1000.0);
    job.collect(1000.0);
}

/// Presses a key that ends the command, and gives where it ended.
#[track_caller]
fn land(mut job: Job, code: KeyCode) -> Landing {
    press(&mut job, code);
    assert!(job.finished(), "{code:?} left {}", shown(&job));
    job.finish().0
}

#[test]
fn what_a_view_printed_stays_until_somebody_leaves_it() {
    let _lock = lock_host();
    let runtime = Runtime::new().unwrap();
    let _entered = runtime.enter();
    let fixture = Fixture::create_fixture("static");
    for (code, landing) in [
        (KeyCode::Enter, Landing::Stay),
        (KeyCode::Char('h'), Landing::Stay),
        (KeyCode::Esc, Landing::Home),
    ] {
        let mut job = fixture.start(&["config", "show"]);
        let panel = wait_for(&mut job, "Enter continue · Esc home");
        assert!(panel.contains("timezone"), "{panel}");
        assert!(!panel.contains("retry"), "{panel}");
        job.feed(Input::Pasted("\r".into()), 1000.0);
        press(&mut job, KeyCode::Char('r'));
        assert!(!job.finished());
        assert_eq!(land(job, code), landing, "{code:?}");
    }
}

#[test]
fn a_view_that_failed_is_shown_again_for_one_fresh_press() {
    let _lock = lock_host();
    let runtime = Runtime::new().unwrap();
    let _entered = runtime.enter();
    let fixture = Fixture::create_fixture("retry");
    let mut job = fixture.start(&["now"]);
    // Typed before there is anything to read, so these are no answer to it.
    for code in [KeyCode::Char('r'), KeyCode::Enter, KeyCode::Char('r')] {
        job.feed(Input::Key(KeyEvent::from(code)), 1000.0);
    }
    let hint = "r retry · Enter back · Esc home";
    let failure = wait_for(&mut job, hint);
    assert!(failure.contains("error:"), "{failure}");
    let is_new: Vec<bool> = (0..2).map(|_| job.take_new_receipt()).collect();
    assert_eq!(is_new, [true, false]);
    fixture.write_snapshot();
    let held =
        KeyEvent::new_with_kind(KeyCode::Char('r'), KeyModifiers::NONE, KeyEventKind::Repeat);
    job.feed(Input::Key(held), 1000.0);
    job.collect(1000.0);
    assert_eq!(shown(&job), failure);
    press(&mut job, KeyCode::Char('r'));
    let panel = wait_for(&mut job, "Enter continue · Esc home");
    assert!(panel.contains("Baby"), "{panel}");
    assert!(!panel.contains("error:"), "{panel}");
    assert_eq!(land(job, KeyCode::Enter), Landing::Stay);
}

#[test]
fn leaving_a_view_that_failed_goes_back_or_home() {
    let _lock = lock_host();
    let runtime = Runtime::new().unwrap();
    let _entered = runtime.enter();
    let fixture = Fixture::create_fixture("failed");
    for (code, landing) in [
        (KeyCode::Enter, Landing::Stay),
        (KeyCode::Left, Landing::Stay),
        (KeyCode::Esc, Landing::Home),
    ] {
        let mut job = fixture.start(&["now"]);
        let _ = wait_for(&mut job, "r retry");
        assert_eq!(land(job, code), landing, "{code:?}");
    }
    // Escape before the view had anything to say is not lost on the way.
    let mut job = fixture.start(&["now"]);
    job.feed(Input::Key(KeyEvent::from(KeyCode::Esc)), 1000.0);
    let _ = wait_for(&mut job, "r retry");
    assert_eq!(land(job, KeyCode::Enter), Landing::Home);
}

/// A command that asks nothing, and can start only until a moment.
struct Until(f64);

impl FormModel for Until {
    type View = ViewId;
    type Value = Answer;
    type Context = FormContext;
    type Output = ();

    fn route(&self) -> Vec<ViewId> {
        Vec::new()
    }

    fn create_control(&self, _: &ViewId, _: &FormContext) -> BoxedControl {
        panic!("nothing to ask")
    }

    fn accept(&mut self, _: &ViewId, _: Answer, _: &FormContext) -> Result<(), String> {
        panic!("nothing to answer")
    }

    fn output(&self, context: &FormContext) -> Result<(), String> {
        let is_in_time = context.now <= self.0;
        is_in_time.then_some(()).ok_or_else(|| "too late".into())
    }
}

/// A write that counts how often it is done, and fails.
fn refused_write(num_writes: &Arc<AtomicUsize>, now: f64) -> Job {
    let num_writes = Arc::clone(num_writes);
    let command = PreparedCommand::create_prepared(Until(1000.0), 1000.0, |()| async move {
        num_writes.fetch_add(1, Ordering::SeqCst);
        app::render::note_text("The timer was stopped.");
        Err::<CommandProgress, _>(anyhow::anyhow!("the entry was refused"))
    });
    let path = CommandPath(vec!["sleep".into(), "stop".into()]);
    Job::resume(create_session(path, command.unwrap(), now), THEME)
}

#[test]
fn a_write_that_failed_says_what_it_did_and_is_never_done_again() {
    let _lock = lock_host();
    let runtime = Runtime::new().unwrap();
    let _entered = runtime.enter();
    let num_writes = Arc::new(AtomicUsize::new(0));
    let mut job = refused_write(&num_writes, 1000.0);
    let panel = wait_for(&mut job, "Enter continue · Esc home");
    assert!(panel.contains("The timer was stopped."), "{panel}");
    assert!(panel.contains("error: the entry was refused"), "{panel}");
    press(&mut job, KeyCode::Char('r'));
    assert_eq!(shown(&job), panel);
    assert_eq!(land(job, KeyCode::Enter), Landing::Failed);
    assert_eq!(num_writes.load(Ordering::SeqCst), 1);
}

#[test]
fn a_command_that_can_no_longer_start_says_why() {
    let _lock = lock_host();
    let runtime = Runtime::new().unwrap();
    let _entered = runtime.enter();
    let num_writes = Arc::new(AtomicUsize::new(0));
    let mut job = refused_write(&num_writes, 2000.0);
    let panel = wait_for(&mut job, "Enter continue · Esc home");
    assert!(panel.contains("error: too late"), "{panel}");
    assert_eq!(land(job, KeyCode::Enter), Landing::Failed);
    assert_eq!(num_writes.load(Ordering::SeqCst), 0);
}
```

What the shell does with it. The tests of the two questions that go had them as
their subject:

In `src/tui/job.rs`, replace:

```rust

    fn lines(texts: &[&'static str]) -> Vec<Line<'static>> {
```

with:

```rust

    const PANEL: Size = Size::new(80, 20);

    fn lines(texts: &[&'static str]) -> Vec<Line<'static>> {
```

In `src/tui/job.rs`, replace:

```rust
        let mut job = Job::idle("A question", &lines(&["a receipt"]));
        assert_eq!(
            job.visible(20),
            lines(&["a receipt"]),
```

with:

```rust
        let mut job = Job::idle("A question", &lines(&["a receipt"]));
        assert_eq!(
            job.visible(PANEL),
            lines(&["a receipt"]),
```

In `src/tui/job.rs`, replace:

```rust
        assert_eq!(job.visible(20), lines(&["a receipt", "", "When?", "> 30"]));
        job.exchange.show(Vec::new());
        assert_eq!(
            job.visible(20),
```

with:

```rust
        assert_eq!(
            job.visible(PANEL),
            lines(&["a receipt", "", "When?", "> 30"])
        );
        job.exchange.show(Vec::new());
        assert_eq!(
            job.visible(PANEL),
```

In `src/tui/job.rs`, replace:

```rust
        assert_eq!(job.num_escapes, 1);
```

with:

```rust
        assert_eq!(job.num_waiting_escapes, 1);
```

In `src/tui/job.rs`, replace:

```rust
    const THEME: Theme = Theme::dark(false);
```

with:

```rust
    const THEME: Theme = Theme::dark(false);
    const PANEL: Size = Size::new(80, 40);
```

In `src/tui/job.rs`, replace:

```rust
            Outcome::Finished(settle(listing.choose(THEME).map(|_| false), THEME))
```

with:

```rust
            match listing.choose(THEME) {
                Ok(_) => Outcome::Left(Landing::Stay),
                Err(error) => work::stop(&error, THEME),
            }
```

In `src/tui/job.rs`, replace:

```rust
            let screen = job.visible(40);
```

with:

```rust
            let screen = job.visible(PANEL);
```

In `src/tui/job.rs`, replace:

```rust
            ("Continue", &[KeyCode::Enter]),
```

with:

```rust
            ("Enter continue", &[KeyCode::Enter]),
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
use ratatui::text::Text;
```

with:

```rust
use ratatui::{layout::Size, text::Text};
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
}
const fn key(code: KeyCode) -> Input {
```

with:

```rust
}
const PANEL: Size = Size::new(80, 24);
const fn key(code: KeyCode) -> Input {
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
        job.collect(1200.0);
        assert!(
            Text::from(job.visible(24))
                .to_string()
```

with:

```rust
        job.collect(1200.0);
        assert!(
            Text::from(job.visible(PANEL))
                .to_string()
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
        }
        let shown = Text::from(job.visible(24)).to_string();
```

with:

```rust
        }
        let shown = Text::from(job.visible(PANEL)).to_string();
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
            Text::from(job.visible(24)).to_string().contains("Ready?")
        });
        let shown = Text::from(job.visible(24)).to_string();
```

with:

```rust
            Text::from(job.visible(PANEL))
                .to_string()
                .contains("Enter continue")
        });
        let shown = Text::from(job.visible(PANEL)).to_string();
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
            Text::from(job.visible(24)).to_string().contains("Ready?")
        });
        assert!(
            Text::from(job.visible(24))
```

with:

```rust
            Text::from(job.visible(PANEL))
                .to_string()
                .contains("Enter continue")
        });
        assert!(
            Text::from(job.visible(PANEL))
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
            job.finished() || Text::from(job.visible(24)).to_string().contains("Ready?")
```

with:

```rust
            job.finished()
                || Text::from(job.visible(PANEL))
                    .to_string()
                    .contains("Enter continue")
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
        );
        assert!(
            Text::from(job.visible(24))
                .to_string()
```

with:

```rust
        );
        assert!(
            Text::from(job.visible(PANEL))
                .to_string()
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
            !Text::from(job.visible(24))
```

with:

```rust
            !Text::from(job.visible(PANEL))
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
        drive_until(&mut job, |job| {
            Text::from(job.visible(24))
```

with:

```rust
        drive_until(&mut job, |job| {
            Text::from(job.visible(PANEL))
```

In `src/commands/prepared/tests/setup.rs`, replace:

```rust
    let work = command.execute();
    let _serial = crate::prompt::host::one_at_a_time();
    let channel = crate::prompt::host::install();
    let worker = std::thread::spawn(move || tokio::runtime::Runtime::new().unwrap().block_on(work));
```

with:

```rust
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let progress = runtime.block_on(command.execute()).unwrap();
    let CommandProgress::Show(view) = progress else {
        panic!("a view follows")
    };
    let _serial = crate::prompt::host::one_at_a_time();
    let channel = crate::prompt::host::install();
    let worker = std::thread::spawn(move || runtime.block_on(view.show()));
```

In `src/commands/prepared/tests/setup.rs`, replace:

```rust
    let result = worker.join().unwrap();
    assert!(result.as_ref().is_err_and(crate::prompt::is_cancelled));
```

with:

```rust
    worker.join().unwrap().unwrap();
```

In `src/commands/prepared/tests/sleep.rs`, replace:

```rust
use ratatui::text::Text;
```

with:

```rust
use ratatui::{layout::Size, text::Text};
```

In `src/commands/prepared/tests/sleep.rs`, replace:

```rust
}
const fn key(code: KeyCode) -> Input {
```

with:

```rust
}
const PANEL: Size = Size::new(80, 24);
const fn key(code: KeyCode) -> Input {
```

In `src/commands/prepared/tests/sleep.rs`, replace:

```rust
            panic!("job did not settle: {}", Text::from(job.visible(24)));
```

with:

```rust
            panic!("job did not settle: {}", Text::from(job.visible(PANEL)));
```

In `src/commands/prepared/tests/sleep.rs`, replace:

```rust
            Text::from(job.visible(24)).to_string().contains("Ready?")
        });
        let shown = Text::from(job.visible(24)).to_string();
```

with:

```rust
            Text::from(job.visible(PANEL))
                .to_string()
                .contains("Enter continue")
        });
        let shown = Text::from(job.visible(PANEL)).to_string();
```

In `src/interactive/operation.rs`, replace:

```rust
        let (frames, output) = log_journey(KeyCode::Enter, false);
        assert_eq!(frames.len(), 2, "{frames:?}");
        assert!(frames[1].contains("Formula"), "{frames:?}");
        assert!(!output.contains("Anything else?"), "{output}");
        let (frames, output) = log_journey(KeyCode::Esc, true);
        assert_eq!(frames.len(), 1, "{frames:?}");
        assert!(frames[0].contains("Anything else?"), "{frames:?}");
```

with:

```rust
        let (frames, _) = log_journey(KeyCode::Enter, false);
        assert_eq!(frames.len(), 2, "{frames:?}");
        assert!(frames[1].contains("Formula"), "{frames:?}");
        let (frames, output) = log_journey(KeyCode::Esc, true);
        assert!(frames.is_empty(), "{frames:?}");
```

In `src/interactive/operation.rs`, replace:

```rust
        let worker = std::thread::spawn(move || {
            tokio::runtime::Runtime::new().unwrap().block_on(super::run(
                &super::CommandPath(vec!["now".into()]),
                &globals,
                crate::theme::Theme::dark(false),
            ))
        });
```

with:

```rust
        let worker = std::thread::spawn(move || show("now", &globals));
```

In `src/interactive/operation.rs`, replace:

```rust
        std::fs::remove_dir_all(directory).unwrap();
        assert!(
            matches!(result, Ok(false))
                || result.as_ref().is_err_and(
                    |error| crate::prompt::is_cancelled(error) || crate::prompt::is_home(error)
                ),
            "{result:?}"
        );
        assert!(output.contains("Last fed"), "{output}");
```

with:

```rust
        std::fs::remove_dir_all(directory).unwrap();
        assert!(result.is_ok(), "{result:?}");
        assert!(output.contains("Last fed"), "{output}");
```

In `src/interactive/operation.rs`, replace:

```rust
        assert!(!output.contains("as of"), "{output}");
```

with:

```rust
        assert!(!output.contains("as of"), "{output}");
    }

    /// A view of the menu, on a thread of its own.
    fn show(command: &str, globals: &super::SessionOptions) -> anyhow::Result<()> {
        let path = super::CommandPath(vec![command.into()]);
        let view = super::CommandView::from_menu(&path, globals, crate::theme::Theme::dark(false))?;
        tokio::runtime::Runtime::new()?.block_on(view.show())
```

In `src/interactive/operation.rs`, replace:

```rust
        let worker = std::thread::spawn(move || {
            tokio::runtime::Runtime::new().unwrap().block_on(super::run(
                &super::CommandPath(vec!["log".into()]),
                &globals,
                crate::theme::Theme::dark(false),
            ))
        });
```

with:

```rust
        let worker = std::thread::spawn(move || show("log", &globals));
```

In `src/interactive/operation.rs`, replace:

```rust
        let (frames, output) = drive_log(&channel, &worker, first_key);
        host::remove();
        let result = worker.join().unwrap();
        std::fs::remove_dir_all(directory).unwrap();
        assert!(
            matches!(result, Ok(false))
                || result.as_ref().is_err_and(
                    |error| crate::prompt::is_cancelled(error) || crate::prompt::is_home(error)
                ),
            "{result:?}"
```

with:

```rust
        let (frames, output) = drive_log(&channel, &worker, first_key);
        host::remove();
        let result = worker.join().unwrap();
        std::fs::remove_dir_all(directory).unwrap();
        assert!(
            result.is_ok()
                || result.as_ref().is_err_and(
                    |error| crate::prompt::is_cancelled(error) || crate::prompt::is_home(error)
                ),
            "{result:?}"
```

In `src/interactive/operation.rs`, replace:

```rust
        worker: &std::thread::JoinHandle<anyhow::Result<bool>>,
```

with:

```rust
        worker: &std::thread::JoinHandle<anyhow::Result<()>>,
```

In `src/interactive/operation/summary_tests.rs`, replace:

```rust
        tokio::runtime::Runtime::new().unwrap().block_on(super::run(
            &super::CommandPath(vec!["summary".into()]),
            &globals,
            crate::theme::Theme::dark(false),
        ))
```

with:

```rust
        let path = super::CommandPath(vec!["summary".into()]);
        let theme = crate::theme::Theme::dark(false);
        let view = super::CommandView::from_menu(&path, &globals, theme)?;
        tokio::runtime::Runtime::new()?.block_on(view.show())
```

In `src/interactive/operation/summary_tests.rs`, delete:

```rust
                    _ if frames.last().unwrap().contains("Anything else?") => KeyCode::Esc,
```

In `src/interactive/operation/summary_tests.rs`, replace:

```rust
        if frames.len() == 7
            || frames
                .last()
                .is_some_and(|frame| frame.contains("Anything else?"))
        {
```

with:

```rust
        if frames.len() == 7 {
```

In `tests/form_journeys.rs`, replace:

```rust
use ratatui::text::Text;
```

with:

```rust
use ratatui::{layout::Size, text::Text};
```

In `tests/form_journeys.rs`, replace:

```rust
};
const fn key(code: KeyCode) -> Input {
```

with:

```rust
};
const PANEL: Size = Size::new(80, 40);
const fn key(code: KeyCode) -> Input {
```

In `tests/form_journeys.rs`, replace:

```rust
    let shown = Text::from(job.visible(40)).to_string();
```

with:

```rust
    let shown = Text::from(job.visible(PANEL)).to_string();
```

In `tests/form_journeys.rs`, replace:

```rust
    assert!(Text::from(fresh.visible(40)).to_string().contains("When?"));
```

with:

```rust
    assert!(
        Text::from(fresh.visible(PANEL))
            .to_string()
            .contains("When?")
    );
```

In `tests/form_viewers.rs`, replace:

```rust
    prompt::host::{self, Input, Reply, Request},
    theme::Theme,
    tui::job::{Landing, settle},
```

with:

```rust
    prompt::{
        self,
        host::{self, Input, Reply, Request},
    },
    theme::Theme,
```

In `tests/form_viewers.rs`, replace:

```rust
const THEME: Theme = Theme::dark(false);
```

with:

```rust
const THEME: Theme = Theme::dark(false);

/// How a viewer was left.
#[derive(Debug, PartialEq, Eq)]
enum Exit {
    Back,
    Home,
}
```

In `tests/form_viewers.rs`, replace:

```rust
) -> (Landing, Vec<String>) {
```

with:

```rust
) -> (Exit, Vec<String>) {
```

In `tests/form_viewers.rs`, replace:

```rust
    let worker = std::thread::spawn(move || settle(work().map(|()| false), THEME));
```

with:

```rust
    let worker = std::thread::spawn(work);
```

In `tests/form_viewers.rs`, replace:

```rust
    (worker.join().unwrap(), frames)
```

with:

```rust
    let error = worker.join().unwrap().expect_err("somebody left");
    assert!(
        prompt::is_home(&error) || prompt::is_cancelled(&error),
        "{error:#}"
    );
    let exit = if prompt::is_home(&error) {
        Exit::Home
    } else {
        Exit::Back
    };
    (exit, frames)
```

In `tests/form_viewers.rs`, replace:

```rust
fn escape_leaves_search_and_goes_home() {
    let (landing, frames) = journey(
```

with:

```rust
fn escape_leaves_search_and_goes_home() {
    let (exit, frames) = journey(
```

In `tests/form_viewers.rs`, replace:

```rust
    );
    assert_eq!(landing, Landing::Home);
    assert_eq!(frames.len(), 4);
```

with:

```rust
    );
    assert_eq!(exit, Exit::Home);
    assert_eq!(frames.len(), 4);
```

In `tests/form_viewers.rs`, replace:

```rust
        let (landing, frames) = journey(listing, vec![key]);
        assert_eq!(landing, Landing::Cancelled);
```

with:

```rust
        let (exit, frames) = journey(listing, vec![key]);
        assert_eq!(exit, Exit::Back);
```

In `tests/form_viewers.rs`, replace:

```rust
fn help_back_restores_topic_choice() {
    let (landing, frames) = journey(
```

with:

```rust
fn help_back_restores_topic_choice() {
    let (exit, frames) = journey(
```

In `tests/form_viewers.rs`, replace:

```rust
    );
    assert_eq!(landing, Landing::Home);
    assert_eq!(frames.len(), 5);
```

with:

```rust
    );
    assert_eq!(exit, Exit::Home);
    assert_eq!(frames.len(), 5);
```

In `tests/form_viewers.rs`, replace:

```rust
fn home_is_not_swallowed_by_read_retry() {
    let directory = std::env::temp_dir().join(format!("h-viewer-home-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let globals = interactive::session::SessionOptions {
        config: Some(directory.join("config.toml")),
        ..Default::default()
    };
    let (landing, frames) = journey(
        move || {
            tokio::runtime::Runtime::new()
                .unwrap()
                .block_on(interactive::operation::run(
                    &interactive::catalog::CommandPath(vec!["config".into(), "show".into()]),
                    &globals,
                    THEME,
                ))
                .map(|_| ())
        },
        vec![KeyCode::Esc],
    );
    std::fs::remove_dir_all(directory).unwrap();
    assert_eq!(landing, Landing::Home);
    assert_eq!(frames.len(), 1);
}
#[test]
fn result_navigation_never_reopens_a_submission() {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    let calls = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&calls);
    let (landing, frames) = journey(
        move || {
            count.fetch_add(1, Ordering::SeqCst);
            interactive::pause(THEME)
        },
        vec![KeyCode::Esc, KeyCode::Enter],
    );
    assert_eq!(landing, Landing::Home);
    assert_eq!(frames.len(), 1);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[test]
fn entry_details_back_keeps_the_selected_row() {
    let (landing, frames) = journey(
```

with:

```rust
fn entry_details_back_keeps_the_selected_row() {
    let (exit, frames) = journey(
```

In `tests/form_viewers.rs`, replace:

```rust
    );
    assert_eq!(landing, Landing::Home);
    assert_eq!(frames[1], frames[3]);
```

with:

```rust
    );
    assert_eq!(exit, Exit::Home);
    assert_eq!(frames[1], frames[3]);
```

In `tests/form_viewers.rs`, replace:

```rust
        let (landing, frames) = journey(summary, vec![code]);
        assert_eq!(
            landing,
            if code == KeyCode::Esc {
                Landing::Home
            } else {
                Landing::Cancelled
```

with:

```rust
        let (exit, frames) = journey(summary, vec![code]);
        assert_eq!(
            exit,
            if code == KeyCode::Esc {
                Exit::Home
            } else {
                Exit::Back
```

In `tests/form_viewers.rs`, replace:

```rust
    for (landing, frames) in journeys {
        assert_eq!(landing, Landing::Home);
```

with:

```rust
    for (exit, frames) in journeys {
        assert_eq!(exit, Exit::Home);
```

In `tests/interactive_options.rs`, delete:

```rust
fn completing_an_edit_without_changes_is_a_noop() {
    let mut draft = CommandDraft::new(CommandPath(vec!["edit".into()]));
    assert!(!draft.is_unchanged_edit());
    draft.set("id", vec!["diaper/example".into()]);
    draft.set("set", vec![]);
    assert!(draft.is_unchanged_edit());
    draft.set("set", vec!["notes=new note".into()]);
    assert!(!draft.is_unchanged_edit());
}

#[test]
```

In `tests/interactive_options.rs`, delete:

```rust

#[test]
fn list_overrides_noop_edit_detection() {
    let mut draft = CommandDraft::new(CommandPath(vec!["edit".into()]));
    draft.set("set", vec![]);
    draft.set("list", vec!["true".into()]);
    assert!(!draft.is_unchanged_edit());
}
```

- [ ] **Step 4: Run them**

Run: `cargo test --test command_results`

Expected: FAIL. It does not compile: `no method named 'take_new_receipt' found`.

- [ ] **Step 5: Hold a result**

In `src/tui/job/receipt.rs`, replace:

```rust
//! and that nothing but a view that failed is ever offered again.
```

with:

```rust
//! and that nothing but a view that failed is ever offered again.
use avandar_tui_kit::widgets::{
    input::{HoldOutcome, ResultHold, Retry},
    style::wrapped_height,
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{layout::Size, text::Line};

use super::Landing;
use crate::{interactive::operation::CommandView, theme::Theme};

/// The keys, on the row under the result.
const HINT: &str = "Enter continue · Esc home";
/// The keys where the same view can be shown again.
const RETRY_HINT: &str = "r retry · Enter back · Esc home";

/// The end of a command that is still to be read.
pub(super) struct Receipt {
    hold: ResultHold,
    /// The same lines, to know how many rows they take.
    lines: Vec<Line<'static>>,
    landing: Landing,
    view: Option<Box<CommandView>>,
}

/// What a key did.
pub(super) enum ReceiptOutcome {
    /// The result is still there.
    Stayed,
    /// It has been read, and the command ends here.
    Left(Landing),
    /// The view is shown once more.
    Retried(Box<CommandView>),
}

impl Receipt {
    /// What a command did, or why it did nothing. `lines` is all it printed.
    pub fn new(mut lines: Vec<Line<'static>>, landing: Landing) -> Self {
        lines.push(Line::default());
        let hold = match landing {
            Landing::Failed => ResultHold::failure(lines.clone(), Retry::Never),
            _ => ResultHold::success(lines.clone()),
        };
        Self {
            hold: hold.with_hint(HINT),
            lines,
            landing,
            view: None,
        }
    }

    /// Why a view has nothing to show, and the view for another try.
    pub fn with_retry(
        mut lines: Vec<Line<'static>>,
        landing: Landing,
        view: Box<CommandView>,
    ) -> Self {
        lines.push(Line::default());
        let hold = ResultHold::failure(lines.clone(), Retry::Offered).with_hint(RETRY_HINT);
        Self {
            hold,
            lines,
            landing,
            view: Some(view),
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> ReceiptOutcome {
        match self.hold.handle_key(&to_hold_key(key)) {
            HoldOutcome::Dismissed => ReceiptOutcome::Left(self.landing),
            HoldOutcome::WentHome => ReceiptOutcome::Left(Landing::Home),
            HoldOutcome::RetryRequested => {
                let view = self.view.take();
                view.map_or(ReceiptOutcome::Stayed, ReceiptOutcome::Retried)
            }
            _ => ReceiptOutcome::Stayed,
        }
    }

    /// The panel it is read in, which decides how far a page goes.
    pub fn record_size(&mut self, panel: Size) {
        self.hold.record_size(self.size_in(panel));
    }

    /// The lines with the keys right under them, or on the last row of a panel
    /// that is too short for all.
    pub fn to_lines(&self, panel: Size, theme: Theme) -> Vec<Line<'static>> {
        self.hold.to_lines(self.size_in(panel), &theme.shared())
    }

    fn size_in(&self, panel: Size) -> Size {
        let num_rows = wrapped_height(&self.lines, panel.width).saturating_add(1);
        let height = u16::try_from(num_rows).map_or(panel.height, |rows| rows.min(panel.height));
        Size { height, ..panel }
    }
}

/// The keys that leave a question leave a result as well.
fn to_hold_key(key: KeyEvent) -> KeyEvent {
    let is_back = match key.code {
        KeyCode::Char('h' | 'H' | 'a' | 'A') => {
            key.modifiers.difference(KeyModifiers::SHIFT).is_empty()
        }
        KeyCode::Char('c' | 'd') => key.modifiers == KeyModifiers::CONTROL,
        _ => false,
    };
    if !is_back {
        return key;
    }
    KeyEvent {
        code: KeyCode::Left,
        modifiers: KeyModifiers::NONE,
        ..key
    }
}
```

- [ ] **Step 6: Make a view something that can be shown again**

`pause` had two callers. The one that is left is in the option editor, which no
command reaches, so it moves there.

In `src/interactive/operation.rs`, replace:

```rust
//! Direct command execution and error recovery for menu selections.
```

with:

```rust
//! The commands of the menu: what one still has to ask, and what one shows.
```

In `src/interactive/operation.rs`, delete:

```rust
    pause,
```

In `src/interactive/operation.rs`, replace:

```rust
    prompt::{self, select::choose_label},
    theme::Theme,
};
use anyhow::Result;
```

with:

```rust
    session::Context,
    theme::Theme,
};
use anyhow::{Result, anyhow};
```

In `src/interactive/operation.rs`, replace:

```rust
    let command = CommandDraft::new(path.clone())
        .resolve(globals)?
        .command
        .ok_or_else(|| anyhow::anyhow!("no command selected"))?;
```

with:

```rust
    let command = resolve(path, globals)?;
```

In `src/interactive/operation.rs`, replace:

```rust
/// Returns true after a successful action that should return to home.
pub async fn run(path: &CommandPath, globals: &SessionOptions, theme: Theme) -> Result<bool> {
    let draft = CommandDraft::new(path.clone());
    if draft
        .resolve(globals)?
        .command
        .as_ref()
        .is_some_and(is_read_view)
    {
        return run_view(&draft, globals, theme).await;
    }
    execute(&draft, globals, theme).await
}

async fn run_view(draft: &CommandDraft, globals: &SessionOptions, theme: Theme) -> Result<bool> {
    read_until_back(|| execute(draft, globals, theme), theme).await
}

/// Keeps retry and navigation identical after a completed prerequisite.
pub(crate) async fn run_ready_view(
    context: &crate::session::Context,
    command: &Command,
) -> Result<bool> {
    read_until_back(|| crate::commands::act(context, command), context.theme).await
}

async fn read_until_back<Execute, Work, Value>(mut execute: Execute, theme: Theme) -> Result<bool>
where
    Execute: FnMut() -> Work,
    Work: std::future::Future<Output = Result<Value>>,
{
    loop {
        let mut labels = vec!["Back".into()];
        match execute().await {
            Ok(_) => {}
            Err(error) if prompt::is_home(&error) => return Err(error),
            Err(error) if prompt::is_cancelled(&error) => return Ok(false),
            Err(error) => {
                let line = theme.error_line("error:", &format!("{error:#}"));
                crate::render::note(&line, theme);
                labels.push("Retry".into());
            }
        }
        match choose_label("Anything else?", &labels, 0, theme)? {
            1 => {}
            _ => return Ok(false),
        }
    }
```

with:

```rust
/// A command without questions: it runs in the panel and shows what it has.
pub struct CommandView {
    command: Command,
    source: Source,
}

/// Where a view gets the settings it is shown with.
enum Source {
    /// It was chosen in the menu, and reads the settings anew each time.
    Menu {
        globals: Box<SessionOptions>,
        theme: Theme,
    },
    /// Everything it needed was asked for first.
    Prepared(Box<Context>),
}

impl CommandView {
    /// The view of a row in the menu.
    pub fn from_menu(path: &CommandPath, globals: &SessionOptions, theme: Theme) -> Result<Self> {
        let source = Source::Menu {
            globals: Box::new(globals.clone()),
            theme,
        };
        let command = resolve(path, globals)?;
        Ok(Self { command, source })
    }

    /// The view that a completed prerequisite was for.
    #[must_use]
    pub fn from_context(context: Context, command: Command) -> Self {
        let source = Source::Prepared(Box::new(context));
        Self { command, source }
    }

    /// Runs the command, until somebody leaves it or it has printed everything.
    pub async fn show(&self) -> Result<()> {
        match &self.source {
            Source::Menu { globals, theme } => {
                let context = load_context(globals, *theme)?;
                crate::commands::dispatch(&context, &self.command).await
            }
            Source::Prepared(context) => crate::commands::act(context, &self.command).await,
        }
    }

    /// Whether the command only reads, so that another try cannot repeat a
    /// write.
    #[must_use]
    pub const fn can_show_again(&self) -> bool {
        is_read_view(&self.command)
    }
}

fn resolve(path: &CommandPath, globals: &SessionOptions) -> Result<Command> {
    let cli = CommandDraft::new(path.clone()).resolve(globals)?;
    cli.command.ok_or_else(|| anyhow!("no command selected"))
```

In `src/interactive/operation.rs`, delete:

```rust
}

async fn execute(draft: &CommandDraft, globals: &SessionOptions, theme: Theme) -> Result<bool> {
    if draft.is_unchanged_edit() {
        crate::render::note_text("The entry is unchanged.");
        pause(theme)?;
        return Ok(true);
    }
    let cli = draft.resolve(globals)?;
    let context = load_context(globals, theme)?;
    let command = cli
        .command
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("no command selected"))?;
    crate::commands::dispatch(&context, command).await?;
    if is_read_view(command) {
        return Ok(false);
    }
    // Utilities keep their submenu; completed recording actions go home.
    let home = !matches!(
        command,
        Command::Foods { .. }
            | Command::Child { .. }
            | Command::Config { .. }
            | Command::Export { .. }
    );
    pause(theme)?;
    Ok(home)
```

In `src/interactive/mod.rs`, replace:

```rust
/// Holds static output on screen until it has been read.
pub fn pause(theme: Theme) -> Result<()> {
    choose_label("Ready?", &["Continue".into()], 0, theme).map(|_| ())
}

/// Reads the long help for one command, chosen from the same tree the menu
/// navigates. It prints rather than drawing, so `--help` output is one thing
/// in this tool rather than two.
```

with:

```rust
/// Reads the long help for one command, chosen from the same tree the menu
/// navigates, until somebody leaves the list of commands.
```

In `src/interactive/mod.rs`, replace:

```rust
            if crate::prompt::host::hosted() {
                crate::prompt::pager::page(
                    &help.lines().map(str::to_owned).collect::<Vec<_>>(),
                    theme,
                )?;
            } else {
                crate::render::note_text(&help);
                return pause(theme);
            }
```

with:

```rust
            let lines: Vec<String> = help.lines().map(str::to_owned).collect();
            crate::prompt::pager::page(&lines, theme)?;
```

In `src/interactive/draft.rs`, delete:

```rust
    }
    /// A completed field picker with every field kept must not reopen the form.
    #[must_use]
    pub fn is_unchanged_edit(&self) -> bool {
        self.path.0 == ["edit"]
            && self.values.get("set").is_some_and(Vec::is_empty)
            && self
                .values
                .get("list")
                .and_then(|values| values.first())
                .map(String::as_str)
                != Some("true")
```

In `src/interactive/options/mod.rs`, replace:

```rust
                );
                super::pause(theme)?;
```

with:

```rust
                );
                pause(theme)?;
```

In `src/interactive/options/mod.rs`, replace:

```rust
                crate::render::note_text(&command.render_long_help().to_string());
                super::pause(theme)?;
```

with:

```rust
                crate::render::note_text(&command.render_long_help().to_string());
                pause(theme)?;
```

In `src/interactive/options/mod.rs`, replace:

```rust
            super::pause(theme)?;
```

with:

```rust
            pause(theme)?;
```

In `src/interactive/options/mod.rs`, replace:

```rust
    Ok(())
}
```

with:

```rust
    Ok(())
}

/// Holds a word about an option on the screen until it has been read.
fn pause(theme: Theme) -> Result<()> {
    select::choose_label("Ready?", &["Continue".into()], 0, theme).map(|_| ())
}
```

In `src/commands/prepared/mod.rs`, replace:

```rust
use crate::prompt::flow::{self, FormContext, Questions};
```

with:

```rust
use crate::{
    interactive::operation::CommandView,
    prompt::flow::{self, FormContext, Questions},
};
```

In `src/commands/prepared/mod.rs`, replace:

```rust
    Continue(Box<PreparedCommand>),
```

with:

```rust
    Continue(Box<PreparedCommand>),
    /// Everything a view needed was asked for, and it is shown now.
    Show(Box<CommandView>),
```

In `src/commands/prepared/utilities.rs`, replace:

```rust
    commands::utility_form::{ChildForm, FoodForm, ReadyForm, SettingsForm},
```

with:

```rust
    commands::utility_form::{ChildForm, FoodForm, ReadyForm, SettingsForm},
    interactive::operation::{CommandView, is_read_view},
```

In `src/commands/prepared/utilities.rs`, replace:

```rust
        if crate::interactive::operation::is_read_view(&command) {
            crate::interactive::operation::run_ready_view(&context, &command).await?;
            return Err(crate::prompt::Cancelled.into());
```

with:

```rust
        if is_read_view(&command) {
            let view = CommandView::from_context(context, command);
            return Ok(CommandProgress::Show(Box::new(view)));
```

- [ ] **Step 7: End every command with its result**

In `src/tui/job/work.rs`, replace:

```rust
use super::{Landing, settle};
use crate::{
    commands::prepared::{CommandProgress, Execution, PreparedCommand},
    interactive::{catalog::CommandPath, session::SessionOptions},
    theme::Theme,
};
use anyhow::Result;

pub(super) enum Outcome {
    Continue(Box<PreparedCommand>),
    Finished(Landing),
```

with:

```rust
use super::Landing;
use crate::{
    commands::prepared::{CommandProgress, Execution, PreparedCommand},
    interactive::{
        catalog::CommandPath,
        operation::{self, CommandView},
        session::SessionOptions,
    },
    prompt::{is_cancelled, is_home},
    theme::Theme,
};
use anyhow::{Error, Result};

/// How a stretch of work ended.
pub(super) enum Outcome {
    /// A form follows, or work that asks nothing.
    Continue(Box<PreparedCommand>),
    /// A view follows.
    Show(Box<CommandView>),
    /// It is over, and what it printed is still to be read.
    Done(Landing),
    /// A view has nothing to show. It printed why.
    Failed(Box<CommandView>),
    /// Somebody left it, so there is nothing to read.
    Left(Landing),
```

In `src/tui/job/work.rs`, replace:

```rust
    match crate::interactive::operation::prepare(&path, &globals, theme, now).await {
        Ok(Some(prepared)) => Outcome::Continue(Box::new(prepared)),
        Ok(None) => Outcome::Finished(settle(
            Box::pin(crate::interactive::operation::run(&path, &globals, theme)).await,
            theme,
        )),
        Err(error) => Outcome::Finished(settle(Err(error), theme)),
```

with:

```rust
    match operation::prepare(&path, &globals, theme, now).await {
        Ok(Some(prepared)) => Outcome::Continue(Box::new(prepared)),
        Ok(None) => match CommandView::from_menu(&path, &globals, theme) {
            Ok(view) => Box::pin(show(Box::new(view), theme)).await,
            Err(error) => stop(&error, theme),
        },
        Err(error) => stop(&error, theme),
```

In `src/tui/job/work.rs`, replace:

```rust
    executed(execution.await, theme)
}

fn executed(result: Result<CommandProgress>, theme: Theme) -> Outcome {
    match result {
        Ok(CommandProgress::Continue(prepared)) => Outcome::Continue(prepared),
        Ok(CommandProgress::Finished { home }) => {
            // Collection is over: dismissal cannot replay the action.
            let _ = crate::interactive::pause(theme);
            Outcome::Finished(if home { Landing::Home } else { Landing::Stay })
        }
        Err(error) => Outcome::Finished(settle(Err(error), theme)),
    }
```

with:

```rust
    match execution.await {
        Ok(CommandProgress::Continue(prepared)) => Outcome::Continue(prepared),
        Ok(CommandProgress::Show(view)) => Outcome::Show(view),
        Ok(CommandProgress::Finished { home: true }) => Outcome::Done(Landing::Home),
        Ok(CommandProgress::Finished { home: false }) => Outcome::Done(Landing::Stay),
        Err(error) => stop(&error, theme),
    }
}

/// Shows a view. One that only reads can be shown again after a failure.
pub(super) async fn show(view: Box<CommandView>, theme: Theme) -> Outcome {
    match view.show().await {
        Ok(()) => Outcome::Done(Landing::Stay),
        Err(error) if is_cancelled(&error) => Outcome::Left(Landing::Stay),
        Err(error) if view.can_show_again() && !is_home(&error) => {
            print_failure(&error, theme);
            Outcome::Failed(view)
        }
        Err(error) => stop(&error, theme),
    }
}

/// The help of one command after the other, until somebody leaves it.
pub(super) fn help(theme: Theme) -> Outcome {
    crate::interactive::help(theme).map_or_else(
        |error| stop(&error, theme),
        |()| Outcome::Left(Landing::Stay),
    )
```

In `src/tui/job/work.rs`, replace:

```rust
        Ok(None) => Outcome::Finished(Landing::Home),
        Err(error) => Outcome::Finished(settle(Err(error), theme)),
```

with:

```rust
        Ok(None) => Outcome::Left(Landing::Home),
        Err(error) => stop(&error, theme),
```

In `src/tui/job/work.rs`, replace:

```rust
    crate::commands::prepared::startup(context, huckleberry_api::client::now_seconds()).await
}
```

with:

```rust
    crate::commands::prepared::startup(context, huckleberry_api::client::now_seconds()).await
}

/// Ends a command that is not done again on its own: it may have written.
pub(super) fn stop(error: &Error, theme: Theme) -> Outcome {
    if is_home(error) {
        return Outcome::Left(Landing::Home);
    }
    if is_cancelled(error) {
        return Outcome::Left(Landing::Cancelled);
    }
    print_failure(error, theme);
    Outcome::Done(Landing::Failed)
}

fn print_failure(error: &Error, theme: Theme) {
    crate::render::note(&theme.error_line("error:", &format!("{error:#}")), theme);
}
```

In `src/tui/job.rs`, delete:

```rust
use anyhow::Result;
```

In `src/tui/job.rs`, replace:

```rust
mod work;
```

with:

```rust
mod receipt;
mod work;
use receipt::{Receipt, ReceiptOutcome};
```

In `src/tui/job.rs`, replace:

```rust
    CommandProgress, PreparedCommand,
    session::{self, CommandSession},
};
use crate::interactive::catalog::CommandPath;
use crate::interactive::session::SessionOptions;
```

with:

```rust
    PreparedCommand,
    session::{self, CommandSession, SessionOutcome},
};
use crate::interactive::session::SessionOptions;
use crate::interactive::{catalog::CommandPath, operation::CommandView};
```

In `src/tui/job.rs`, replace:

```rust
    landing: Option<Landing>,
    /// The Escapes that nothing here used for itself. With one of them a
    /// command ends at Home.
    num_escapes: usize,
    /// The last thing a question got was an Escape.
    has_given_escape: bool,
```

with:

```rust
    /// What the command printed, once it is over and until it has been read.
    receipt: Option<Receipt>,
    /// The result has not been on the screen yet.
    is_receipt_new: bool,
    landing: Option<Landing>,
    /// The Escapes that no question has taken. With one of them a command ends
    /// at Home.
    num_waiting_escapes: usize,
```

In `src/tui/job.rs`, replace:

```rust
            landing: None,
            num_escapes: 0,
            has_given_escape: false,
```

with:

```rust
            receipt: None,
            is_receipt_new: false,
            landing: None,
            num_waiting_escapes: 0,
```

In `src/tui/job.rs`, replace:

```rust
        let task = run(async move {
            Outcome::Finished(settle(
                crate::interactive::help(theme).map(|()| false),
                theme,
            ))
        });
```

with:

```rust
        let task = run(async move { work::help(theme) });
```

In `src/tui/job.rs`, replace:

```rust
            TaskStatus::Failed(_) => self.accept_outcome(Outcome::Finished(Landing::Failed), now),
```

with:

```rust
            TaskStatus::Failed(_) => self.leave(Landing::Failed),
```

In `src/tui/job.rs`, replace:

```rust
        self.collect_form(now);
```

with:

```rust
        self.collect_form(now);
        if let Some(receipt) = self.receipt.as_mut() {
            receipt.record_size(panel_size());
        }
```

In `src/tui/job.rs`, replace:

```rust
            Outcome::Continue(command) => self.go_on(*command, now),
            Outcome::Finished(landing) => {
                let ends_at_home = self.num_escapes > 0
                    || self
                        .session
                        .as_ref()
                        .is_some_and(CommandSession::should_go_home);
                self.landing = Some(if ends_at_home { Landing::Home } else { landing });
```

with:

```rust
            Outcome::Continue(_) | Outcome::Show(_) if self.should_go_home() => {
                if self.session.is_some() {
                    // A completed prerequisite already changed state, and what
                    // it said is there to read.
                    self.hold(Receipt::new(self.output.clone(), Landing::Home));
                } else {
                    self.leave(Landing::Home);
                }
            }
            Outcome::Continue(command) => self.ask(*command, now),
            Outcome::Show(view) => self.show(view),
            Outcome::Left(landing) => self.leave(landing),
            Outcome::Done(landing) => {
                let landing = self.to_landing(landing);
                self.hold(Receipt::new(self.output.clone(), landing));
            }
            Outcome::Failed(view) => {
                let landing = self.to_landing(Landing::Stay);
                self.hold(Receipt::with_retry(self.output.clone(), landing, view));
```

In `src/tui/job.rs`, replace:

```rust
    /// Asks what a command has to know, unless Home was asked for meanwhile.
    fn go_on(&mut self, command: PreparedCommand, now: f64) {
        match self.session.as_mut() {
            None if self.num_escapes > 0 => {
                self.exchange = InputQueue::new();
                self.landing = Some(Landing::Home);
            }
            None => {
                self.session = Some(session::create_session(self.path.clone(), command, now));
            }
            Some(session) if session.should_go_home() => {
                // A completed prerequisite already changed state. Hold its receipt
                // before leaving, just as for a completed final submission.
                self.exchange = InputQueue::new();
                let receipt = CommandProgress::Finished { home: true };
                self.task = run(work::execute(
                    Box::pin(std::future::ready(Ok(receipt))),
                    self.theme,
                ));
            }
            Some(session) => {
                session.finish(WorkResult::AskAgain(command.open()), &FormContext { now });
            }
```

with:

```rust
    /// Asks what a command has to know, or goes past one that asks nothing.
    fn ask(&mut self, command: PreparedCommand, now: f64) {
        let context = FormContext { now };
        if let Some(session) = self.session.as_mut() {
            session.finish(WorkResult::AskAgain(command.open()), &context);
        } else {
            self.session = Some(session::create_session(self.path.clone(), command, now));
```

In `src/tui/job.rs`, replace:

```rust
    fn collect_form(&mut self, now: f64) {
        let Some(session) = self.session.as_mut() else {
            return;
        };
        let (width, height) = host::size();
        let theme = self.theme;
        let draw = |session: &mut CommandSession| {
            session::draw(session, now, Size::new(width, height), theme)
        };
        if session.phase() == SessionPhase::Collecting {
            self.exchange.show(draw(session));
            if let Some(input) = self.exchange.take() {
                let _ = session::apply(session, &input, now);
                if asks_for_home(&input) && session.phase() == SessionPhase::Collecting {
                    self.num_escapes = self.num_escapes.saturating_sub(1);
                }
            }
        }
        if let Some(execution) = session.take_work() {
            self.exchange = InputQueue::new();
            self.task = run(work::execute(execution, self.theme));
        } else if session.phase() == SessionPhase::Collecting {
            self.exchange.show(draw(session));
        }
```

with:

```rust
    /// Runs a view, whose own questions get the keys from now on.
    fn show(&mut self, view: Box<CommandView>) {
        self.session = None;
        self.task = run(work::show(view, self.theme));
    }

    /// Keeps a result on the screen. No key that was typed before it was there
    /// is an answer to it.
    fn hold(&mut self, receipt: Receipt) {
        self.exchange = InputQueue::new();
        self.receipt = Some(receipt);
        self.is_receipt_new = true;
    }

    fn leave(&mut self, landing: Landing) {
        self.landing = Some(self.to_landing(landing));
    }

    /// Home when somebody asked for it on the way.
    fn to_landing(&self, landing: Landing) -> Landing {
        if self.should_go_home() {
            Landing::Home
        } else {
            landing
        }
    }

    fn should_go_home(&self) -> bool {
        let session = self.session.as_ref();
        self.num_waiting_escapes > 0 || session.is_some_and(CommandSession::should_go_home)
    }

    fn collect_form(&mut self, now: f64) {
        self.hold_refusal();
        self.show_question(now);
        if self.is_collecting()
            && let Some(input) = self.take_input()
            && let Some(session) = self.session.as_mut()
        {
            self.landing = match session::apply(session, &input, now) {
                SessionOutcome::Suspended => Some(Landing::Stay),
                SessionOutcome::WentHome => Some(Landing::Home),
                SessionOutcome::Cancelled => Some(Landing::Cancelled),
                _ => None,
            };
            self.show_question(now);
        }
        if let Some(execution) = self.session.as_mut().and_then(CommandSession::take_work) {
            self.exchange = InputQueue::new();
            self.task = run(work::execute(execution, self.theme));
        }
    }

    /// A command that asks nothing and can no longer start says why.
    fn hold_refusal(&mut self) {
        let is_over = self.phase() == Some(SessionPhase::Finished);
        if !is_over || self.landing.is_some() || self.receipt.is_some() {
            return;
        }
        let reason = self.session.as_ref().and_then(CommandSession::error);
        let line = self.theme.error_line("error:", reason.unwrap_or_default());
        self.output.push(line);
        self.hold(Receipt::new(self.output.clone(), Landing::Failed));
    }

    fn show_question(&mut self, now: f64) {
        if self.is_collecting()
            && let Some(session) = self.session.as_mut()
        {
            let lines = session::draw(session, now, panel_size(), self.theme);
            self.exchange.show(lines);
        }
    }

    fn is_collecting(&self) -> bool {
        self.phase() == Some(SessionPhase::Collecting)
    }

    fn phase(&self) -> Option<SessionPhase> {
        self.session.as_ref().map(CommandSession::phase)
    }

    /// The next key for the question on the screen. An Escape is its own
    /// affair from then on: it may only end a search.
    fn take_input(&mut self) -> Option<Input> {
        let input = self.exchange.take()?;
        if asks_for_home(&input) {
            self.num_waiting_escapes = self.num_waiting_escapes.saturating_sub(1);
        }
        Some(input)
```

In `src/tui/job.rs`, replace:

```rust
                let Some(input) = self.exchange.take() else {
```

with:

```rust
                let Some(input) = self.take_input() else {
```

In `src/tui/job.rs`, delete:

```rust
                    self.has_given_escape = asks_for_home(&input);
```

In `src/tui/job.rs`, delete:

```rust
                    self.keep_going_after_escape();
```

In `src/tui/job.rs`, replace:

```rust
    /// A question that asks again after an Escape used it itself, as a listing
    /// does to drop a search. So that one no longer leads Home.
    fn keep_going_after_escape(&mut self) {
        if std::mem::take(&mut self.has_given_escape) {
            self.num_escapes = self.num_escapes.saturating_sub(1);
        }
    }

    /// Offers input to the command, now or when it next asks for some.
    pub fn feed(&mut self, input: Input, now: f64) {
```

with:

```rust
    /// Offers input to the command, now or when it next asks for some.
    pub fn feed(&mut self, input: Input, now: f64) {
        if self.receipt.is_some() {
            return self.feed_receipt(&input);
        }
```

In `src/tui/job.rs`, replace:

```rust
        self.num_escapes += usize::from(asks_for_home(&input));
```

with:

```rust
        self.num_waiting_escapes += usize::from(asks_for_home(&input));
```

In `src/tui/job.rs`, replace:

```rust
    /// The lines to draw, newest output last and the question at the foot.
    #[must_use]
    pub fn visible(&self, height: usize) -> Vec<Line<'static>> {
        let question = self.exchange.frame().filter(|lines| !lines.is_empty());
```

with:

```rust
    fn feed_receipt(&mut self, input: &Input) {
        let (Some(receipt), Input::Key(key)) = (self.receipt.as_mut(), input) else {
            return;
        };
        match receipt.handle_key(*key) {
            ReceiptOutcome::Stayed => {}
            ReceiptOutcome::Left(landing) => self.landing = Some(landing),
            ReceiptOutcome::Retried(view) => {
                self.receipt = None;
                self.output.clear();
                self.show(view);
            }
        }
    }

    /// Whether a result is on the screen for the first time. Says so once.
    pub const fn take_new_receipt(&mut self) -> bool {
        std::mem::replace(&mut self.is_receipt_new, false)
    }

    /// The lines to draw: a result from its first line, or else the newest
    /// output last and the question at the foot.
    #[must_use]
    pub fn visible(&self, panel: Size) -> Vec<Line<'static>> {
        if let Some(receipt) = &self.receipt {
            return receipt.to_lines(panel, self.theme);
        }
        let question = self.exchange.frame().filter(|lines| !lines.is_empty());
        let height = usize::from(panel.height);
```

In `src/tui/job.rs`, replace:

```rust
    pub fn finished(&self) -> bool {
        self.landing.is_some()
            || self.session.as_ref().is_some_and(|session| {
                matches!(
                    session.phase(),
                    SessionPhase::Suspended | SessionPhase::Finished
                )
            })
```

with:

```rust
    pub const fn finished(&self) -> bool {
        self.landing.is_some()
```

In `src/tui/job.rs`, replace:

```rust
        if let Some(landing) = self.landing {
            return (landing, None);
        }
        match self.session {
            Some(session) if session.phase() == SessionPhase::Suspended => {
                (Landing::Stay, Some(session))
            }
            Some(session) if session.should_go_home() => (Landing::Home, None),
            _ => (Landing::Cancelled, None),
        }
```

with:

```rust
        let is_suspended = self.phase() == Some(SessionPhase::Suspended);
        let draft = self.session.filter(|_| is_suspended);
        (self.landing.unwrap_or(Landing::Cancelled), draft)
```

In `src/tui/job.rs`, replace:

```rust
/// Whether an input is Esc alone, pressed and not held.
pub(super) fn asks_for_home(input: &Input) -> bool {
```

with:

```rust
/// The cells the panel has for a question or a result.
fn panel_size() -> Size {
    let (width, height) = host::size();
    Size::new(width, height)
}

/// Whether an input is Esc alone, pressed and not held.
fn asks_for_home(input: &Input) -> bool {
```

In `src/tui/job.rs`, delete:

```rust
}

/// Reports how a command ended, in the panel it ran in.
///
/// The host is still installed, so the failure and the pause that holds it
/// draw where everything else did.
#[must_use]
pub fn settle(result: Result<bool>, theme: Theme) -> Landing {
    match result {
        Ok(true) => Landing::Home,
        Ok(false) => Landing::Stay,
        Err(error) if crate::prompt::is_home(&error) => Landing::Home,
        Err(error) if crate::prompt::is_cancelled(&error) => Landing::Cancelled,
        Err(error) => {
            crate::render::note(&theme.error_line("error:", &format!("{error:#}")), theme);
            // A failed write is never replayed on its own; this only holds the
            // message on screen until it has been read.
            let _ = crate::interactive::pause(theme);
            Landing::Failed
        }
    }
```

In `src/tui/mod.rs`, replace:

```rust
        shell.draw_with(app, job.as_ref(), now_seconds())?;
```

with:

```rust
        if draw_job(shell, app, job.as_mut(), now_seconds())? {
            return Ok(());
        }
```

In `src/tui/mod.rs`, replace:

```rust
        }
    }
}
```

with:

```rust
        }
    }
}

/// Draws the screen with whatever runs in it.
///
/// Keys that were waiting when a result comes on the screen were not meant for
/// it, so they are dropped, except the chord that ends the session. `true` is
/// that chord.
pub fn draw_job(
    shell: &mut Shell,
    app: &mut App,
    mut job: Option<&mut Job>,
    now: f64,
) -> Result<bool> {
    shell.draw_with(app, job.as_deref(), now)?;
    if job.as_mut().is_some_and(|job| job.take_new_receipt()) {
        return shell.discard_pending_input();
    }
    Ok(false)
}
```

In `src/tui/draw/flow.rs`, replace:

```rust
    let lines = job.visible(usize::from(inner.height));
```

with:

```rust
    let lines = job.visible(inner.as_size());
```

- [ ] **Step 8: Run the tests**

Run: `cargo test --tests`

Expected: PASS, 1,458 tests.

- [ ] **Step 9: Walk through it in a terminal**

Keys that are typed while a command works are no answer to its result, and a view
that failed is shown again for `r`.

In `tests/support/interactive_pty.py`, replace:

```python
        panicking(driver)
```

with:

```python
        panicking(driver)
        early_keys(driver, pathlib.Path(directory) / "signal")
```

In `tests/support/interactive_pty.py`, replace:

```python
            ui(terminal, "PTY Baby 3 entries", "6\r")
```

with:

```python
            # A view that failed is tried again on request.
            moved = snapshot.rename(snapshot.with_suffix(".moved"))
            ui(terminal, "r retry · Enter back · Esc home", "6\r")
            moved.rename(snapshot)
            ui(terminal, "PTY Baby 3 entries", "r")
```

In `tests/support/interactive_pty.py`, replace:

```python
            assert 'units = "oz"' in config.read_text()
```

with:

```python
            assert 'units = "oz"' in config.read_text()
            # What a view printed stays until it has been read.
            ui(terminal, "Enter continue · Esc home", "1\r")
            ui(terminal, "Show", "\r")
```

In `tests/support/interactive_pty.py`, replace:

```python

if __name__ == "__main__":
```

with:

```python

def early_keys(driver, signal):
    """Keys that were typed while a command worked are no answer to its result."""
    terminal = Terminal([driver, "early_keys", str(signal)])
    try:
        ui(terminal, "Home")
        terminal.send("\r" * 500)
        terminal.wait_until_read()
        signal.touch()
        ui(terminal, "Enter continue · Esc home")
        terminal.wait_until_read()
        ui(terminal, "Enter continue · Esc home")
        assert b"WORK_DONE" in terminal.transcript and b"LANDED" not in terminal.transcript
        terminal.send("h")
        terminal.expect("LANDED=Stay")
        terminal.finish()
    finally:
        terminal.close()


if __name__ == "__main__":
```

In `tests/support/prompt_driver.rs`, replace:

```rust
        return panicking();
```

with:

```rust
        return panicking();
    } else if mode == "early_keys" {
        return early_keys();
```

In `tests/support/prompt_driver.rs`, replace:

```rust
                job.collect(10000.0);
            }
            shell.draw_with(&mut app, job.as_ref(), 10000.0)?;
            if job.as_ref().is_some_and(Job::finished) {
                let (landing, suspended) = job.take().unwrap().finish();
```

with:

```rust
                job.collect(10000.0);
            }
            if app::tui::draw_job(&mut shell, &mut app, job.as_mut(), 10000.0)? {
                break;
            }
            if job.as_ref().is_some_and(Job::finished) {
                let (landing, suspended) = job.take().unwrap().finish();
```

In `tests/support/prompt_driver.rs`, replace:

```rust
                job.collect(10000.0);
            }
            shell.draw_with(&mut app, job.as_ref(), 10000.0)?;
            if job.as_ref().is_some_and(Job::finished) {
                assert_eq!(job.take().unwrap().finish().0, Landing::Failed);
```

with:

```rust
                job.collect(10000.0);
            }
            if app::tui::draw_job(&mut shell, &mut app, job.as_mut(), 10000.0)? {
                break;
            }
            if job.as_ref().is_some_and(Job::finished) {
                assert_eq!(job.take().unwrap().finish().0, Landing::Failed);
```

In `tests/support/prompt_driver.rs`, replace:

```rust
    println!("SESSION_SURVIVED");
    Ok(())
}
```

with:

```rust
    println!("SESSION_SURVIVED");
    Ok(())
}

// A command that works until a file is there, while somebody goes on typing.
fn early_keys() -> anyhow::Result<()> {
    use app::{
        commands::{
            prepared::{CommandProgress, PreparedCommand, session::create_session},
            utility_form::ReadyForm,
        },
        interactive::catalog::CommandPath,
        tui::{App, job::Job, shell::Shell},
    };
    let signal = std::path::PathBuf::from(std::env::args().nth(2).expect("a file to wait for"));
    let landing = tokio::runtime::Runtime::new()?.block_on(async move {
        let mut app = App::new();
        let mut shell = Shell::enter()?;
        let command = PreparedCommand::create_prepared(ReadyForm, 10000.0, move |()| async move {
            while !signal.exists() {
                tokio::time::sleep(std::time::Duration::from_millis(1)).await;
            }
            app::render::note_text("WORK_DONE");
            Ok(CommandProgress::Finished { home: false })
        })?;
        let session = create_session(CommandPath(vec!["export".into()]), command, 10000.0);
        let mut job = Job::resume(session, Theme::dark(false));
        while !job.finished() {
            job.collect(10000.0);
            app::tui::draw_job(&mut shell, &mut app, Some(&mut job), 10000.0)?;
            if let Some(input) = shell.next_input(app::tui::shell::WORKING)? {
                job.feed(input, 10000.0);
            }
        }
        shell.leave()?;
        anyhow::Ok(job.finish().0)
    })?;
    println!("LANDED={landing:?}");
    Ok(())
}
```

Run: `python3 tests/support/interactive_pty.py --scenario all`

Expected: PASS, `PTY checks passed`.

- [ ] **Step 10: Commit**

```sh
git add src tests
git commit -m "feat: keep a result on the screen until it has been read"
```

### Task 4: Finish

**Files:**

- Change: `docs/architecture.md`, `docs/cli.md`, `docs/decisions.md`,
  `docs/tui.md`

- [ ] **Step 1: Docs**

In `docs/architecture.md`, replace:

```markdown
├── theme/sgr.rs     a style as the escape codes of a printed line, and back
├── theme/painted.rs what prompts and lists paint, as lines for a host
```

with:

```markdown
├── theme/sgr.rs     a style as the escape codes of a printed line
```

In `docs/architecture.md`, replace:

```markdown
| `tui/forms.rs` | a command's form from its first question to the end of its work, also while the menu is over it. |
```

with:

```markdown
| `tui/job/receipt.rs` | what a command printed, until it has been read, and which keys leave it. |
```

In `docs/architecture.md`, replace:

```markdown
(`catalog`), the argument draft a command is built from (`draft`), dispatch and
its error recovery (`operation`), and the session-scoped overrides.
```

with:

```markdown
(`catalog`), the argument draft a command is built from (`draft`), the views
that show something without a question (`operation`), and the session-scoped
overrides.
```

In `docs/architecture.md`, replace:

```markdown
escape code. The summary, the pager, the numbered questions and the listings
make such lines themselves. The other prompts and the receipts still paint
text, because that is what they print when nothing hosts them, and `theme/painted.rs` turns it into lines
where it is handed over. It is the only reader of escape codes here, so when
the last of them makes lines, it goes.

Output goes the same way. `render::print` and `render::note` are the only two
places this tool writes, and both hand their lines to a host when one is
installed. Everything that used to `println!` or `eprintln!` now goes through
them.
```

with:

```markdown
escape code. Everything here makes such lines: a renderer never knows whether
they are drawn or printed, and escape codes are written in one place, where a
line goes to a stream. Nothing reads them back.

Output goes the same way. `render::print` and `render::note` are the only two
places this tool writes lines, with `print_text` and `note_text` for text
without a look. All of them hand their lines to a host when one is installed.
```

In `docs/architecture.md`, replace:

```markdown
| `avandar-tui-kit` (`charts`, `clap`, `document`, `tasks`, `term`, `tokio`, `widgets`) | Taking the terminal and giving it back, after a crash too, and waiting for a key or a whole paste. Running one read or check off the event loop, keeping the last good reading, and queuing what is typed ahead. Measuring, cutting and wrapping text in terminal cells. The palettes, and the look of the eleven roles every app has. Bars, sparklines, stripes, columns, line plots, the browsable table and receipt tables. The text of the pager. The table of the shell's keys, and which layer of the screen takes one. Dividing the screen, the borders of its panels, and the dashboard's tabs. The menus, and the rows of those that follow clap's commands. The numbered questions and the listings. The field an answer is typed into. The columns of a dial, and the keys that turn them. Forms: their views, and Back, Home and Cancel in them. Pinned to one commit. |
```

with:

```markdown
| `avandar-tui-kit` (`charts`, `clap`, `document`, `tasks`, `term`, `tokio`, `widgets`) | Taking the terminal and giving it back, after a crash too, and waiting for a key or a whole paste. Running one read or check off the event loop, keeping the last good reading, and queuing what is typed ahead. Measuring, cutting and wrapping text in terminal cells. The palettes, and the look of the eleven roles every app has. Bars, sparklines, stripes, columns, line plots, the browsable table and receipt tables. The text of the pager. The table of the shell's keys, and which layer of the screen takes one. Dividing the screen, the borders of its panels, and the dashboard's tabs. The menus, and the rows of those that follow clap's commands. The numbered questions and the listings. The field an answer is typed into. The columns of a dial, and the keys that turn them. Forms: their views, and Back, Home and Cancel in them. A command that is prepared, and what it says when it is done. Pinned to one commit. |
```

In `docs/architecture.md`, replace:

```markdown
views, which offer Back after output and an explicit Retry only after failure.
This follow-up menu holds static output on screen, replacing the separate pause.
```

with:

```markdown
views, and only one of those is offered again, after a failure. What a command
printed is held as a `ResultHold` of `avandar-tui-kit`: it opens on its first
line, scrolls with the pager's keys, and names its own keys on the row below.
```

In `docs/architecture.md`, replace:

```markdown
Writes and exports return through their ordinary completion flow; errors return
to navigation after a pause and cannot automatically replay a write.
```

with:

```markdown
A write or an export that fails keeps its reason on the screen the same way,
without another try: it may have written something.
```

In `docs/architecture.md`, replace:

```markdown
A prepared command owns its typed form and a consuming executor. Form input is
```

with:

```markdown
A prepared command is a `PreparedForm` of `avandar-tui-kit`: a typed form with
the work its answers start. While it is filled in and run it is a `FormSession`,
which gives that work away once. `commands/prepared/session.rs` adds this tool's
keys, clock and look. Form input is
```

In `docs/architecture.md`, replace:

```markdown
cannot reopen the draft or launch a new command from its menu. Forced quit
remains effective at this boundary.
```

with:

```markdown
cannot reopen the draft or launch a new command from its menu. The same happens
when a result comes on the screen: a key from before is no answer to it. Forced
quit remains effective at both.
```

In `docs/cli.md`, replace:

```markdown
Static read results stay visible with Back selected by default, without a
separate Continue prompt. Back from View logs or Foods List returns directly
to its parent menu; Back from the Edit/Delete entry picker returns to Home.
There is no second exit prompt or completion receipt after leaving a picker.
Empty results stay visible until Back. Entry details return to their listing,
retaining its filter and selection; Help topics return to their topic chooser. Enter
on a browsed food with no details leaves the list and selection in place. Trends
still asks for its required metric before displaying a chart. Failed views offer
Back and an explicit Retry; they never retry automatically.
Successful logging returns home; views return to their parent menu. Other static
results remain visible until Continue. Escape discards unfinished input and returns
to Home, including from a focused search. Failed writes return to
navigation after Continue and are never automatically retried. Bare nonterminal
invocations print help and exit successfully. Explicit commands keep their
scriptable behavior. Version is reported on the shell's status line rather than
by leaving the screen.
```

with:

```markdown
Every result stays visible until somebody leaves it, with its keys on one line
below it: Enter, or any key that goes back, returns to the menu it was opened
from, and Escape goes Home. A result that is longer than the panel opens on its
first line and scrolls with the arrows, Page Up and Page Down, Home and End. A
key that was typed before the result was there does not dismiss it. Back from
View logs or Foods List returns directly to its parent menu; Back from the
Edit/Delete entry picker returns to Home. There is no second exit prompt or
completion receipt after leaving a picker. Empty results stay visible too. Entry
details return to their listing, retaining its filter and selection; Help topics
return to their topic chooser. Enter on a browsed food with no details leaves
the list and selection in place. Trends still asks for its required metric
before displaying a chart. A view that failed is shown again when `r` is
pressed; nothing retries on its own. Successful logging returns home; views
return to their parent menu. Escape discards unfinished input and returns to
Home, including from a focused search. A write that failed is never offered
again. Bare nonterminal invocations print help and exit successfully. Explicit
commands keep their scriptable behavior. Version is reported on the shell's
status line rather than by leaving the screen.
```

In `docs/decisions.md`, replace:

```markdown
**Revisit when.** A receipt grows long enough to want scrolling, or a listing
short enough that a person misses the border. The first is the more likely, and
it is a `Listing` with a heading rather than a new renderer.
```

with:

```markdown
**Revisit when.** A listing is short enough that a person misses the border. A
receipt that is longer than the panel scrolls, like every other result in the
shell.
```

In `docs/decisions.md`, replace:

```markdown
**Decision.** Everything the shell draws for a command travels as styled
ratatui lines: a question's frames, its animation, what is printed, notices,
the summary and the pager. What still paints text is turned into lines in one
place, `theme/painted.rs`. The pager is a document of `avandar-tui-kit`.
```

with:

```markdown
**Decision.** Everything a command shows is styled ratatui lines, on its own as
in the shell: a question's frames, what is printed, notices, the summary and the
pager. Escape codes are written where a line goes to a stream, and nothing reads
them. The pager is a document of `avandar-tui-kit`.
```

In `docs/decisions.md`, replace:

```markdown
**Consequences.** What `h` prints is the same byte for byte: the comparison is
painted where it is printed. The prompts and the listings paint until their own
parts come from the toolkit, and then the reader of escape codes goes. The
pager keeps the line at the top in view when the panel changes its width, and
its row of keys ends in an ellipsis where the panel is too narrow for it.

**Revisit when.** Nothing paints text for a host any more.
```

with:

```markdown
**Consequences.** What `h` prints is the same byte for byte. A text of several
lines, such as the reason a file could not be read, is one row per line in the
shell. The pager keeps the line at the top in view when the panel changes its
width, and its row of keys ends in an ellipsis where the panel is too narrow for
it.

**Revisit when.** Something has to show the output of another program, which
does come with escape codes.
```

In `docs/decisions.md`, replace:

```markdown
open.
```

with:

```markdown
open.

## A result is read, not answered

**Decision.** What a command printed is held by the `ResultHold` of
`avandar-tui-kit`, with its keys on one line. The questions `Ready?` and `Anything
else?` are gone. A prepared command is the toolkit's `PreparedForm`, and the
`FormSession` around it gives its work away once. Which commands only read, and
may be offered again, stays a list of this tool's.

**Why.** Both questions had one sensible answer, and took rows from the result
they were about. A result longer than the panel showed only its end, and
the rest could not be reached. The code that made sure a write happens once was
a copy of what the toolkit now has.

**Consequences.** A result opens on its first line and scrolls. Keys that were
typed while the command worked are dropped when its result comes up, because an
extra Enter used to dismiss a receipt nobody had seen. Only `r`, pressed after
that, shows a view again, and the message of the first try goes when it does. A
view that a sign-in or a setup question came before ends like any other, where it
used to end as `Cancelled.`

**Revisit when.** A write can say for certain that it changed nothing, so that
another try would be safe.
```

In `docs/tui.md`, replace:

```markdown
instead, as styled lines rather than text with escape codes. Those two functions are the only places this tool writes output, which
is what makes that one change rather than fifty.
```

with:

```markdown
instead, as styled lines rather than text with escape codes. Those two functions
are the only places this tool writes output, which is what makes that one change
rather than fifty.

### 22. What a command said stays until it has been read

A receipt, a view and a failure all end the same way: the lines, and one muted
row of keys right below them, `Enter continue · Esc home`. There is no question to
answer, because "are you done reading" has one answer. A result that is longer
than the panel opens at its beginning, which is where it says what happened, and
the pager's keys reach every line.

A view that failed says `r retry · Enter back · Esc home`. Nothing else ever offers
to be done again: a write that failed may have written half of it. Only a fresh
press counts. A key that was held, or typed while the command was still working,
belongs to something that is over.
```

- [ ] **Step 2: Checks**

Run:

```sh
export RUSTUP_TOOLCHAIN=1.95.0
just check
cargo test --locked
cargo +1.88.0 check --locked --all-targets
python3 tests/support/piped_output.py "$BEFORE/huckleberry-cli" target/debug/huckleberry-cli
python3 tests/support/interactive_pty.py --scenario all
grep -rnE "painted_to_lines|theme::painted|tui::forms|OpenForm|OpenCommand|Anything else" src docs/*.md tests
```

Expected: everything passes, with 1,460 tests in all. The comparison ends in
`158 outputs compared, 0 different`, the journeys in `PTY checks passed`, and
the last command prints only the line of `docs/tui.md` that says there is no such
question. Fix what they report, then run all of them again. The journeys need
`CARGO_TARGET_DIR` unset, and reach no account and no network.

- [ ] **Step 3: Commit and push**

```sh
git add docs
git commit -m "docs: say what happens to a result"
git push -u origin HEAD
rm -r "$BEFORE"
```

The app has no checks that run on a branch, so step 2 is what counts. Landing
means that `feat/toolkit` holds these commits. The app's `main` does not move
and nothing is published.
