# `m4-huckleberry-background` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** a view and a question of huckleberry-cli look the way that suits the
background of the terminal, which is asked once. What is only printed asks
nothing and can be read on any background. This ends the app's engineering.

**Architecture:** `Keyboard` (`src/keyboard.rs`) is the toolkit's reader of keys
together with the theme that the terminal's answer gives. The shell, a view on
its own (`src/screen.rs`) and a question outside the shell (`TerminalGuard`) each
hold one, and hand it on to the next question of the run. In the shell, the host
of the questions knows the theme of the screen, and has a question drawn again
when it changes. No caller passes a theme to a question any more. A printed line
has the theme for a background that is not known.

**Tech Stack:** Rust edition 2024, ratatui 0.30, crossterm 0.29, tokio 1, and
`avandar-tui-kit` with the features it already has, from one commit.

**Repository:** `jpsyx/huckleberry-cli`, from the branch `feat/toolkit`. Every
path is relative to that repository.

**Specs:** [roadmap, M4](../specs/roadmap.md#m4-widgets-style),
[behavior that changes on purpose](../specs/roadmap.md#behavior-that-changes-on-purpose),
[the adoption](../specs/avandar-tui-widgets.md#huckleberry-cli) and
[an app's own look](../specs/avandar-tui-widgets.md#an-apps-own-look-kept-when-the-theme-is-rebuilt).

---

## Before you start

| Needs | Command | Expected |
| --- | --- | --- |
| `m12-huckleberry-prepared`, on `feat/toolkit` | `git fetch origin && git ls-tree --name-only origin/feat/toolkit src/tui/job/receipt.rs src/theme/painted.rs` | `src/tui/job/receipt.rs` alone |
| The toolkit's background query (`m3-term-input`), at the commit the app is pinned to | `cargo doc -p avandar-tui-term --no-deps && grep -c "request_background" target/doc/avandar_tui_term/input/struct.InputReader.html` | `1` or more |
| The app passes at its base | `git switch -c feat/toolkit-background origin/feat/toolkit && cargo test --locked` | 1,459 tests pass |
| The build from before the change | `cargo build && mkdir -p "$BEFORE" && cp target/debug/huckleberry-cli "$BEFORE/"`, after `export BEFORE="$(mktemp -d)"` | The copy is there, outside this repository |

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| One function makes the theme and adds the app's own two looks | `grep -n "with_own_look" src/theme.rs` | They have to be added wherever a theme is made, or a late answer drops them. |
| The full-screen views take their theme from `Theme::for_screen` | `grep -rn "for_screen" src` | A view that is not in Task 2 takes the theme of its `Screen`. |
| A question outside the shell opens `TerminalGuard` | `grep -rln "TerminalGuard::enter" src` | Another way in needs the same `Keyboard`. |
| Every question in the shell goes through `host::frame` or a `CommandSession` | `grep -rn "host::frame" src` | A frame that is not in Task 3 is drawn from the theme it is handed. |

## Interfaces

### Consumes

```rust
// avandar_tui_kit::term
pub struct BackgroundSettings { pub timeout: Duration, pub listen_window: Duration, /* .. */ }
impl<S: EventSource> InputReader<S> {
    pub fn with_source(source: S, settings: InputSettings) -> Self;
    pub fn next_event(&mut self, wait: Duration) -> Result<Option<Event>, TermError>;
    pub fn discard_pending(&mut self, is_kept: impl FnMut(&KeyEvent) -> bool) -> Result<bool, TermError>;
    pub fn request_background(&mut self, writer: &mut impl Write, settings: &BackgroundSettings) -> Result<Option<BackgroundColor>, TermError>;
    pub const fn take_late_background(&mut self) -> Option<BackgroundColor>;
}

// avandar_tui_kit::widgets::style
impl Theme { pub fn from_background(background: Option<Color>, is_color_disabled: bool) -> Self; }
```

### Produces

```rust
// src/keyboard.rs
pub struct Keyboard<S = CrosstermEvents> { /* private */ }
impl Keyboard {
    pub fn open(writer: &mut impl Write) -> Result<Self>;
    pub fn keep(self);
}
impl<S: EventSource> Keyboard<S> {
    pub const fn theme(&self) -> Theme;
    pub fn next_input(&mut self, wait: Duration) -> Result<Option<Input>>;
    pub fn discard_pending(&mut self, is_kept: impl FnMut(&KeyEvent) -> bool) -> Result<bool>;
}

// src/screen.rs
pub const UNHURRIED: Duration;
impl Screen {
    pub fn enter(purpose: &'static str) -> Result<Self>;
    pub fn draw(&mut self, draw: impl FnOnce(&mut Frame<'_>, Theme)) -> Result<()>;
    pub fn next_input(&mut self, wait: Duration) -> Result<Option<Input>>;
    pub fn leave(self) -> Result<()>;
}

// src/prompt/terminal.rs
impl TerminalGuard {
    pub fn enter() -> Result<Self>;
    pub const fn theme(&self) -> Theme;
    pub fn next_input(&mut self) -> Result<Option<Input>>;
    pub fn leave(self) -> Result<()>;
}

// src/prompt/host.rs
pub enum Reply { Input(Input), LookChanged, Shown }
pub fn theme() -> Theme;
pub fn set_theme(theme: Theme);
pub fn frame(to_lines: impl FnMut(Theme) -> Vec<Line<'static>>) -> Outcome<Input>;

// src/tui/job.rs and src/tui/shell.rs
impl Job { pub fn set_theme(&mut self, theme: Theme, now: f64); }
impl Shell { pub const fn theme(&self) -> Theme; }

// Without a theme now: prompt::{ask, ask_optional, ask_secret, confirm},
// prompt::select::{choose, choose_label}, prompt::flow::runner::{read, collect},
// summary::show, interactive::help
```

Gone: `Theme::for_screen` with the dark background it assumed,
`src/listing/screen.rs`, every use of `ratatui::init`, and
`Input::from_key_or_paste`.

## Files

This slice deletes `src/listing/screen.rs`.

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/keyboard.rs` | create | What is typed, and the look of the terminal it comes from |
| `src/screen.rs` | create | The whole screen, for a view on its own |
| `src/listing/screen.rs` | delete | The same for a list alone |
| `src/theme.rs`, `src/session.rs` | change | The theme of what is printed |
| `src/listing/mod.rs`, `src/listing/browser.rs`, `src/listing/paint.rs`, `src/listing/part.rs`, `src/prompt/flow/entry.rs`, `src/summary.rs`, `src/commands/dash.rs`, `src/tui/shell.rs`, `src/tui/mod.rs` | change | Views that are drawn in the theme of their screen |
| `src/prompt/terminal.rs`, `src/prompt/host.rs`, `src/prompt/mod.rs`, `src/prompt/field.rs`, `src/prompt/pager.rs`, `src/prompt/select/terminal.rs`, `src/prompt/flow/runner.rs`, `src/tui/job.rs`, `src/tui/state.rs` | change | Questions that do the same |
| `src/prompt/time.rs`, `src/setup/run.rs`, `src/tui/job/work.rs`, `src/interactive/*.rs`, `src/interactive/options/*.rs`, and the commands that ask | change | Their callers, which pass no theme |
| `src/prompt/tests.rs`, `tests/form_controls.rs`, `tests/form_viewers.rs`, `tests/support/interactive_pty.py`, `tests/support/prompt_driver.rs` | change | Tests |
| `docs/architecture.md`, `docs/cli.md`, `docs/dashboards.md`, `docs/decisions.md`, `docs/rules/cli-ux.md`, `docs/tui.md` | change | Who asks, and who never does |

What this slice covers of [the inventory](../inventory/huckleberry-cli.md): the
part of "Semantic theme" that was dark only, and the loop and the screen of
"Standalone dashboard loop". Task 4 checks every other entry.

## Rules for this slice

- **What only prints never asks.** `h now`, a receipt, a warning and a progress
  line write no query, change no input mode and read nothing. Keys that wait stay
  for whoever reads next.
- **What reads keys may ask**: a question outside the shell, and a full-screen
  view. All of a run ask once. A question or a view in the shell has the look of
  the shell.
- **At most 200 ms**, then the look for a background that is not known. An answer
  that is still valid paints a live view or question again, once, with its row
  and its answer so far. What is printed already never changes.
- **An answer is never a key**, and keys that come around it keep their order.
- **Where the terminal is dark, views and questions look as before**: the selected
  row in bold bright white, a warning in bold bright yellow.
- **A nonempty `NO_COLOR` skips the question.** Printed text stays plain. A view
  and a question then use bold, dim, underlined and reversed text only.
- **Each stream decides for itself**, as today: a pipe never gets an escape code,
  whatever the other stream is.
- **A pipe gets the same bytes** as before the slice, exit codes and what a
  command says without a terminal are the same, and a printed line differs only
  in its color codes.
- **This slice never goes to `main` before a person has judged the palettes.**
  Landing on `feat/toolkit` does not wait for that.

---

### Task 1: What is only printed

**Files:**

- Change: `src/theme.rs`, `src/session.rs`
- Test: `src/theme.rs`, `tests/support/interactive_pty.py`

- [ ] **Step 1: Write the failing tests**

The journey checks what a terminal gets, and that the keys that wait are still
there afterwards.

In `src/theme.rs`, replace:

```rust
    #[test]
    fn color_on_wraps_the_text_in_the_tones_code() {
```

with:

```rust
    #[test]
    fn what_is_printed_has_the_colors_that_read_on_any_background() {
        let printed = Theme::from_stream(true, None);
        assert_eq!(printed, Theme::from_background(None, false));
        for (tone, painted) in [
            (Tone::Value, "\x1b[1mhi\x1b[0m"),
            (Tone::Warning, "\x1b[33mhi\x1b[0m"),
        ] {
            assert_eq!(printed.paint_line(&printed.line(tone, "hi")), painted);
        }
    }

    #[test]
    fn color_on_wraps_the_text_in_the_tones_code() {
```

In `tests/support/interactive_pty.py`, replace:

```python
    def __init__(self, arguments, pipe_stdout=False):
```

with:

```python
    def __init__(self, arguments, pipe_stdout=False, color=False, typed=""):
```

In `tests/support/interactive_pty.py`, replace:

```python
        self.process = subprocess.Popen(
            arguments, stdin=self.slave, stdout=subprocess.PIPE if pipe_stdout else self.slave, stderr=self.slave,
            cwd=ROOT, env={**os.environ, "NO_COLOR": "1", "TERM": "xterm-256color"},
```

with:

```python
        self.send(typed)
        environment = {**os.environ, "NO_COLOR": "" if color else "1", "TERM": "xterm-256color"}
        self.process = subprocess.Popen(
            arguments, stdin=self.slave, stdout=subprocess.PIPE if pipe_stdout else self.slave, stderr=self.slave,
            cwd=ROOT, env=environment,
```

In `tests/support/interactive_pty.py`, replace:

```python

def run_on(arguments, terminal, no_color):
```

with:

```python

def printing():
    """What only prints asks the terminal nothing, leaves the keys that wait there, and has colors for any background."""
    subprocess.run(["cargo", "build", "-p", "huckleberry-cli"], cwd=ROOT, check=True, capture_output=True)
    with tempfile.TemporaryDirectory(prefix="h-printing-") as directory:
        app = [str(ROOT / "target/debug/huckleberry-cli"), "--config", str(pathlib.Path(directory) / "config.toml")]
        terminal = Terminal(app + ["config", "show"], color=True, typed="for the shell\n")
        try:
            terminal.expect("units")
            terminal.finish()
            assert b"\x1b]" not in terminal.transcript, "the terminal was asked something"
            assert not re.search(rb"\x1b\[[\d;]*9[0-7]m", terminal.transcript), "a color for a dark background only"
            assert re.search(rb"\x1b\[[\d;]+m", terminal.transcript), "no colors at all"
            assert select.select([terminal.slave], [], [], 5)[0], "the keys that waited are gone"
            assert os.read(terminal.slave, 100) == b"for the shell\n"
        finally:
            terminal.close()


def run_on(arguments, terminal, no_color):
```

In `tests/support/interactive_pty.py`, replace:

```python
    parser.add_argument("--scenario", choices=["prompts", "session", "streams", "all"], default="all")
```

with:

```python
    parser.add_argument("--scenario", choices=["prompts", "session", "streams", "printing", "all"], default="all")
```

In `tests/support/interactive_pty.py`, replace:

```python
        streams()
```

with:

```python
        streams()
    if args.scenario in ("printing", "all"):
        printing()
```

- [ ] **Step 2: Run them**

Run: `cargo test --lib theme::`

Expected: FAIL, in `what_is_printed_has_the_colors_that_read_on_any_background`.
The colors are those for a dark background.

- [ ] **Step 3: Give printed lines the theme for any background**

In the shell a command prints on the shell's screen, so there it has the shell's.

In `src/theme.rs`, replace:

```rust
//! that is not known, and for no color at all. This tool still assumes a dark
//! background, in [`ASSUMED_BACKGROUND`].
//!
//! Everything this tool says is a line of styled spans. A view and the shell draw
//! it as it is, and [`Theme::paint_line`] makes the text of it for a stream. Prompt colours follow stderr;
//! `Context::output_theme` gates stdout colours independently. A stream that is
//! not a terminal, or that has `NO_COLOR` set, stays plain.
```

with:

```rust
//! that is not known, and for no color at all. What is only printed never asks
//! the terminal which one it has, so it has the palette for a background that is
//! not known. A full-screen view still assumes a dark one, in
//! [`ASSUMED_BACKGROUND`].
//!
//! Everything this tool says is a line of styled spans. A view and the shell draw
//! it as it is, and [`Theme::paint_line`] makes the text of it for a stream.
//! What goes to stderr and what goes to stdout is colored independently: a
//! stream that is not a terminal, or that has `NO_COLOR` set, stays plain.
```

In `src/theme.rs`, replace:

```rust
/// The background every theme is made for, because nothing asks the terminal.
```

with:

```rust
/// The background a full-screen view is made for, because nothing asks the
/// terminal.
```

In `src/theme.rs`, replace:

```rust
    /// The theme for prompts and narration, which go to stderr.
```

with:

```rust
    /// The theme for narration, which goes to stderr.
```

In `src/theme.rs`, replace:

```rust
    /// and `NO_COLOR` is unset or empty.
```

with:

```rust
    /// and `NO_COLOR` is unset or empty.
    ///
    /// Nobody asks that terminal for its background. The answer would come with
    /// the keys, and a command that only prints leaves those to the shell it
    /// was started from.
```

In `src/theme.rs`, replace:

```rust
        Self::dark(is_terminal && !environment::is_color_disabled(no_color))
```

with:

```rust
        if is_terminal && !environment::is_color_disabled(no_color) {
            Self::from_background(None, false)
        } else {
            Self::dark(false)
        }
```

In `src/session.rs`, replace:

```rust
    /// The stdout palette, independently gated from stderr and NO_COLOR.
    #[must_use]
    pub fn output_theme(&self) -> Theme {
        Theme::for_stream(self.human_output())
```

with:

```rust
    /// The stdout palette, independently gated from stderr and `NO_COLOR`.
    ///
    /// In the shell it is the session's, which knows the background it draws on.
    #[must_use]
    pub fn output_theme(&self) -> Theme {
        let is_terminal = self.human_output();
        if is_terminal && crate::prompt::host::hosted() {
            return self.theme;
        }
        Theme::for_stream(is_terminal)
```

- [ ] **Step 4: Run the tests**

Run: `cargo test --lib theme:: && python3 tests/support/interactive_pty.py --scenario printing`

Expected: PASS, 23 tests, and `PTY checks passed`.

- [ ] **Step 5: Commit**

```sh
git add src tests
git commit -m "feat: print in colors that can be read on any background"
```

### Task 2: The full-screen views

**Files:**

- Create: `src/keyboard.rs`, `src/screen.rs`
- Delete: `src/listing/screen.rs`
- Change: `src/lib.rs`, `src/theme.rs`, `src/listing/*.rs`, `src/summary.rs`,
  `src/commands/dash.rs`, `src/prompt/flow/entry.rs`, `src/tui/shell.rs`,
  `src/tui/mod.rs`
- Test: `src/keyboard.rs`, `src/listing/browser.rs`,
  `tests/support/interactive_pty.py`

- [ ] **Step 1: Write the failing tests**

A script of events with their own clock stands for the terminal, so no test
waits. The journey opens every view on a terminal that is black, white, late or
silent.

In `src/lib.rs`, replace:

```rust
pub mod interactive;
```

with:

```rust
pub mod interactive;
pub(crate) mod keyboard;
```

Create `src/keyboard.rs`:

```rust
//! What somebody types at the terminal, and how this tool looks on it.
//!
//! A terminal says what its background is when it is asked, and its answer
//! arrives where the keys do. So only what reads keys may ask: a question and a
//! full-screen view. What is only printed never asks, because the keys that
//! arrive before the answer would be lost to whoever reads them next.
//!
//! All the questions of a run share one keyboard. It asks once, and it keeps
//! for the next question what was typed ahead and an answer that is still on
//! its way.

#[cfg(test)]
mod tests {
    use super::*;
    use avandar_tui_kit::term::input::InputSettings;
    use crossterm::event::{KeyCode, KeyModifiers};
    use std::collections::VecDeque;
    use std::io;

    /// A terminal whose events come at a time of their own, on its own clock.
    struct Script {
        started: Instant,
        elapsed: Duration,
        events: VecDeque<(Duration, Event)>,
    }

    impl EventSource for Script {
        fn poll(&mut self, wait: Duration) -> io::Result<bool> {
            let until = self.elapsed + wait;
            let event = self.events.front().map(|(at, _)| *at);
            let is_ready = event.is_some_and(|at| at <= until);
            self.elapsed = event
                .filter(|_| is_ready)
                .map_or(until, |at| at.max(self.elapsed));
            Ok(is_ready)
        }

        fn read(&mut self) -> io::Result<Event> {
            Ok(self.events.pop_front().expect("poll promised one").1)
        }

        fn now(&self) -> Instant {
            self.started + self.elapsed
        }
    }

    fn typed(at: u64, code: KeyCode, modifiers: KeyModifiers) -> (Duration, Event) {
        let key = KeyEvent::new(code, modifiers);
        (Duration::from_millis(at), Event::Key(key))
    }

    /// What a terminal answers, as the keys it arrives as.
    fn answer(at: u64, channel: &str) -> Vec<(Duration, Event)> {
        let color = format!("11;rgb:{channel}/{channel}/{channel}");
        let letters = color
            .chars()
            .map(|letter| typed(at, KeyCode::Char(letter), KeyModifiers::NONE));
        let mut events = vec![typed(at, KeyCode::Char(']'), KeyModifiers::ALT)];
        events.extend(letters);
        events.push(typed(at, KeyCode::Char('g'), KeyModifiers::CONTROL));
        events
    }

    fn letter(at: u64, letter: char) -> Vec<(Duration, Event)> {
        vec![typed(at, KeyCode::Char(letter), KeyModifiers::NONE)]
    }

    /// A keyboard on a terminal with these events, and what it was asked.
    fn ask(events: Vec<Vec<(Duration, Event)>>, is_disabled: bool) -> (Keyboard<Script>, Vec<u8>) {
        let source = Script {
            started: Instant::now(),
            elapsed: Duration::ZERO,
            events: events.into_iter().flatten().collect(),
        };
        let input = InputReader::with_source(source, InputSettings::default());
        let mut asked = Vec::new();
        let keyboard = Keyboard::ask(input, is_disabled, &mut asked).expect("a keyboard");
        (keyboard, asked)
    }

    /// The letters that arrive in the next `num_waits` waits.
    fn read(keyboard: &mut Keyboard<Script>, num_waits: usize) -> String {
        let inputs = (0..num_waits).filter_map(|_| {
            let input = keyboard.next_input(Duration::from_secs(1)).expect("input");
            match input? {
                Input::Key(key) => key.code.as_char(),
                Input::Pasted(text) => panic!("a paste: {text:?}"),
            }
        });
        inputs.collect()
    }

    fn look(red: u8) -> Theme {
        Theme::from_background(Some(Color::Rgb(red, red, red)), false)
    }

    #[test]
    fn a_terminal_that_answers_decides_the_look_and_keeps_every_key() {
        for (channel, theme) in [("0000", look(0)), ("ffff", look(255))] {
            let events = vec![letter(1, 'a'), answer(3, channel), letter(9, 'b')];
            let (mut keyboard, asked) = ask(events, false);
            assert_eq!(asked, avandar_tui_kit::term::colors::BACKGROUND_QUERY);
            assert_eq!(keyboard.theme(), theme);
            assert_eq!(read(&mut keyboard, 2), "ab");
        }
    }

    #[test]
    fn a_terminal_that_says_nothing_has_the_look_for_any_background() {
        let (mut keyboard, _) = ask(vec![letter(50, 'a'), letter(500, 'b')], false);
        let waited = keyboard.input.next_event(Duration::ZERO);
        assert!(matches!(waited, Ok(Some(_))), "what was typed meanwhile");
        assert_eq!(keyboard.theme(), Theme::from_background(None, false));
        assert_eq!(read(&mut keyboard, 1), "b", "one wait goes on until a key");
        assert_eq!(keyboard.theme(), Theme::from_background(None, false));
    }

    #[test]
    fn a_late_answer_changes_the_look_and_is_no_key() {
        let events = vec![letter(210, 'a'), answer(500, "ffff"), letter(510, 'b')];
        let (mut keyboard, _) = ask(events, false);
        assert_eq!(keyboard.theme(), Theme::from_background(None, false));
        assert_eq!(read(&mut keyboard, 1), "a");
        assert_eq!(keyboard.theme(), Theme::from_background(None, false));
        assert_eq!(read(&mut keyboard, 2), "b");
        assert_eq!(keyboard.theme(), look(255));
        assert!(keyboard.answers_until.is_none(), "nothing more is expected");
    }

    #[test]
    fn a_late_answer_is_seen_without_a_key() {
        let (mut keyboard, _) = ask(vec![answer(500, "0000")], false);
        let input = keyboard.next_input(Duration::from_secs(60 * 60));
        assert!(matches!(input, Ok(None)), "it says to draw again");
        assert_eq!(keyboard.theme(), look(0));
    }

    #[test]
    fn without_color_the_terminal_is_not_asked() {
        let (mut keyboard, asked) = ask(vec![letter(1, 'a')], true);
        assert!(asked.is_empty());
        assert_eq!(keyboard.theme(), Theme::from_background(None, true));
        assert_eq!(read(&mut keyboard, 1), "a");
    }
}
```

In `src/listing/browser.rs`, replace:

```rust
        let listing = Listing::new("Foods", "foods", &COLUMNS).rows(rows(12));
        let mut browser = listing.browser(Style::new(), true, HINTS);
```

with:

```rust
        let listing = Listing::new("Foods", "foods", &COLUMNS).rows(rows(12));
        let mut browser = listing.browser(|_| Style::new(), true, HINTS);
```

In `src/listing/browser.rs`, replace:

```rust
        listing.query(query).browser(Style::new(), false, HINTS)
```

with:

```rust
        listing.query(query).browser(|_| Style::new(), false, HINTS)
```

In `src/listing/browser.rs`, replace:

```rust

    /// The theme changes under an open list when a terminal says late that its
```

with:

```rust

    #[test]
    fn todays_heading_has_the_look_of_its_palette_also_when_it_changes() {
        let to_row = |day: &str| Row::new(day, [format!("food of {day}")]).group(day);
        let listing = Listing::new("Foods", "foods", &COLUMNS)
            .today(|day| day == "Sunday")
            .rows(["Sunday", "Monday"].map(to_row).to_vec());
        let browser = listing.browser(|theme| theme.style(Tone::Today), false, HINTS);
        for theme in every_theme() {
            let lines = browser.to_lines(Size::new(40, 10), theme);
            for (day, tone) in [("Sunday", Tone::Today), ("Monday", Tone::Heading)] {
                let mut lines = lines.iter();
                let heading = lines.find(|line| line.to_string() == day);
                let heading = heading.expect("a heading");
                let mut letters = heading.styled_graphemes(Style::new());
                assert!(
                    letters.all(|letter| letter.style == theme.style(tone)),
                    "{day}"
                );
            }
        }
    }

    /// The theme changes under an open list when a terminal says late that its
```

In `src/listing/browser.rs`, replace:

```rust
        let listing = Listing::new("Foods", "foods", &COLUMNS).rows(vec![refused]);
        let mut browser = listing.browser(Style::new(), true, HINTS);
```

with:

```rust
        let listing = Listing::new("Foods", "foods", &COLUMNS).rows(vec![refused]);
        let mut browser = listing.browser(|_| Style::new(), true, HINTS);
```

In `src/listing/browser.rs`, replace:

```rust
        let listing = Listing::new("Foods", "foods", &COLUMNS).rows(rows);
        let mut browser = listing.browser(Style::new(), true, HINTS);
```

with:

```rust
        let listing = Listing::new("Foods", "foods", &COLUMNS).rows(rows);
        let mut browser = listing.browser(|_| Style::new(), true, HINTS);
```

In `src/listing/browser.rs`, replace:

```rust
        let browser = listing.browser(Style::new(), true, HINTS);
```

with:

```rust
        let browser = listing.browser(|_| Style::new(), true, HINTS);
```

In `src/listing/mod.rs`, replace:

```rust
        let browser = listing.browser(Style::new(), true, HINTS);
```

with:

```rust
        let browser = listing.browser(|_| Style::new(), true, HINTS);
```

In `tests/support/interactive_pty.py`, replace:

```python
ROOT = pathlib.Path(__file__).resolve().parents[2]
```

with:

```python
ROOT = pathlib.Path(__file__).resolve().parents[2]


# What a program asks a terminal for its background with, and two answers.
BACKGROUND_QUERY = "\x1b]11;?\x07"
BLACK = "\x1b]11;rgb:0000/0000/0000\x07"
WHITE = "\x1b]11;rgb:ffff/ffff/ffff\x07"
```

In `tests/support/interactive_pty.py`, replace:

```python

    def receive(self):
```

with:

```python

    def wait_for(self, is_there):
        """Takes what the program writes until `is_there` says yes to what came since the last `expect`."""
        deadline = time.monotonic() + 15
        while not is_there(self.buffer):
            if time.monotonic() >= deadline:
                raise AssertionError(f"Timeout: {self.buffer[-4000:]!r}")
            self.receive()

    def receive(self):
```

In `tests/support/interactive_pty.py`, replace:

```python
        assert self.process.wait(timeout=10) == 0
```

with:

```python
        deadline = time.monotonic() + 15
        while self.process.poll() is None:
            assert time.monotonic() < deadline, f"the program does not end: {self.process.args}"
            self.receive()
        assert self.process.returncode == 0
```

In `tests/support/interactive_pty.py`, replace:

```python

def session():
```

with:

```python

def write_snapshot(directory):
    """A record of three made up entries, for a program that reads no account."""
    snapshot = pathlib.Path(directory) / "snapshot.json"
    pumps = [{"id": f"pump-{hours}", "start": time.time() - hours * 3600, "left_ml": 40.0, "right_ml": 35.0,
              "total_ml": 75.0, "duration_seconds": 900.0, "notes": None} for hours in (3, 2, 1)]
    snapshot.write_text(json.dumps({
        "version": 1, "fetched_at": time.time(), "timezone": "UTC", "days": 7,
        "child": {"cid": "synthetic", "name": "PTY Baby", "birthdate": None, "night_start_hour": 20, "morning_cutoff_hour": 7},
        "growth": None, "sleep": [], "feeds": [], "diapers": [], "pumps": pumps, "milestones": [], "live": {}, "notes": [],
    }))
    return snapshot


def session():
```

In `tests/support/interactive_pty.py`, replace:

```python
        snapshot = pathlib.Path(directory) / "snapshot.json"
        pumps = [{"id": f"pump-{hours}", "start": time.time() - hours * 3600, "left_ml": 40.0, "right_ml": 35.0,
                  "total_ml": 75.0, "duration_seconds": 900.0, "notes": None} for hours in (3, 2, 1)]
        snapshot.write_text(json.dumps({
            "version": 1, "fetched_at": time.time(), "timezone": "UTC", "days": 7,
            "child": {"cid": "synthetic", "name": "PTY Baby", "birthdate": None, "night_start_hour": 20, "morning_cutoff_hour": 7},
            "growth": None, "sleep": [], "feeds": [], "diapers": [], "pumps": pumps, "milestones": [], "live": {}, "notes": [],
        }))
```

with:

```python
        snapshot = write_snapshot(directory)
```

In `tests/support/interactive_pty.py`, replace:

```python
                    assert has_color == (allows and terminal == writes_to), f"NO_COLOR={no_color!r}, the terminal is {terminal}: {written[:200]!r}"
```

with:

```python
                    assert has_color == (allows and terminal == writes_to), f"NO_COLOR={no_color!r}, the terminal is {terminal}: {written[:200]!r}"


def find_palette(output):
    """The background that `output` was painted for: bright colors are for a dark one, and dim text for one nobody knows."""
    if re.search(rb"\x1b\[38;5;(9|1[0-5]);", output):
        return "dark"
    if b"\x1b[2m" in output:
        return "unknown"
    return "light" if b"\x1b[38;5;8;" in output else None


def views():
    """A full-screen view has the colors for its background, also when the terminal is late to say which one that is."""
    subprocess.run(["cargo", "build", "-p", "huckleberry-cli"], cwd=ROOT, check=True, capture_output=True)
    with tempfile.TemporaryDirectory(prefix="h-views-") as directory:
        config = pathlib.Path(directory) / "config.toml"
        config.write_text('day_mode = "discrete"\nday_start = "7:00"\nday_end = "20:00"\n')
        app = [str(ROOT / "target/debug/huckleberry-cli"), "--config", str(config), "--offline", str(write_snapshot(directory))]
        # Each with the last word of its last row, and the key that leaves it.
        for arguments, last_word, leaving in ((["log"], "leaves", "q"), (["summary"], "back", "q"), (["dash"], "screens", "q"), ([], "quit", "\x11")):
            for answer, palette in ((BLACK, "dark"), (WHITE, "light")):
                for is_late in (False, True):
                    view(app + arguments, last_word, leaving, answer, palette, is_late)
        terminal = Terminal(app + ["log"])
        try:
            terminal.expect("leaves")
            terminal.send("q")
            terminal.finish()
            assert BACKGROUND_QUERY.encode() not in terminal.transcript, "without color there is nothing to ask"
        finally:
            terminal.close()


def view(arguments, last_word, leaving, answer, palette, is_late):
    # An answer that is there before the question is in time on any machine.
    terminal = Terminal(arguments, color=True, typed="" if is_late else answer)
    try:
        terminal.expect(BACKGROUND_QUERY)
        terminal.expect(last_word)
        shown = find_palette(terminal.transcript)
        assert shown == ("unknown" if is_late else palette), f"{arguments} is painted for a background that is {shown}"
        if is_late:
            # Nobody types anything: the answer alone paints the view again.
            terminal.buffer = b""
            terminal.send(answer)
            terminal.wait_for(lambda output: find_palette(output) == palette)
        assert terminal.transcript.count(BACKGROUND_QUERY.encode()) == 1
        terminal.send(leaving)
        terminal.finish()
    finally:
        terminal.close()
```

In `tests/support/interactive_pty.py`, replace:

```python
    parser.add_argument("--scenario", choices=["prompts", "session", "streams", "printing", "all"], default="all")
```

with:

```python
    parser.add_argument("--scenario", choices=["prompts", "session", "streams", "printing", "views", "all"], default="all")
```

In `tests/support/interactive_pty.py`, replace:

```python
        printing()
```

with:

```python
        printing()
    if args.scenario in ("views", "all"):
        views()
```

- [ ] **Step 2: Run them**

Run: `cargo test --lib keyboard`

Expected: FAIL. It does not compile: `cannot find type 'Keyboard' in this scope`.

- [ ] **Step 3: Read keys and the answer in one place**

In `src/keyboard.rs`, replace:

```rust
//! its way.
```

with:

```rust
//! its way.

use std::io::Write;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result};
use avandar_tui_kit::term::{
    colors::BackgroundSettings,
    input::{CrosstermEvents, EventSource, InputReader},
};
use crossterm::event::{Event, KeyEvent, KeyEventKind};
use ratatui::style::Color;

use crate::prompt::host::Input;
use crate::theme::{self, Theme};

/// How long one wait lasts while the terminal can still answer late. A late
/// answer is seen between two waits.
const LATE_ANSWER_STEP: Duration = Duration::from_millis(100);

/// The keyboard between two questions.
static KEPT: Mutex<Option<Keyboard>> = Mutex::new(None);

/// Reads keys and whole pastes, and knows the theme of the terminal they come
/// from.
pub struct Keyboard<S = CrosstermEvents> {
    input: InputReader<S>,
    theme: Theme,
    /// Until when an answer that did not come in time is still one.
    answers_until: Option<Instant>,
}

impl Keyboard {
    /// The keyboard of this program's terminal, which has to be in raw mode.
    /// The first one of a run asks for the background, through `writer`.
    pub fn open(writer: &mut impl Write) -> Result<Self> {
        let kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner).take();
        kept.map_or_else(
            || Self::ask(InputReader::new(), theme::is_color_disabled(), writer),
            Ok,
        )
    }

    /// Leaves the keyboard for the next question of this run.
    pub fn keep(self) {
        *KEPT.lock().unwrap_or_else(PoisonError::into_inner) = Some(self);
    }
}

impl<S: EventSource> Keyboard<S> {
    /// Asks the terminal for its background and gives it a moment to answer.
    /// Without color there is nothing to ask.
    fn ask(
        mut input: InputReader<S>,
        is_color_disabled: bool,
        writer: &mut impl Write,
    ) -> Result<Self> {
        let settings = BackgroundSettings::default();
        let answers_until = Instant::now() + settings.listen_window;
        let background = if is_color_disabled {
            None
        } else {
            input
                .request_background(writer, &settings)
                .context("asking the terminal for its background")?
        };
        let is_still_expected = !is_color_disabled && background.is_none();
        Ok(Self {
            input,
            theme: Theme::from_background(background.map(Color::from), is_color_disabled),
            answers_until: is_still_expected.then_some(answers_until),
        })
    }

    /// How to look on this terminal, as far as it has said.
    pub const fn theme(&self) -> Theme {
        self.theme
    }

    /// Waits for a key or a whole paste. `None` says to draw again: the wait is
    /// over, the window has another size, or the theme may be another one.
    pub fn next_input(&mut self, wait: Duration) -> Result<Option<Input>> {
        let mut left = wait;
        loop {
            let step = self.to_step(left);
            let event = self.input.next_event(step);
            let event = event.context("waiting for a keystroke")?;
            left = left.saturating_sub(step);
            let has_new_look = self.take_late_answer();
            match event {
                Some(Event::Key(key)) if key.kind != KeyEventKind::Release => {
                    return Ok(Some(Input::Key(key)));
                }
                Some(Event::Paste(text)) => return Ok(Some(Input::Pasted(text))),
                Some(Event::Key(_)) | None if !has_new_look && !left.is_zero() => {}
                _ => return Ok(None),
            }
        }
    }

    /// The next part of a wait that has this long to go.
    fn to_step(&self, left: Duration) -> Duration {
        let is_answer_expected = |until| Instant::now() < until;
        if self.answers_until.is_some_and(is_answer_expected) {
            left.min(LATE_ANSWER_STEP)
        } else {
            left
        }
    }

    /// Looks the way a late answer says from now on. Whether there was one.
    fn take_late_answer(&mut self) -> bool {
        let Some(background) = self.input.take_late_background() else {
            return false;
        };
        self.theme = Theme::from_background(Some(background.into()), false);
        self.answers_until = None;
        true
    }

    /// Drops what is typed already, and says whether a key in it was one of
    /// those that `is_kept` names.
    pub fn discard_pending(&mut self, is_kept: impl FnMut(&KeyEvent) -> bool) -> Result<bool> {
        self.input
            .discard_pending(is_kept)
            .context("clearing pending input")
    }
}
```

- [ ] **Step 4: Take the screen for a view on its own**

The dashboard, the summary and the lists each took it in their own way.

In `src/lib.rs`, replace:

```rust
pub mod render;
```

with:

```rust
pub mod render;
pub(crate) mod screen;
```

Create `src/screen.rs`:

```rust
//! The whole screen, for a view on its own: a listing, a summary or the
//! dashboard, when a command runs outside the shell.
//!
//! In the shell and in a form a view hands its lines to whoever has the screen.
//! A command that runs by itself has nobody, so it takes the screen here.

use std::io::{Stdout, stdout};
use std::time::Duration;

use anyhow::{Context as _, Result};
use avandar_tui_kit::term::{
    guard::{TerminalGuard, TerminalSettings},
    panic::install_panic_hook,
    screen::ScreenChoice,
};
use ratatui::backend::CrosstermBackend;
use ratatui::{Frame, Terminal};

use crate::keyboard::Keyboard;
use crate::prompt::host::Input;
use crate::theme::Theme;

/// How long to wait where nothing changes by itself: until a key.
pub const UNHURRIED: Duration = Duration::from_secs(60 * 60);

/// Holds the screen while somebody looks at a view. Dropping it gives the
/// terminal back.
pub struct Screen {
    terminal: Terminal<CrosstermBackend<Stdout>>,
    guard: TerminalGuard,
    keyboard: Keyboard,
}

impl Screen {
    /// Takes the terminal that standard output is, for `purpose`.
    pub fn enter(purpose: &'static str) -> Result<Self> {
        install_panic_hook();
        let guard = TerminalGuard::enter(ScreenChoice::Stdout, &TerminalSettings::full_screen())
            .context(purpose)?;
        let terminal = Terminal::new(CrosstermBackend::new(stdout())).context(purpose)?;
        let keyboard = Keyboard::open(&mut stdout())?;
        Ok(Self {
            terminal,
            guard,
            keyboard,
        })
    }

    /// Draws one frame, in the look of this terminal.
    pub fn draw(&mut self, draw: impl FnOnce(&mut Frame<'_>, Theme)) -> Result<()> {
        let theme = self.keyboard.theme();
        self.terminal
            .draw(|frame| draw(frame, theme))
            .context("drawing the screen")?;
        Ok(())
    }

    /// Waits for a key or a whole paste. `None` says to draw again.
    pub fn next_input(&mut self, wait: Duration) -> Result<Option<Input>> {
        self.keyboard.next_input(wait)
    }

    /// Gives the terminal back, with a failure the caller can report.
    pub fn leave(mut self) -> Result<()> {
        self.keyboard.keep();
        self.guard.restore().context("restoring the terminal")
    }
}
```

Delete `src/listing/screen.rs`.

In `src/listing/mod.rs`, replace:

```rust
//! `browser` adds this tool's keys, `paint` the colour of a kind, and `screen`
//! the terminal of a listing on its own.
```

with:

```rust
//! `browser` adds this tool's keys, and `paint` the colour of a kind.
```

In `src/listing/mod.rs`, delete:

```rust
mod screen;
```

In `src/listing/mod.rs`, replace:

```rust
use ratatui::{style::Style, text::Line};
```

with:

```rust
use ratatui::{style::Style, text::Line, widgets::Paragraph};
```

In `src/listing/mod.rs`, replace:

```rust
use crate::render::format;
```

with:

```rust
use crate::render::format;
use crate::screen::{Screen, UNHURRIED};
```

In `src/listing/mod.rs`, delete:

```rust
use screen::Screen;
```

In `src/listing/mod.rs`, replace:

```rust
        let theme = Theme::for_screen().without_bold();
        let mut screen = Screen::enter()?;
        let chosen = self.browse(&mut screen, is_choosing, theme)?;
```

with:

```rust
        let mut screen = Screen::enter("opening the list")?;
        let chosen = self.browse(&mut screen, is_choosing)?;
```

In `src/listing/mod.rs`, replace:

```rust
    /// Somebody looking through the rows. `today` is the look of today's
    /// heading.
    pub(crate) fn browser(&self, today: Style, is_choosing: bool, hints: Hints) -> Browser {
```

with:

```rust
    /// Somebody looking through the rows. `today` gives the look of today's
    /// heading in a theme.
    pub(crate) fn browser(
        &self,
        today: fn(Theme) -> Style,
        is_choosing: bool,
        hints: Hints,
    ) -> Browser {
```

In `src/listing/mod.rs`, replace:

```rust
        Browser::new(self.to_part(today, answer), &self.rows, hints)
```

with:

```rust
        Browser::new(self.to_part(paint::TODAY, answer), &self.rows, today, hints)
```

In `src/listing/mod.rs`, replace:

```rust
        let today = theme.style(Tone::Today);
        let mut browser = self.browser(today, is_choosing, hints);
```

with:

```rust
        let mut browser = self.browser(|theme| theme.style(Tone::Today), is_choosing, hints);
```

In `src/listing/mod.rs`, replace:

```rust
    fn browse(
        &self,
        screen: &mut Screen,
        is_choosing: bool,
        theme: Theme,
    ) -> Result<Option<String>> {
```

with:

```rust
    fn browse(&self, screen: &mut Screen, is_choosing: bool) -> Result<Option<String>> {
```

In `src/listing/mod.rs`, replace:

```rust
        let today = theme.regular_style(Tone::Today);
        let mut browser = self.browser(today, is_choosing, hints);
        loop {
            screen.draw(&mut browser, theme)?;
            let key = match screen.next_input()? {
```

with:

```rust
        let today = |theme: Theme| theme.regular_style(Tone::Today);
        let mut browser = self.browser(today, is_choosing, hints);
        loop {
            screen.draw(|frame, theme| {
                let area = frame.area();
                browser.record_size(area.as_size());
                let lines = browser.to_lines(area.as_size(), theme.without_bold());
                frame.render_widget(Paragraph::new(lines), area);
            })?;
            let key = match screen.next_input(UNHURRIED)? {
```

In `src/listing/browser.rs`, replace:

```rust
use ratatui::layout::{Rect, Size};
```

with:

```rust
use ratatui::layout::{Rect, Size};
use ratatui::style::Style;
```

In `src/listing/browser.rs`, replace:

```rust
    tones: Vec<Option<Tone>>,
```

with:

```rust
    tones: Vec<Option<Tone>>,
    /// The look of today's heading.
    today: fn(Theme) -> Style,
```

In `src/listing/browser.rs`, replace:

```rust
    pub fn new(part: pick::Listing<String>, rows: &[Row], hints: Hints) -> Self {
```

with:

```rust
    pub fn new(
        part: pick::Listing<String>,
        rows: &[Row],
        today: fn(Theme) -> Style,
        hints: Hints,
    ) -> Self {
```

In `src/listing/browser.rs`, replace:

```rust
            tones: rows.iter().map(|row| row.tone).collect(),
```

with:

```rust
            tones: rows.iter().map(|row| row.tone).collect(),
            today,
```

In `src/listing/browser.rs`, replace:

```rust
        });
```

with:

```rust
        });
        paint::paint_today(&mut lines, (self.today)(theme));
```

In `src/listing/paint.rs`, replace:

```rust
pub const KIND: Style = Style::new().add_modifier(Modifier::HIDDEN);
```

with:

```rust
pub const KIND: Style = Style::new().add_modifier(Modifier::HIDDEN);

/// Marks today's heading until [`paint_today`] gives it its look, which is
/// another one as soon as the theme is. No role blinks.
pub const TODAY: Style = Style::new().add_modifier(Modifier::SLOW_BLINK);
```

In `src/listing/paint.rs`, replace:

```rust
        line.spans[cell].style = theme.style(tone).patch(band);
```

with:

```rust
        line.spans[cell].style = theme.style(tone).patch(band);
    }
}

/// Gives today's heading its look.
pub fn paint_today(lines: &mut [Line<'_>], today: Style) {
    for line in lines {
        if line.style.add_modifier.contains(Modifier::SLOW_BLINK) {
            line.style = today;
        }
```

In `src/listing/part.rs`, replace:

```rust
    /// heading, and `answer` says what Enter does on a row.
```

with:

```rust
    /// heading, or its mark, and `answer` says what Enter does on a row.
```

In `src/prompt/flow/entry.rs`, replace:

```rust
        let mut browser = listing.browser(Style::new(), true, HINTS);
```

with:

```rust
        let mut browser = listing.browser(|_| Style::new(), true, HINTS);
```

In `src/summary.rs`, delete:

```rust
use crossterm::event::{self, Event};
```

In `src/summary.rs`, replace:

```rust
    render::summary::view::{State, View},
```

with:

```rust
    render::summary::view::{State, View},
    screen::{Screen, UNHURRIED},
```

In `src/summary.rs`, replace:

```rust
    let mut terminal = ratatui::init();
    let outcome = browse(view, Theme::for_screen(), &mut terminal);
    ratatui::restore();
    outcome
```

with:

```rust
    let mut screen = Screen::enter("opening the summary")?;
    let outcome = browse(view, &mut screen);
    let left = screen.leave();
    outcome.and(left)
```

In `src/summary.rs`, replace:

```rust
fn browse(view: &View<'_>, theme: Theme, terminal: &mut ratatui::DefaultTerminal) -> Result<()> {
    let mut state = State::default();
    loop {
        terminal
            .draw(|frame| {
                let area = frame.area();
                let lines = view.table_lines(&mut state, (area.width, area.height), theme);
                frame.render_widget(Paragraph::new(lines), area);
                if state.is_comparing() {
                    let area = crate::tui::draw::summary::comparison_area(area);
                    let lines = view.lines(
                        &mut state,
                        (area.width.saturating_sub(2), area.height.saturating_sub(2)),
                        theme,
                    );
                    crate::tui::draw::summary::draw_comparison(frame, lines, theme);
                }
            })
            .context("drawing the summary")?;
        if let Event::Key(key) = event::read().context("reading summary navigation")?
```

with:

```rust
fn browse(view: &View<'_>, screen: &mut Screen) -> Result<()> {
    let mut state = State::default();
    loop {
        screen.draw(|frame, theme| {
            let area = frame.area();
            let lines = view.table_lines(&mut state, (area.width, area.height), theme);
            frame.render_widget(Paragraph::new(lines), area);
            if state.is_comparing() {
                let area = crate::tui::draw::summary::comparison_area(area);
                let lines = view.lines(
                    &mut state,
                    (area.width.saturating_sub(2), area.height.saturating_sub(2)),
                    theme,
                );
                crate::tui::draw::summary::draw_comparison(frame, lines, theme);
            }
        })?;
        if let Some(host::Input::Key(key)) = screen.next_input(UNHURRIED)?
```

In `src/commands/dash.rs`, replace:

```rust
use anyhow::{Context as _, Result, bail};
use crossterm::event::{Event, KeyEventKind};
```

with:

```rust
use anyhow::{Result, bail};
use crossterm::event::KeyEventKind;
```

In `src/commands/dash.rs`, replace:

```rust
use crate::session::Context;
use crate::theme::Theme;
```

with:

```rust
use crate::prompt::host::Input;
use crate::screen::Screen;
use crate::session::Context;
```

In `src/commands/dash.rs`, replace:

```rust
    // `ratatui::init` also installs a panic hook that restores the terminal,
    // so a panic leaves a usable shell behind rather than a raw-mode mess.
    let mut terminal = ratatui::init();
    let outcome = event_loop(context, &mut terminal, &mut state, units, every, window).await;
    ratatui::restore();
    outcome
```

with:

```rust
    let mut screen = Screen::enter("opening the dashboard")?;
    let outcome = event_loop(context, &mut screen, &mut state, units, every, window).await;
    let left = screen.leave();
    outcome.and(left)
```

In `src/commands/dash.rs`, replace:

```rust
    terminal: &mut ratatui::DefaultTerminal,
```

with:

```rust
    screen: &mut Screen,
```

In `src/commands/dash.rs`, replace:

```rust
    let theme = Theme::for_screen();
    let mut last_read = std::time::Instant::now();
    loop {
        terminal
            .draw(|frame| draw(frame, state, units, now_seconds(), theme))
            .context("drawing the dashboard")?;

        if crossterm::event::poll(TICK).context("waiting for a keystroke")?
            && let Event::Key(key) = crossterm::event::read().context("reading a keystroke")?
            // Windows reports both press and release; acting on both would
            // move two tabs for one keystroke.
```

with:

```rust
    let mut last_read = std::time::Instant::now();
    loop {
        screen.draw(|frame, theme| draw(frame, state, units, now_seconds(), theme))?;

        if let Some(Input::Key(key)) = screen.next_input(TICK)?
            // A held key moves one tab, and not one for every time it repeats.
```

In `src/commands/dash.rs`, replace:

```rust
            terminal
                .draw(|frame| draw(frame, state, units, now_seconds(), theme))
                .context("drawing the dashboard")?;
```

with:

```rust
            screen.draw(|frame, theme| draw(frame, state, units, now_seconds(), theme))?;
```

- [ ] **Step 5: Give the shell the same keyboard, and drop the assumed background**

In `src/tui/shell.rs`, delete:

```rust
    input::InputReader,
```

In `src/tui/shell.rs`, replace:

```rust
use crate::prompt::host::Input;
```

with:

```rust
use crate::keyboard::Keyboard;
use crate::prompt::host::Input;
use crate::theme::Theme;
```

In `src/tui/shell.rs`, replace:

```rust
    input: InputReader,
```

with:

```rust
    keyboard: Keyboard,
```

In `src/tui/shell.rs`, replace:

```rust
    /// Takes the screen, installing the panic hook first.
```

with:

```rust
    /// Takes the screen, installing the panic hook first, and asks the terminal
    /// for its background.
```

In `src/tui/shell.rs`, replace:

```rust
            .context("opening the full-screen menu")?;
        Ok(Self {
```

with:

```rust
            .context("opening the full-screen menu")?;
        let keyboard = Keyboard::open(&mut stderr())?;
        Ok(Self {
```

In `src/tui/shell.rs`, replace:

```rust
            input: InputReader::new(),
        })
```

with:

```rust
            keyboard,
        })
    }

    /// How to look on this terminal, as far as it has said. A late answer gives
    /// another theme.
    #[must_use]
    pub const fn theme(&self) -> Theme {
        self.keyboard.theme()
```

In `src/tui/shell.rs`, replace:

```rust
        let typed = self
            .input
            .next_input(wait)
            .context("waiting for a keystroke")?;
        Ok(typed.and_then(Input::from_key_or_paste))
```

with:

```rust
        self.keyboard.next_input(wait)
```

In `src/tui/shell.rs`, replace:

```rust
        self.input
            .discard_pending(|key| super::keys::forces_quit(*key))
            .context("clearing pending input")
```

with:

```rust
        self.keyboard
            .discard_pending(|key| super::keys::forces_quit(*key))
```

In `src/tui/mod.rs`, replace:

```rust
    app.theme = Theme::for_screen();
    let mut shell = Shell::enter()?;
```

with:

```rust
    let mut shell = Shell::enter()?;
    app.theme = shell.theme();
```

In `src/tui/mod.rs`, replace:

```rust
/// Draws the screen with whatever runs in it.
```

with:

```rust
/// Draws the screen with whatever runs in it, in the look of the terminal.
```

In `src/tui/mod.rs`, replace:

```rust
) -> Result<bool> {
```

with:

```rust
) -> Result<bool> {
    app.theme = shell.theme();
```

In `src/theme.rs`, replace:

```rust
//! that is not known, and for no color at all. What is only printed never asks
//! the terminal which one it has, so it has the palette for a background that is
//! not known. A full-screen view still assumes a dark one, in
//! [`ASSUMED_BACKGROUND`].
```

with:

```rust
//! that is not known, and for no color at all. A question and a full-screen
//! view ask the terminal which one it has, in [`crate::keyboard`]. What is only
//! printed never asks, and has the palette for a background that is not known.
```

In `src/theme.rs`, delete:

```rust

/// The background a full-screen view is made for, because nothing asks the
/// terminal.
const ASSUMED_BACKGROUND: Color = Color::Rgb(0, 0, 0);
```

In `src/theme.rs`, delete:

```rust
    /// The theme for a full-screen view. With `NO_COLOR` it still has bold,
    /// dim and reversed text, which is how the row under the cursor shows.
    #[must_use]
    pub fn for_screen() -> Self {
        Self::from_background(Some(ASSUMED_BACKGROUND), is_color_disabled())
    }

```

In `src/theme.rs`, replace:

```rust
fn is_color_disabled() -> bool {
```

with:

```rust
pub(crate) fn is_color_disabled() -> bool {
```

- [ ] **Step 6: Run the tests**

Run: `cargo test --lib && python3 tests/support/interactive_pty.py --scenario views`

Expected: PASS, 1,055 tests, and `PTY checks passed`.

- [ ] **Step 7: Commit**

```sh
git add src tests
git commit -m "feat: ask the terminal for its background before a view is drawn"
```

### Task 3: The questions

**Files:**

- Change: `src/prompt/*.rs`, `src/prompt/select/terminal.rs`,
  `src/prompt/flow/runner.rs`, `src/listing/mod.rs`, `src/summary.rs`,
  `src/session.rs`, `src/tui/job.rs`, `src/tui/job/work.rs`, `src/tui/mod.rs`,
  `src/tui/state.rs`, and every caller of a question
- Test: `src/prompt/host.rs`, `src/tui/job.rs`, `src/prompt/tests.rs`,
  `tests/form_viewers.rs`, `tests/support/interactive_pty.py`,
  `tests/support/prompt_driver.rs`

- [ ] **Step 1: Write the failing tests**

In `src/prompt/host.rs`, replace:

```rust
    use ratatui::text::Span;
```

with:

```rust
    use ratatui::{style::Color, text::Span};
```

In `src/prompt/host.rs`, replace:

```rust
        crate::prompt::select::choose_label("Pick one", &labels, 0, Theme::dark(false))
```

with:

```rust
        crate::prompt::select::choose_label("Pick one", &labels, 0)
```

In `src/prompt/host.rs`, replace:

```rust

        assert_eq!(asking.join().expect("the menu ends").expect("a row"), 1);
```

with:

```rust

        assert_eq!(asking.join().expect("the menu ends").expect("a row"), 1);
        remove();
    }

    #[test]
    fn a_question_is_drawn_again_when_the_screen_gets_another_look() {
        let _serial = one_at_a_time();
        let channel = install();
        let [dark, light] = [0, 255].map(|channel| {
            let background = Color::Rgb(channel, channel, channel);
            Theme::from_background(Some(background), false)
        });
        set_theme(dark);
        let asking = std::thread::spawn(pick_one);
        let next_frame = || {
            let (request, reply) = channel.requests.recv().expect("a frame");
            let Request::Frame(lines) = request else {
                panic!("a menu asks for a frame");
            };
            let question = lines[0].spans[0].style;
            let texts: Vec<String> = lines.iter().map(ToString::to_string).collect();
            (question, texts, reply)
        };
        let press = |code| Reply::Input(Input::Key(KeyEvent::from(code)));

        let (question, _, reply) = next_frame();
        assert_eq!(question, dark.style(Tone::Prompt));
        reply.send(press(KeyCode::Down)).expect("listening");
        let (_, moved, reply) = next_frame();
        set_theme(light);
        reply.send(Reply::LookChanged).expect("listening");
        let (question, texts, reply) = next_frame();
        assert_eq!(question, light.style(Tone::Prompt));
        assert_eq!(texts, moved, "the same row is still marked");
        reply.send(press(KeyCode::Enter)).expect("listening");
        assert_eq!(asking.join().expect("the menu ends").expect("a row"), 1);
```

In `src/prompt/host.rs`, replace:

```rust
        let asking = std::thread::spawn(|| [frame(Vec::new()), frame(Vec::new())]);
```

with:

```rust
        let asking = std::thread::spawn(|| [(); 2].map(|()| frame(|_| Vec::new())));
```

In `src/prompt/tests.rs`, delete:

```rust
    use crate::theme::Theme;
```

In `src/prompt/tests.rs`, replace:

```rust
    fn the_field_is_shown_rather_than_a_menu_of_skip_and_enter_text() {
        let _serial = host::one_at_a_time();
        let channel = host::install();
        let asking = std::thread::spawn(|| ask_optional(&notes(), Theme::dark(false)));

        let (lines, reply) = frame(&channel);
```

with:

```rust
    fn the_field_is_shown_rather_than_a_menu_of_skip_and_enter_text() {
        let _serial = host::one_at_a_time();
        let channel = host::install();
        let asking = std::thread::spawn(|| ask_optional(&notes()));

        let (lines, reply) = frame(&channel);
```

In `src/prompt/tests.rs`, replace:

```rust
        let _serial = host::one_at_a_time();
        let channel = host::install();
        let asking = std::thread::spawn(|| ask_optional(&notes(), Theme::dark(false)));

        for code in "wasd WASD"
```

with:

```rust
        let _serial = host::one_at_a_time();
        let channel = host::install();
        let asking = std::thread::spawn(|| ask_optional(&notes()));

        for code in "wasd WASD"
```

In `src/prompt/tests.rs`, replace:

```rust
    fn the_field_says_that_leaving_it_empty_skips() {
        let _serial = host::one_at_a_time();
        let channel = host::install();
        let asking = std::thread::spawn(|| ask_optional(&notes(), Theme::dark(false)));

        let (lines, reply) = frame(&channel);
```

with:

```rust
    fn the_field_says_that_leaving_it_empty_skips() {
        let _serial = host::one_at_a_time();
        let channel = host::install();
        let asking = std::thread::spawn(|| ask_optional(&notes()));

        let (lines, reply) = frame(&channel);
```

In `src/tui/job.rs`, replace:

```rust
    fn start_command() -> Job {
```

with:

```rust
    pub(super) fn start_command() -> Job {
```

In `src/tui/job.rs`, replace:

```rust
    fn start_form() -> Job {
```

with:

```rust
    pub(super) fn start_form() -> Job {
```

In `src/tui/job.rs`, replace:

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

/// A terminal that says late what its background is.
#[cfg(test)]
mod looks {
    use super::escapes::{start_command, start_form};
    use super::*;
    use crossterm::event::KeyEvent;
    use ratatui::style::Color;
    use std::time::{Duration, Instant};

    const PANEL: Size = Size::new(80, 40);

    /// What a job draws once it draws something that `is_there` says yes to.
    fn wait_for(job: &mut Job, is_there: impl Fn(&[Line<'static>]) -> bool) -> Vec<Line<'static>> {
        let started = Instant::now();
        loop {
            job.collect(0.0);
            let lines = job.visible(PANEL);
            if is_there(&lines) {
                return lines;
            }
            assert!(started.elapsed() < Duration::from_secs(10), "{lines:?}");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn has(text: &str) -> impl Fn(&[Line<'static>]) -> bool {
        move |lines| lines.iter().any(|line| line.to_string().contains(text))
    }

    /// A list with a search in it, before and after the terminal has answered.
    fn search(mut job: Job, light: Theme) -> [Vec<Line<'static>>; 2] {
        wait_for(&mut job, has("2 entries"));
        for letter in ['/', 'e', 'a'] {
            job.feed(Input::Key(KeyEvent::from(KeyCode::Char(letter))), 0.0);
        }
        let before = wait_for(&mut job, has("/ea"));
        job.set_theme(light, 0.0);
        let after = wait_for(&mut job, |lines| lines != before);
        [before, after]
    }

    #[test]
    fn a_question_gets_the_new_look_with_what_was_typed_at_it() {
        let _serial = host::one_at_a_time();
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .build()
            .expect("a runtime");
        let _entered = runtime.enter();
        let light = Theme::from_background(Some(Color::Rgb(255, 255, 255)), false);
        for start in [start_command, start_form] {
            let [before, after] = search(start(), light);
            let to_text = |lines: &[Line<'static>]| -> Vec<String> {
                lines.iter().map(ToString::to_string).collect()
            };
            assert_eq!(to_text(&after), to_text(&before));
            let has_muted_words = after
                .iter()
                .flat_map(|line| &line.spans)
                .any(|span| span.style == light.style(crate::theme::Tone::Muted));
            assert!(has_muted_words, "{after:?}");
        }
    }
}
```

In `tests/form_viewers.rs`, replace:

```rust
        || interactive::help(THEME),
```

with:

```rust
        interactive::help,
```

In `tests/form_viewers.rs`, replace:

```rust
    app::summary::show(
        &app::render::summary::view::View {
            is_hosted: true,
            rows: &rows,
            dataset: &dataset,
            calendar: &calendar,
            units: app::cli::Units::Ml,
            now: 10000.0,
            coverage: (0.0, 10000.0),
        },
        THEME,
    )
```

with:

```rust
    app::summary::show(&app::render::summary::view::View {
        is_hosted: true,
        rows: &rows,
        dataset: &dataset,
        calendar: &calendar,
        units: app::cli::Units::Ml,
        now: 10000.0,
        coverage: (0.0, 10000.0),
    })
```

The journey asks a menu, a field, a form and a question in the shell. Without
color the row of a question is reversed now, so two older journeys read the text
without its escape codes.

In `tests/support/interactive_pty.py`, replace:

```python
    def finish(self):
```

with:

```python
    def finish(self, code=0):
```

In `tests/support/interactive_pty.py`, replace:

```python
        assert self.process.returncode == 0
```

with:

```python
        assert self.process.returncode == code, f"{self.process.args} ended with {self.process.returncode}"
```

In `tests/support/interactive_pty.py`, replace:

```python

def prompts():
```

with:

```python

def build_driver(directory):
    driver = str(pathlib.Path(directory) / "prompt-driver")
    tokio = max(glob.glob(str(ROOT / "target/debug/deps/libtokio-*.rlib")), key=os.path.getmtime)
    anyhow = max(glob.glob(str(ROOT / "target/debug/deps/libanyhow-*.rlib")), key=os.path.getmtime)
    subprocess.run([
        "rustc", "--edition=2024", "tests/support/prompt_driver.rs", "-o", driver,
        "-L", "dependency=target/debug/deps", "--extern", "app=target/debug/libapp.rlib",
        "--extern", f"anyhow={anyhow}", "--extern", f"tokio={tokio}",
    ], cwd=ROOT, check=True, capture_output=True)
    return driver


def prompts():
```

In `tests/support/interactive_pty.py`, replace:

```python
        driver = str(pathlib.Path(directory) / "prompt-driver")
        tokio = max(glob.glob(str(ROOT / "target/debug/deps/libtokio-*.rlib")), key=os.path.getmtime)
        anyhow = max(glob.glob(str(ROOT / "target/debug/deps/libanyhow-*.rlib")), key=os.path.getmtime)
        subprocess.run([
            "rustc", "--edition=2024", "tests/support/prompt_driver.rs", "-o", driver,
            "-L", "dependency=target/debug/deps", "--extern", "app=target/debug/libapp.rlib",
            "--extern", f"anyhow={anyhow}", "--extern", f"tokio={tokio}",
        ], cwd=ROOT, check=True, capture_output=True)
```

with:

```python
        driver = build_driver(directory)
```

In `tests/support/interactive_pty.py`, replace:

```python
            terminal.expect("> 1.")
```

with:

```python
            terminal.wait_for(lambda output: "> 1." in to_text(output))
```

In `tests/support/interactive_pty.py`, replace:

```python
                    terminal.expect("stop\r\n")
```

with:

```python
                    terminal.expect("stop\x1b[0m\r\n")
```

In `tests/support/interactive_pty.py`, replace:

```python
    if re.search(rb"\x1b\[38;5;(9|1[0-5]);", output):
```

with:

```python
    if re.search(rb"\x1b\[(?:38;5;(?:9|1[0-5]);|(?:\d+;)*9[1-7]m)", output):
```

In `tests/support/interactive_pty.py`, replace:

```python
    return "light" if b"\x1b[38;5;8;" in output else None
```

with:

```python
    return "light" if b"\x1b[38;5;8;" in output or b"\x1b[90m" in output else None
```

In `tests/support/interactive_pty.py`, replace:

```python
            assert BACKGROUND_QUERY.encode() not in terminal.transcript, "without color there is nothing to ask"
        finally:
            terminal.close()


```

with:

```python
            assert BACKGROUND_QUERY.encode() not in terminal.transcript, "without color there is nothing to ask"
        finally:
            terminal.close()


def questions():
    """A question has the colors for its background, and all of a run ask once. A late answer changes only its look."""
    subprocess.run(["cargo", "build", "-p", "huckleberry-cli"], cwd=ROOT, check=True, capture_output=True)
    with tempfile.TemporaryDirectory(prefix="h-questions-") as directory:
        driver = build_driver(directory)
        app = [str(ROOT / "target/debug/huckleberry-cli"), "--config", str(pathlib.Path(directory) / "config.toml")]
        several = [("Choose answer", "\r"), ("Optional note", "\r"), ("Enter time", "now\r"), ("Choose answer", "\r"), ("AFTER=no", None)]
        # A menu and what comes after it, a field, a form, and a field in the shell: each with a key,
        # what the question shows then, what is typed from there, and the exit code.
        for arguments, keys, shown, steps, code in (
            ([driver], "1", "> 1. Yes", several, 0),
            ([driver, "cancel_text"], "draft", "> draft", [("draft", "\x03"), ("CANCELLED", None)], 0),
            (app + ["config", "set"], "4", ">  4. units", [("units", "\x03")], 1),
            (app, "k", "> k", [("> k", "\x11")], 0),
        ):
            for answer, palette in ((BLACK, "dark"), (WHITE, "light")):
                question(arguments, keys, shown, steps, code, answer, palette)
            question(arguments, keys, shown, steps, code, None, "unknown")
        terminal = Terminal([driver])
        try:
            walk(terminal, several)
            assert BACKGROUND_QUERY.encode() not in terminal.transcript, "without color there is nothing to ask"
            assert not re.search(rb"\x1b\[(?:\d+;)*(?:3[0-8]|9[0-7])[;m]", terminal.transcript), "a color"
        finally:
            terminal.close()


def question(arguments, keys, shown, steps, code, answer, palette):
    """Asks with the answer already there, with one that comes late, and with none."""
    for is_late in (False, True) if answer else (True,):
        terminal = Terminal(arguments, color=True, typed="" if is_late else answer)
        try:
            terminal.expect(BACKGROUND_QUERY)
            terminal.send(keys)
            wait_for_look(terminal, shown, "unknown" if is_late else palette)
            assert is_late or b"\x1b[2m" not in terminal.transcript, f"{arguments} is painted before it takes the answer"
            if is_late and answer:
                terminal.send(answer)
                wait_for_look(terminal, shown, palette)
            walk(terminal, steps, code, palette)
            assert terminal.transcript.count(BACKGROUND_QUERY.encode()) == 1
        finally:
            terminal.close()


def wait_for_look(terminal, shown, palette):
    """Waits until `shown` is there, painted for a background that is `palette`."""
    if b"\x1b[?1049h" not in terminal.transcript:
        terminal.wait_for(lambda output: shown in to_text(to_last_frame(output)) and find_palette(to_last_frame(output)) == palette)
        return
    # A program with the whole screen paints only what changes, so what is shown can
    # come in pieces. A new size paints everything.
    terminal.wait_until_read()
    deadline = time.monotonic() + 15
    while True:
        ui(terminal, shown)
        found = find_palette(to_last_frame(terminal.buffer))
        if found == palette:
            return
        assert time.monotonic() < deadline, f"{shown!r} is painted for a background that is {found}, not {palette}"


def walk(terminal, steps, code=0, palette=None):
    """Waits for each text and types what comes after it, until the program ends. With a palette the first is there."""
    for index, (text, keys) in enumerate(steps):
        if index or not palette:
            wanted = palette if keys else None
            terminal.wait_for(lambda output: text in to_text(output) and wanted in (None, find_palette(to_last_frame(output))))
        terminal.buffer = b""
        if keys:
            terminal.send(keys)
    terminal.finish(code)


def to_last_frame(output):
    """What `output` has from the last time that a whole screen or a question was cleared."""
    return re.split(rb"\x1b\[2?J", output)[-1]


def to_text(output):
    return re.sub(rb"\x1b\[[0-?]*[ -/]*[@-~]", b"", output).decode("utf-8", errors="replace")


```

In `tests/support/interactive_pty.py`, replace:

```python
    parser.add_argument("--scenario", choices=["prompts", "session", "streams", "printing", "views", "all"], default="all")
```

with:

```python
    parser.add_argument("--scenario", choices=["prompts", "session", "streams", "printing", "views", "questions", "all"], default="all")
```

In `tests/support/interactive_pty.py`, replace:

```python
        views()
```

with:

```python
        views()
    if args.scenario in ("questions", "all"):
        questions()
```

In `tests/support/prompt_driver.rs`, replace:

```rust
        println!("INTERRUPTED");
        println!("AFTER={}", prompt::ask(&question, theme)?);
```

with:

```rust
        println!("INTERRUPTED");
        println!("AFTER={}", prompt::ask(&question)?);
```

In `tests/support/prompt_driver.rs`, replace:

```rust
        println!("KEPT={:?}", prompt::ask_optional(&question, theme)?);
        println!("CLEARED={:?}", prompt::ask_optional(&question, theme)?);
```

with:

```rust
        println!("KEPT={:?}", prompt::ask_optional(&question)?);
        println!("CLEARED={:?}", prompt::ask_optional(&question)?);
```

In `tests/support/prompt_driver.rs`, replace:

```rust
                    .with_choices(choices.clone()),
                theme
```

with:

```rust
                    .with_choices(choices.clone())
```

In `tests/support/prompt_driver.rs`, replace:

```rust
        let secret = prompt::ask_secret(
            &Question::new("secret", "Secret input").with_flag("--password"),
            theme,
        )?;
```

with:

```rust
        let secret =
            prompt::ask_secret(&Question::new("secret", "Secret input").with_flag("--password"))?;
```

In `tests/support/prompt_driver.rs`, replace:

```rust
            &Question::new("text", "Text to cancel").with_flag("--text"),
            theme,
```

with:

```rust
            &Question::new("text", "Text to cancel")
                .with_flag("--text")
                .with_help("Ctrl+C leaves it"),
```

In `tests/support/prompt_driver.rs`, replace:

```rust
        let result = prompt::ask(&question, theme);
```

with:

```rust
        let result = prompt::ask(&question);
```

In `tests/support/prompt_driver.rs`, replace:

```rust
        println!("CHOICE={}", prompt::ask(&question, theme)?);
```

with:

```rust
        println!("CHOICE={}", prompt::ask(&question)?);
```

In `tests/support/prompt_driver.rs`, replace:

```rust
        println!("NOTE={:?}", prompt::ask_optional(&optional, theme)?);
```

with:

```rust
        println!("NOTE={:?}", prompt::ask_optional(&optional)?);
```

In `tests/support/prompt_driver.rs`, replace:

```rust
                &Question::new("time", "Enter time").with_flag("--at"),
                theme
            )?
        );
        println!("AFTER={}", prompt::ask(&question, theme)?);
```

with:

```rust
                &Question::new("time", "Enter time")
                    .with_flag("--at")
                    .with_help("E.g. now")
            )?
        );
        println!("AFTER={}", prompt::ask(&question)?);
```

- [ ] **Step 2: Run them**

Run: `cargo test --lib hosting`

Expected: FAIL. It does not compile: `cannot find function 'set_theme' in this
scope` is among the errors.

- [ ] **Step 3: Ask on a terminal with the shared keyboard**

In `src/prompt/terminal.rs`, replace:

```rust
use super::host::Input;
```

with:

```rust
use super::host::Input;
use crate::{keyboard::Keyboard, screen::UNHURRIED, theme::Theme};
```

In `src/prompt/terminal.rs`, replace:

```rust
    input::InputReader,
    screen::ScreenChoice,
};
use core::time::Duration;

/// How long one wait lasts before it starts again.
///
/// A prompt has no clock of its own to keep, so nothing depends on this: it
/// only has to be long enough that nobody sees the redraw.
const UNHURRIED: Duration = Duration::from_secs(60 * 60);
```

with:

```rust
    screen::ScreenChoice,
};
use std::io::stderr;
```

In `src/prompt/terminal.rs`, replace:

```rust
    input: InputReader,
```

with:

```rust
    keyboard: Keyboard,
```

In `src/prompt/terminal.rs`, replace:

```rust
    /// Enables raw input without entering an alternate screen.
```

with:

```rust
    /// Enables raw input without entering an alternate screen. The first prompt
    /// of a run asks the terminal for its background.
```

In `src/prompt/terminal.rs`, replace:

```rust
        Ok(Self {
            session,
            input: InputReader::new(),
        })
```

with:

```rust
        let keyboard = Keyboard::open(&mut stderr())?;
        Ok(Self { session, keyboard })
    }

    /// How to look on this terminal, as far as it has said. A late answer gives
    /// another theme.
    #[must_use]
    pub const fn theme(&self) -> Theme {
        self.keyboard.theme()
```

In `src/prompt/terminal.rs`, replace:

```rust
    /// what a resize asks for.
    pub fn next_input(&mut self) -> Result<Option<Input>> {
        let typed = self
            .input
            .next_input(UNHURRIED)
            .context("reading an answer")?;
        Ok(typed.and_then(Input::from_key_or_paste))
```

with:

```rust
    /// what a resize and another theme ask for.
    pub fn next_input(&mut self) -> Result<Option<Input>> {
        self.keyboard.next_input(UNHURRIED)
```

In `src/prompt/terminal.rs`, replace:

```rust
    pub fn restore(&mut self) -> Result<()> {
```

with:

```rust
    pub fn leave(mut self) -> Result<()> {
        self.keyboard.keep();
```

In `src/prompt/mod.rs`, replace:

```rust
use crate::theme::{Theme, Tone};
```

with:

```rust
use crate::theme::Tone;
```

In `src/prompt/mod.rs`, replace:

```rust
pub fn ask(question: &Question, theme: Theme) -> Result<String> {
```

with:

```rust
pub fn ask(question: &Question) -> Result<String> {
```

In `src/prompt/mod.rs`, replace:

```rust
        return match choose_answer(question, theme)? {
```

with:

```rust
        return match choose_answer(question)? {
```

In `src/prompt/mod.rs`, replace:

```rust
        let typed = field::read(Field::from_question(question), theme)?.into_result()?;
```

with:

```rust
        let typed = field::read(Field::from_question(question))?.into_result()?;
```

In `src/prompt/mod.rs`, replace:

```rust
        }
```

with:

```rust
        }
        let theme = host::theme();
```

In `src/prompt/mod.rs`, replace:

```rust
fn choose_answer(question: &Question, theme: Theme) -> Result<QuestionAnswer> {
    let (rows, default) = (menu_rows(question), question.default_row());
    select::choose(&question.label, rows, default, theme)
```

with:

```rust
fn choose_answer(question: &Question) -> Result<QuestionAnswer> {
    let (rows, default) = (menu_rows(question), question.default_row());
    select::choose(&question.label, rows, default)
```

In `src/prompt/mod.rs`, replace:

```rust
pub fn ask_optional(question: &Question, theme: Theme) -> Result<Option<String>> {
```

with:

```rust
pub fn ask_optional(question: &Question) -> Result<Option<String>> {
```

In `src/prompt/mod.rs`, replace:

```rust
        return read_or_skip(&asked, theme);
```

with:

```rust
        return read_or_skip(&asked);
```

In `src/prompt/mod.rs`, replace:

```rust
    match choose_answer(&question.clone().with_skipping(true), theme)? {
        QuestionAnswer::Value(value) => Ok(Some(value)),
        QuestionAnswer::TextWanted => read_or_skip(question, theme),
```

with:

```rust
    match choose_answer(&question.clone().with_skipping(true))? {
        QuestionAnswer::Value(value) => Ok(Some(value)),
        QuestionAnswer::TextWanted => read_or_skip(question),
```

In `src/prompt/mod.rs`, replace:

```rust
fn read_or_skip(question: &Question, theme: Theme) -> Result<Option<String>> {
    let typed = field::read(Field::from_question(question), theme)?.into_result()?;
```

with:

```rust
fn read_or_skip(question: &Question) -> Result<Option<String>> {
    let typed = field::read(Field::from_question(question))?.into_result()?;
```

In `src/prompt/mod.rs`, replace:

```rust
pub fn ask_secret(question: &Question, theme: Theme) -> Result<String> {
```

with:

```rust
pub fn ask_secret(question: &Question) -> Result<String> {
```

In `src/prompt/mod.rs`, replace:

```rust
    let answer = field::read(Field::from_question(question).masked(), theme)?.into_result()?;
```

with:

```rust
    let answer = field::read(Field::from_question(question).masked())?.into_result()?;
```

In `src/prompt/mod.rs`, replace:

```rust
pub fn confirm(label: &str, default: bool, theme: Theme) -> Result<bool> {
```

with:

```rust
pub fn confirm(label: &str, default: bool) -> Result<bool> {
```

In `src/prompt/mod.rs`, replace:

```rust
    Ok(ask(&question, theme)? == "yes")
```

with:

```rust
    Ok(ask(&question)? == "yes")
```

In `src/prompt/field.rs`, replace:

```rust
pub(super) fn read(field: Field, theme: Theme) -> Result<Outcome<String>> {
    if host::hosted() {
        return Ok(read_hosted(field, theme));
```

with:

```rust
pub(super) fn read(field: Field) -> Result<Outcome<String>> {
    if host::hosted() {
        return Ok(read_hosted(field));
```

In `src/prompt/field.rs`, replace:

```rust
    let result = read_inline(field, &mut guard, &mut sheet, theme);
    let left = sheet.leave(&mut stderr());
    guard.restore()?;
```

with:

```rust
    let result = read_inline(field, &mut guard, &mut sheet);
    let left = sheet.leave(&mut stderr());
    guard.leave()?;
```

In `src/prompt/field.rs`, replace:

```rust
fn read_hosted(mut field: Field, theme: Theme) -> Outcome<String> {
    loop {
        let (width, _) = host::size();
        let input = match host::frame(field.to_lines(width, theme)) {
```

with:

```rust
fn read_hosted(mut field: Field) -> Outcome<String> {
    loop {
        let (width, _) = host::size();
        let input = match host::frame(|theme| field.to_lines(width, theme)) {
```

In `src/prompt/field.rs`, replace:

```rust
    theme: Theme,
) -> Result<Outcome<String>> {
    loop {
```

with:

```rust
) -> Result<Outcome<String>> {
    loop {
        let theme = guard.theme();
```

In `src/prompt/select/terminal.rs`, replace:

```rust
use crossterm::{cursor, event, execute, terminal};
```

with:

```rust
use crossterm::{cursor, execute, terminal};
```

In `src/prompt/select/terminal.rs`, replace:

```rust
    default: usize,
    theme: Theme,
```

with:

```rust
    default: usize,
```

In `src/prompt/select/terminal.rs`, replace:

```rust
        return hosted(create(HOSTED_HINT), theme);
```

with:

```rust
        return hosted(create(HOSTED_HINT));
```

In `src/prompt/select/terminal.rs`, replace:

```rust
    let result = collect(create(HINT), theme);
    guard.restore()?;
```

with:

```rust
    let result = collect(create(HINT), &mut guard);
    guard.leave()?;
```

In `src/prompt/select/terminal.rs`, replace:

```rust
pub fn choose_label(label: &str, labels: &[String], default: usize, theme: Theme) -> Result<usize> {
    let to_row = |(index, label): (usize, &String)| SelectRow::new(index, label);
    let rows = labels.iter().enumerate().map(to_row).collect();
    choose(label, rows, default, theme)
```

with:

```rust
pub fn choose_label(label: &str, labels: &[String], default: usize) -> Result<usize> {
    let to_row = |(index, label): (usize, &String)| SelectRow::new(index, label);
    let rows = labels.iter().enumerate().map(to_row).collect();
    choose(label, rows, default)
```

In `src/prompt/select/terminal.rs`, replace:

```rust
fn hosted<Value: Clone>(mut state: SelectState<Value>, theme: Theme) -> Result<Value> {
    loop {
        let lines = draw(&mut state, host::size(), theme);
        let Input::Key(key) = host::frame(lines).into_result()? else {
```

with:

```rust
fn hosted<Value: Clone>(mut state: SelectState<Value>) -> Result<Value> {
    loop {
        let frame = host::frame(|theme| draw(&mut state, host::size(), theme));
        let Input::Key(key) = frame.into_result()? else {
```

In `src/prompt/select/terminal.rs`, replace:

```rust
fn collect<Value: Clone>(mut state: SelectState<Value>, theme: Theme) -> Result<Value> {
```

with:

```rust
fn collect<Value: Clone>(
    mut state: SelectState<Value>,
    guard: &mut TerminalGuard,
) -> Result<Value> {
```

In `src/prompt/select/terminal.rs`, replace:

```rust
        let (width, height) = terminal::size().unwrap_or((80, 24));
```

with:

```rust
        let (width, height) = terminal::size().unwrap_or((80, 24));
        let theme = guard.theme();
```

In `src/prompt/select/terminal.rs`, replace:

```rust
        let event::Event::Key(key) = event::read().context("reading menu selection")? else {
```

with:

```rust
        let Some(Input::Key(key)) = guard.next_input()? else {
```

In `src/prompt/flow/runner.rs`, replace:

```rust
use crate::{
    prompt::{self, Cancelled, host, inline::Sheet, terminal::TerminalGuard},
    theme::Theme,
};
```

with:

```rust
use crate::prompt::{self, Cancelled, host, inline::Sheet, terminal::TerminalGuard};
```

In `src/prompt/flow/runner.rs`, replace:

```rust
pub fn read<Model: Questions>(model: Model, now: f64, theme: Theme) -> Result<Model::Output> {
```

with:

```rust
pub fn read<Model: Questions>(model: Model, now: f64) -> Result<Model::Output> {
```

In `src/prompt/flow/runner.rs`, replace:

```rust
    collect(super::open(model, now), theme)
```

with:

```rust
    collect(super::open(model, now))
```

In `src/prompt/flow/runner.rs`, replace:

```rust
pub fn collect<Model: Questions>(form: FormState<Model>, theme: Theme) -> Result<Model::Output> {
    if host::hosted() {
        return collect_hosted(form, theme);
```

with:

```rust
pub fn collect<Model: Questions>(form: FormState<Model>) -> Result<Model::Output> {
    if host::hosted() {
        return collect_hosted(form);
```

In `src/prompt/flow/runner.rs`, replace:

```rust
    let result = collect_inline(form, &mut guard, &mut sheet, theme);
    let left = sheet.leave(&mut std::io::stderr());
    guard.restore()?;
```

with:

```rust
    let result = collect_inline(form, &mut guard, &mut sheet);
    let left = sheet.leave(&mut std::io::stderr());
    guard.leave()?;
```

In `src/prompt/flow/runner.rs`, replace:

```rust
fn collect_hosted<Model: Questions>(
    mut form: FormState<Model>,
    theme: Theme,
) -> Result<Model::Output> {
    loop {
        let (width, height) = host::size();
        let lines = super::draw(&mut form, now_seconds(), Size::new(width, height), theme);
        let input = host::frame(lines).into_result()?;
```

with:

```rust
fn collect_hosted<Model: Questions>(mut form: FormState<Model>) -> Result<Model::Output> {
    loop {
        let (width, height) = host::size();
        let size = Size::new(width, height);
        let draw = |theme| super::draw(&mut form, now_seconds(), size, theme);
        let input = host::frame(draw).into_result()?;
```

In `src/prompt/flow/runner.rs`, replace:

```rust
    sheet: &mut Sheet,
    theme: Theme,
```

with:

```rust
    sheet: &mut Sheet,
```

In `src/prompt/flow/runner.rs`, replace:

```rust
        let (width, height) = terminal::size().unwrap_or((80, 24));
```

with:

```rust
        let (width, height) = terminal::size().unwrap_or((80, 24));
        let theme = guard.theme();
```

- [ ] **Step 4: Let a host change its look**

In `src/prompt/host.rs`, delete:

```rust
use avandar_tui_kit::term::input::KeyOrPaste;
```

In `src/prompt/host.rs`, replace:

```rust
use super::Outcome;
```

with:

```rust
use super::Outcome;
use crate::theme::Theme;
```

In `src/prompt/host.rs`, delete:

```rust
impl Input {
    /// What the terminal reader brought, in this tool's own words. `None` is a
    /// kind of input nothing here has a use for.
    #[must_use]
    pub fn from_key_or_paste(input: KeyOrPaste) -> Option<Self> {
        match input {
            KeyOrPaste::Key(key) => Some(Self::Key(key)),
            KeyOrPaste::Paste(text) => Some(Self::Pasted(text)),
            _ => None,
        }
    }
}

```

In `src/prompt/host.rs`, replace:

```rust
    Input(Input),
```

with:

```rust
    Input(Input),
    /// The screen has another look now, so the [`Request::Frame`] has to be
    /// drawn again. Nothing was typed at it.
    LookChanged,
```

In `src/prompt/host.rs`, replace:

```rust
///
/// Bounded at one so a command that draws faster than the screen reads waits
```

with:

```rust
///
/// What it draws is plain until [`set_theme`] says how the screen looks.
///
/// Bounded at one so a command that draws faster than the screen reads waits
```

In `src/prompt/host.rs`, replace:

```rust
    }
    Channel { requests: incoming }
```

with:

```rust
    }
    set_theme(PLAIN);
    Channel { requests: incoming }
```

In `src/prompt/host.rs`, replace:

```rust

/// Whether something is hosting the prompts.
```

with:

```rust

/// How a screen looks before a host has said.
const PLAIN: Theme = Theme::dark(false);

/// How the screen looks that a hosted prompt draws on.
static SCREEN_THEME: Mutex<Theme> = Mutex::new(PLAIN);

/// The look for what a command draws or prints now: the one of the screen that
/// hosts it, or the one for text that is only printed.
#[must_use]
pub fn theme() -> Theme {
    if !hosted() {
        return Theme::active();
    }
    SCREEN_THEME.lock().map_or(PLAIN, |theme| *theme)
}

/// Records how the screen looks, for what is drawn on it from now on.
pub fn set_theme(theme: Theme) {
    if let Ok(mut current) = SCREEN_THEME.lock() {
        *current = theme;
    }
}

/// Whether something is hosting the prompts.
```

In `src/prompt/host.rs`, replace:

```rust
/// Draws one frame through the host and waits for an answer.
```

with:

```rust
/// Draws one frame through the host and waits for an answer. A screen that gets
/// another look in the meantime gets the same frame in it.
```

In `src/prompt/host.rs`, replace:

```rust
pub fn frame(lines: Vec<Line<'static>>) -> Outcome<Input> {
    match send(Request::Frame(lines)) {
        Some(Reply::Input(Input::Key(key)))
            if key.code == KeyCode::Esc && key.kind != KeyEventKind::Release =>
        {
            Outcome::WentHome
        }
        Some(Reply::Input(input)) => Outcome::Answered(input),
        _ => Outcome::Cancelled,
```

with:

```rust
pub fn frame(mut to_lines: impl FnMut(Theme) -> Vec<Line<'static>>) -> Outcome<Input> {
    loop {
        return match send(Request::Frame(to_lines(theme()))) {
            Some(Reply::LookChanged) => continue,
            Some(Reply::Input(Input::Key(key)))
                if key.code == KeyCode::Esc && key.kind != KeyEventKind::Release =>
            {
                Outcome::WentHome
            }
            Some(Reply::Input(input)) => Outcome::Answered(input),
            _ => Outcome::Cancelled,
        };
```

In `src/prompt/pager.rs`, replace:

```rust
pub fn page(lines: &[String], theme: Theme) -> Result<()> {
    let mut pager = Pager::new(lines);
    loop {
        if let Input::Key(key) = host::frame(pager.lines(host::size(), theme)).into_result()?
```

with:

```rust
pub fn page(lines: &[String]) -> Result<()> {
    let mut pager = Pager::new(lines);
    loop {
        let frame = host::frame(|theme| pager.lines(host::size(), theme));
        if let Input::Key(key) = frame.into_result()?
```

In `src/listing/mod.rs`, replace:

```rust
            return self.hosted(theme, is_choosing);
```

with:

```rust
            return self.hosted(is_choosing);
```

In `src/listing/mod.rs`, replace:

```rust
    fn hosted(&self, theme: Theme, is_choosing: bool) -> Result<Option<String>> {
```

with:

```rust
    fn hosted(&self, is_choosing: bool) -> Result<Option<String>> {
```

In `src/listing/mod.rs`, replace:

```rust
            let key = match host::frame(browser.to_lines(size, theme)) {
```

with:

```rust
            let key = match host::frame(|theme| browser.to_lines(size, theme)) {
```

In `src/listing/mod.rs`, replace:

```rust
                ListingOutcome::Chosen(key) => self.page_details(&key, theme)?,
```

with:

```rust
                ListingOutcome::Chosen(key) => self.page_details(&key)?,
```

In `src/listing/mod.rs`, replace:

```rust
    fn page_details(&self, key: &str, theme: Theme) -> Result<()> {
```

with:

```rust
    fn page_details(&self, key: &str) -> Result<()> {
```

In `src/listing/mod.rs`, replace:

```rust
        crate::prompt::pager::page(&lines, theme)
```

with:

```rust
        crate::prompt::pager::page(&lines)
```

In `src/summary.rs`, replace:

```rust
use ratatui::widgets::Paragraph;
```

with:

```rust
use ratatui::{text::Line, widgets::Paragraph};
```

In `src/summary.rs`, replace:

```rust
pub fn show(view: &View<'_>, theme: Theme) -> Result<()> {
    if host::hosted() {
        return hosted(view, theme);
```

with:

```rust
pub fn show(view: &View<'_>) -> Result<()> {
    if host::hosted() {
        return hosted(view);
```

In `src/summary.rs`, replace:

```rust
fn hosted(view: &View<'_>, theme: Theme) -> Result<()> {
    let mut state = State::default();
    loop {
        let size = host::size();
        let mut lines = view.lines(&mut state, size, theme);
        if !state.is_comparing()
            && let Some(hint) = lines.last_mut()
        {
            let keys = "←→ h/l a/d · ↑↓ j/k w/s cell · Enter graph · Esc home";
            *hint = theme.line(Tone::Muted, truncate_to_width(keys, usize::from(size.0)));
        }
        if let host::Input::Key(key) = host::frame(lines).into_result()?
```

with:

```rust
fn hosted(view: &View<'_>) -> Result<()> {
    let mut state = State::default();
    loop {
        let frame = host::frame(|theme| hosted_lines(view, &mut state, theme));
        if let host::Input::Key(key) = frame.into_result()?
```

In `src/summary.rs`, replace:

```rust
            return Err(crate::prompt::Cancelled.into());
        }
    }
}

```

with:

```rust
            return Err(crate::prompt::Cancelled.into());
        }
    }
}

/// The visualization over the keys it has in the shell.
fn hosted_lines(view: &View<'_>, state: &mut State, theme: Theme) -> Vec<Line<'static>> {
    let size = host::size();
    let mut lines = view.lines(state, size, theme);
    if !state.is_comparing()
        && let Some(hint) = lines.last_mut()
    {
        let keys = "←→ h/l a/d · ↑↓ j/k w/s cell · Enter graph · Esc home";
        *hint = theme.line(Tone::Muted, truncate_to_width(keys, usize::from(size.0)));
    }
    lines
}

```

In `src/session.rs`, replace:

```rust
        let answer = crate::prompt::flow::runner::read(
            model,
            huckleberry_api::client::now_seconds(),
            self.theme,
        )?;
```

with:

```rust
        let answer =
            crate::prompt::flow::runner::read(model, huckleberry_api::client::now_seconds())?;
```

In `src/session.rs`, replace:

```rust
    /// In the shell it is the session's, which knows the background it draws on.
```

with:

```rust
    /// In the shell it is the screen's, which knows the background it draws on.
```

In `src/session.rs`, replace:

```rust
            return self.theme;
```

with:

```rust
            return crate::prompt::host::theme();
```

In `src/tui/job.rs`, replace:

```rust
    reply: Option<SyncSender<Reply>>,
```

with:

```rust
    reply: Option<SyncSender<Reply>>,
    /// The next question that a command shows is still in the look from before.
    is_look_new: bool,
```

In `src/tui/job.rs`, replace:

```rust
    pub fn start(path: &CommandPath, globals: &SessionOptions, theme: Theme) -> Self {
        let channel = host::install();
```

with:

```rust
    pub fn start(path: &CommandPath, globals: &SessionOptions, theme: Theme) -> Self {
        let channel = host_in(theme);
```

In `src/tui/job.rs`, replace:

```rust
    pub fn startup(globals: &SessionOptions, theme: Theme) -> Self {
        let channel = host::install();
```

with:

```rust
    pub fn startup(globals: &SessionOptions, theme: Theme) -> Self {
        let channel = host_in(theme);
```

In `src/tui/job.rs`, replace:

```rust
            reply: None,
```

with:

```rust
            reply: None,
            is_look_new: false,
```

In `src/tui/job.rs`, replace:

```rust
        let mut job = Self::create_job(title, path, theme, host::install(), AsyncTask::new());
```

with:

```rust
        let mut job = Self::create_job(title, path, theme, host_in(theme), AsyncTask::new());
```

In `src/tui/job.rs`, replace:

```rust
    pub fn help(theme: Theme) -> Self {
        let channel = host::install();
```

with:

```rust
    pub fn help(theme: Theme) -> Self {
        let channel = host_in(theme);
```

In `src/tui/job.rs`, replace:

```rust
        &self.title
```

with:

```rust
        &self.title
    }

    /// Has another look from now on, once the terminal has said what its
    /// background is. The question on the screen changes too, with its answer so
    /// far. What a command has printed stays as it was printed.
    pub fn set_theme(&mut self, theme: Theme, now: f64) {
        if theme == self.theme {
            return;
        }
        self.theme = theme;
        self.is_look_new = true;
        host::set_theme(theme);
        self.show_question(now);
```

In `src/tui/job.rs`, replace:

```rust
            if self.reply.is_some() {
```

with:

```rust
            if self.reply.is_some() {
                if std::mem::take(&mut self.is_look_new) {
                    self.answer(Reply::LookChanged);
                    continue;
                }
```

In `src/tui/job.rs`, replace:

```rust
                if let Some(reply) = self.reply.take() {
                    let _ = reply.send(Reply::Input(input));
                }
```

with:

```rust
                self.answer(Reply::Input(input));
```

In `src/tui/job.rs`, replace:

```rust
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => return,
            }
        }
```

with:

```rust
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => return,
            }
        }
    }

    fn answer(&mut self, answer: Reply) {
        if let Some(reply) = self.reply.take() {
            let _ = reply.send(answer);
        }
```

In `src/tui/job.rs`, replace:

```rust
        (self.landing.unwrap_or(Landing::Cancelled), draft)
    }
}
```

with:

```rust
        (self.landing.unwrap_or(Landing::Cancelled), draft)
    }
}

/// Hosts the questions of a command on a screen with this look.
fn host_in(theme: Theme) -> Channel {
    let channel = host::install();
    host::set_theme(theme);
    channel
}
```

In `src/tui/mod.rs`, replace:

```rust
    app.theme = shell.theme();
    shell.draw_with(app, job.as_deref(), now)?;
```

with:

```rust
    app.theme = shell.theme();
    if let Some(job) = job.as_mut() {
        job.set_theme(app.theme, now);
    }
    shell.draw_with(app, job.as_deref(), now)?;
```

In `src/tui/state.rs`, replace:

```rust
            theme: Theme::dark(true),
```

with:

```rust
            theme: Theme::from_background(None, false),
```

- [ ] **Step 5: Pass no theme to a question**

In `src/prompt/time.rs`, replace:

```rust
    Ok(parse_clock(context, text, interactive)?
        .map(|time| resolve_clock(time, now_seconds(), &calendar)))
```

with:

```rust
    Ok(parse_clock(text, interactive)?.map(|time| resolve_clock(time, now_seconds(), &calendar)))
```

In `src/prompt/time.rs`, replace:

```rust
        let answer = super::ask(question, context.theme)?;
```

with:

```rust
        let answer = super::ask(question)?;
```

In `src/prompt/time.rs`, replace:

```rust
fn parse_clock(context: &Context, text: &str, interactive: bool) -> Result<Option<TimeOfDay>> {
```

with:

```rust
fn parse_clock(text: &str, interactive: bool) -> Result<Option<TimeOfDay>> {
```

In `src/prompt/time.rs`, replace:

```rust
            ask_which_half(context, morning, afternoon).map(Some)
```

with:

```rust
            ask_which_half(morning, afternoon).map(Some)
```

In `src/prompt/time.rs`, replace:

```rust
fn ask_which_half(
    context: &Context,
    morning: TimeOfDay,
    afternoon: TimeOfDay,
) -> Result<TimeOfDay> {
```

with:

```rust
fn ask_which_half(morning: TimeOfDay, afternoon: TimeOfDay) -> Result<TimeOfDay> {
```

In `src/prompt/time.rs`, replace:

```rust
    Ok(if super::ask(&question, context.theme)? == "pm" {
```

with:

```rust
    Ok(if super::ask(&question)? == "pm" {
```

In `src/setup/run.rs`, replace:

```rust
        let config = crate::prompt::flow::runner::read(
            model,
            huckleberry_api::client::now_seconds(),
            current.theme,
        )?;
```

with:

```rust
        let config =
            crate::prompt::flow::runner::read(model, huckleberry_api::client::now_seconds())?;
```

In `src/tui/job/work.rs`, replace:

```rust
    crate::interactive::help(theme).map_or_else(
```

with:

```rust
    crate::interactive::help().map_or_else(
```

In `src/interactive/mod.rs`, replace:

```rust
use crate::{prompt::select::choose_label, theme::Theme};
```

with:

```rust
use crate::prompt::select::choose_label;
```

In `src/interactive/mod.rs`, replace:

```rust
pub fn help(theme: Theme) -> Result<()> {
```

with:

```rust
pub fn help() -> Result<()> {
```

In `src/interactive/mod.rs`, replace:

```rust
        selected = choose_label("Help for which command?", &labels, selected, theme)?;
```

with:

```rust
        selected = choose_label("Help for which command?", &labels, selected)?;
```

In `src/interactive/mod.rs`, replace:

```rust
            crate::prompt::pager::page(&lines, theme)?;
```

with:

```rust
            crate::prompt::pager::page(&lines)?;
```

In `src/interactive/session.rs`, replace:

```rust
    select::choose("Which child?", rows.collect(), 0, context.theme)
```

with:

```rust
    select::choose("Which child?", rows.collect(), 0)
```

In `src/interactive/session_menu.rs`, replace:

```rust
        let index = match choose_label("Session options", &labels, 0, theme) {
```

with:

```rust
        let index = match choose_label("Session options", &labels, 0) {
```

In `src/interactive/session_menu.rs`, replace:

```rust
            1 => prompt::confirm("Verbose diagnostics?", pending.verbose, theme)
```

with:

```rust
            1 => prompt::confirm("Verbose diagnostics?", pending.verbose)
```

In `src/interactive/session_menu.rs`, replace:

```rust
                theme,
            ),
            3 => child(&mut pending, theme).await,
            4 => path(
                &mut pending.offline,
                "Data source",
                "Live Huckleberry data",
                theme,
            ),
```

with:

```rust
            ),
            3 => child(&mut pending, theme).await,
            4 => path(&mut pending.offline, "Data source", "Live Huckleberry data"),
```

In `src/interactive/session_menu.rs`, replace:

```rust
fn path(
    value: &mut Option<std::path::PathBuf>,
    title: &str,
    clear: &str,
    theme: Theme,
) -> Result<()> {
```

with:

```rust
fn path(value: &mut Option<std::path::PathBuf>, title: &str, clear: &str) -> Result<()> {
```

In `src/interactive/session_menu.rs`, replace:

```rust
        &["Keep current".into(), clear.into(), "Enter a path".into()],
        0,
        theme,
    )? {
```

with:

```rust
        &["Keep current".into(), clear.into(), "Enter a path".into()],
        0,
    )? {
```

In `src/interactive/session_menu.rs`, replace:

```rust
                prompt::ask(
                    &Question::new("path", "Path?").with_flag("--config or --offline"),
                    theme,
                )?
                .into(),
```

with:

```rust
                prompt::ask(&Question::new("path", "Path?").with_flag("--config or --offline"))?
                    .into(),
```

In `src/interactive/session_menu.rs`, replace:

```rust
        ],
        0,
        theme,
    )? {
```

with:

```rust
        ],
        0,
    )? {
```

In `src/interactive/session_menu.rs`, replace:

```rust
                &Question::new("child", "Child ID?").with_flag("--child <CID>"),
                theme,
```

with:

```rust
                &Question::new("child", "Child ID?").with_flag("--child <CID>"),
```

In `src/interactive/options/mod.rs`, replace:

```rust
        let index = select::choose_label("Command options", &labels, 0, theme)?;
```

with:

```rust
        let index = select::choose_label("Command options", &labels, 0)?;
```

In `src/interactive/options/mod.rs`, replace:

```rust
                );
                pause(theme)?;
```

with:

```rust
                );
                pause()?;
```

In `src/interactive/options/mod.rs`, replace:

```rust
                crate::render::note_text(&command.render_long_help().to_string());
                pause(theme)?;
```

with:

```rust
                crate::render::note_text(&command.render_long_help().to_string());
                pause()?;
```

In `src/interactive/options/mod.rs`, replace:

```rust
            pause(theme)?;
```

with:

```rust
            pause()?;
```

In `src/interactive/options/mod.rs`, replace:

```rust
fn pause(theme: Theme) -> Result<()> {
    select::choose_label("Ready?", &["Continue".into()], 0, theme).map(|_| ())
```

with:

```rust
fn pause() -> Result<()> {
    select::choose_label("Ready?", &["Continue".into()], 0).map(|_| ())
```

In `src/interactive/options/value.rs`, replace:

```rust
    let index = choose(context, &title, &labels, 0)?;
```

with:

```rust
    let index = choose(&title, &labels, 0)?;
```

In `src/interactive/options/value.rs`, replace:

```rust
        prompt::ask_secret(&question, context.theme)
    } else {
        prompt::ask(&question, context.theme)
```

with:

```rust
        prompt::ask_secret(&question)
    } else {
        prompt::ask(&question)
```

In `src/interactive/options/value.rs`, replace:

```rust
        let index = choose(context, "Values", &labels, 0)?;
```

with:

```rust
        let index = choose("Values", &labels, 0)?;
```

In `src/interactive/options/value.rs`, delete:

```rust
                    context.theme,
```

In `src/interactive/options/value.rs`, replace:

```rust
pub(super) fn choose(
    context: &Context,
    title: &str,
    labels: &[String],
    default: usize,
) -> Result<usize> {
    select::choose_label(title, labels, default, context.theme)
```

with:

```rust
pub(super) fn choose(title: &str, labels: &[String], default: usize) -> Result<usize> {
    select::choose_label(title, labels, default)
```

In `src/commands/auth.rs`, replace:

```rust
    let answer = crate::prompt::flow::runner::read(model, now_seconds(), context.theme)?;
```

with:

```rust
    let answer = crate::prompt::flow::runner::read(model, now_seconds())?;
```

In `src/commands/child.rs`, replace:

```rust
    let answer = crate::prompt::flow::runner::read(
        model,
        huckleberry_api::client::now_seconds(),
        context.theme,
    )?;
```

with:

```rust
    let answer = crate::prompt::flow::runner::read(model, huckleberry_api::client::now_seconds())?;
```

In `src/commands/delete.rs`, delete:

```rust
        context.theme,
```

In `src/commands/diaper.rs`, replace:

```rust
    let submission = runner::read(model, now, context.theme)?;
```

with:

```rust
    let submission = runner::read(model, now)?;
```

In `src/commands/edit/form.rs`, replace:

```rust
    let answer =
        prompt::flow::runner::read(model, huckleberry_api::client::now_seconds(), context.theme)?;
```

with:

```rust
    let answer = prompt::flow::runner::read(model, huckleberry_api::client::now_seconds())?;
```

In `src/commands/edit/prepare.rs`, replace:

```rust
    let answer = runner::read(
        create_model(context, client, cid, options, now).await?,
        now,
        context.theme,
    )?;
```

with:

```rust
    let answer = runner::read(create_model(context, client, cid, options, now).await?, now)?;
```

In `src/commands/feed/bottle.rs`, replace:

```rust
    let answer = runner::read(model, huckleberry_api::client::now_seconds(), context.theme)?;
```

with:

```rust
    let answer = runner::read(model, huckleberry_api::client::now_seconds())?;
```

In `src/commands/feed/nursing.rs`, replace:

```rust
    let answer = runner::read(model, now_seconds(), context.theme)?;
```

with:

```rust
    let answer = runner::read(model, now_seconds())?;
```

In `src/commands/feed/solids.rs`, replace:

```rust
    let answer = crate::prompt::flow::runner::read(
        model,
        huckleberry_api::client::now_seconds(),
        context.theme,
    )?;
```

with:

```rust
    let answer = crate::prompt::flow::runner::read(model, huckleberry_api::client::now_seconds())?;
```

In `src/commands/feed/solids.rs`, replace:

```rust
        huckleberry_api::client::now_seconds(),
        context.theme,
    )
```

with:

```rust
        huckleberry_api::client::now_seconds(),
    )
```

In `src/commands/foods.rs`, replace:

```rust
    let name = crate::prompt::flow::runner::read(
        model,
        huckleberry_api::client::now_seconds(),
        context.theme,
    )?;
```

with:

```rust
    let name = crate::prompt::flow::runner::read(model, huckleberry_api::client::now_seconds())?;
```

In `src/commands/growth.rs`, delete:

```rust
        context.theme,
```

In `src/commands/mod.rs`, replace:

```rust
    let answer = crate::prompt::flow::runner::read(model, now_seconds(), context.theme)?;
```

with:

```rust
    let answer = crate::prompt::flow::runner::read(model, now_seconds())?;
```

In `src/commands/pump/prepare.rs`, delete:

```rust
        context.theme,
```

In `src/commands/settings.rs`, replace:

```rust
    let answer = crate::prompt::flow::runner::read(
        model,
        huckleberry_api::client::now_seconds(),
        context.theme,
    )?;
```

with:

```rust
    let answer = crate::prompt::flow::runner::read(model, huckleberry_api::client::now_seconds())?;
```

In `src/commands/sleep/prepare.rs`, delete:

```rust
        context.theme,
```

In `src/commands/views.rs`, replace:

```rust
        return crate::summary::show(view, theme);
```

with:

```rust
        return crate::summary::show(view);
```

In `src/commands/views.rs`, replace:

```rust
        None => ask_for_metric(context)?,
```

with:

```rust
        None => ask_for_metric()?,
```

In `src/commands/views.rs`, replace:

```rust
fn ask_for_metric(context: &Context) -> Result<TrendMetric> {
```

with:

```rust
fn ask_for_metric() -> Result<TrendMetric> {
```

In `src/commands/views.rs`, replace:

```rust
    let answer = prompt::ask(&question, context.theme)?;
```

with:

```rust
    let answer = prompt::ask(&question)?;
```

- [ ] **Step 6: Run the tests**

Run: `cargo test --tests && python3 tests/support/interactive_pty.py --scenario all`

Expected: PASS, 1,466 tests, and `PTY checks passed`.

- [ ] **Step 7: Commit**

```sh
git add src tests
git commit -m "feat: draw a question for the background of its terminal"
```

### Task 4: Finish

**Files:**

- Change: `docs/architecture.md`, `docs/cli.md`, `docs/dashboards.md`,
  `docs/decisions.md`, `docs/rules/cli-ux.md`, `docs/tui.md`
- Test: `tests/form_controls.rs`

- [ ] **Step 1: Docs**

In `docs/architecture.md`, replace:

```markdown
│                     (researched and reviewed: see docs/research/)
```

with:

```markdown
│                     (researched and reviewed: see docs/research/)
├── keyboard.rs      what is typed, and the look of the terminal it comes from
├── screen.rs        the whole screen, for a view that runs on its own
```

In `docs/architecture.md`, replace:

```markdown
screen that `listing/screen.rs` takes, and `prompt/flow/entry.rs` makes the same
```

with:

```markdown
screen that `screen.rs` takes, and `prompt/flow/entry.rs` makes the same
```

In `docs/architecture.md`, replace:

```markdown
Prompt input uses a scoped raw-mode guard for text and selection. A question,
```

with:

```markdown
Prompt input uses a scoped raw-mode guard for text and selection. The keys come
from a `Keyboard` (`keyboard.rs`), as those of the shell and of `screen.rs` do.
It asks the terminal for its background, once for all the questions of a run,
and gives the theme to draw with. In the shell a question has the theme of its
host, and is drawn again when that changes. A question,
```

In `docs/cli.md`, replace:

```markdown
tables or emoji, in the shell and the dashboards too, where the selected row is
then reversed. Each stream decides independently whether it can use colour, so
```

with:

```markdown
tables or emoji, in the shell, the dashboards and the questions too, where the
selected row is then reversed. The shell, a dashboard, a list and a question ask
the terminal whether its background is dark or light and choose their colours for
it. A command that only prints asks nothing, and uses colours that can be read on
either. Each stream decides independently whether it can use colour, so
```

In `docs/cli.md`, replace:

```markdown
letter keys. The highlighted item is bold bright white, including wrapped label
lines, when terminal styling is enabled. A long question goes on below, and an
```

with:

```markdown
letter keys. The highlighted item is bold bright white on a dark terminal, shaded
on a light one, and reversed where the terminal does not say which it is or has
no colour, wrapped label lines included. A long question goes on below, and an
```

In `docs/dashboards.md`, replace:

```markdown
  shown, today is what somebody is looking for, so it is bold bright white
  while the other days stay fully legible in plain bright white. This holds in
  `summary`, `trends`, `stripes`, `log` and every dashboard table. Brightening
  one row is the rule; dimming the rest is not.
```

with:

```markdown
  shown, today is what somebody is looking for, so on a dark terminal it is bold
  bright white while the other days stay fully legible in plain bright white.
  This holds in `summary`, `trends`, `stripes`, `log` and every dashboard table.
  Brightening one row is the rule; dimming the rest is not.
```

In `docs/dashboards.md`, replace:

```markdown
terminal. With `NO_COLOR` there are none: a bar is its own block glyph, and the
```

with:

```markdown
terminal, and it asks that terminal whether its background is dark or light.
With `NO_COLOR` there are none: a bar is its own block glyph, and the
```

In `docs/dashboards.md`, replace:

```markdown
everywhere else in this tool. On a light background it is shaded instead, and
where there is no colour it is reversed.
```

with:

```markdown
everywhere else in this tool. On a light background it is shaded instead, and it
is reversed where the terminal does not say what its background is, or where
there is no colour.
```

In `docs/decisions.md`, replace:

```markdown
still gives the terminal back before its message prints. Run alone, `h dash` and
`h summary` keep `ratatui::init`, whose panic hook stays for good, so neither may
start that way while the shell is open.

**Revisit when.** The full-screen views that run alone need a session of their
own.
```

with:

```markdown
still gives the terminal back before its message prints. Run alone, `h dash`,
`h summary` and the lists take the screen in `src/screen.rs`, with the same guard
and the same hook as the shell.

**Revisit when.** Something has to draw on a terminal that is neither of the
two streams.
```

In `docs/decisions.md`, replace:

```markdown
pipe whatever the variable says. The terminal is not asked for its background
yet, so the light palettes are tested and not used.

**Revisit when.** The terminal is asked. A person with a light background then
sees the light palette for the first time.
```

with:

```markdown
pipe whatever the variable says. Which of the palettes a screen uses is decided
in [What reads keys asks what the background is](#what-reads-keys-asks-what-the-background-is).

**Revisit when.** Somebody finds one of the palettes hard to read on their
terminal.
```

In `docs/decisions.md`, replace:

```markdown
on its own takes the terminal as the shell does, in `listing/screen.rs`, because
only then does the terminal say what was pasted.
```

with:

```markdown
on its own takes the terminal as the shell does, in `src/screen.rs`, because only
then does the terminal say what was pasted.
```

In `docs/decisions.md`, replace:

```markdown
another try would be safe.
```

with:

```markdown
another try would be safe.

## What reads keys asks what the background is

**Decision.** A question and a full-screen view ask the terminal for its
background and look the way that suits it: dark, light, or a palette for any
background when no answer comes within a fifth of a second. All of a run ask
once. What is only printed never asks, and has the palette for any background.
In the shell, everything has the look of the shell.

**Why.** Everything was painted for a dark terminal, and bright white on a white
one cannot be read. A terminal can say what it is, but its answer arrives where
the keys do. A view goes on reading them, so nothing is lost. `h now` prints and
ends: it would take the keys that were typed ahead for the next command, or
leave half an answer for the shell it was started from to print.

**Consequences.** Where the terminal says that it is dark, a view and a question
look as before. A printed line has no bright color there any more, because the
command does not know. An answer that comes late, within two seconds, paints a
view or a question again, with its row and its answer so far, and leaves alone
what is printed already. It is never taken for a key. With `NO_COLOR` there is
nothing to ask. A question then marks its row in reversed text, on the lines of
a terminal too, where it used to have the marker alone.

One keyboard reads for all the questions of a run (`src/keyboard.rs`), so what
is typed ahead of the next one is still there for it.

**Revisit when.** A terminal that people use answers wrongly, or too late.
```

In `docs/rules/cli-ux.md`, replace:

```markdown
on light, nothing about a baby in red. Nothing asks the terminal what its
background is yet, so today every screen uses the **dark** palette.

`NO_COLOR`, set to anything but an empty value, removes every color from a
full-screen view too. Bold, dim, underlined and reversed text stay there,
because that is how the row under the cursor shows. A printed line has escape
```

with:

```markdown
on light, nothing about a baby in red.

Never assume a dark terminal. **What reads keys asks** the terminal for its
background, and draws with the theme of its `Shell`, its `Screen` or its
`TerminalGuard`, in every frame, because a late answer changes it. **What only
prints never asks**: the answer would come with keys that are not its own. It
uses the palette for a background that is not known, and in the shell the look
of the shell.

`NO_COLOR`, set to anything but an empty value, removes every color from a
full-screen view and from a question too. Bold, dim, underlined and reversed text
stay there, because that is how the row under the cursor shows. A printed line has escape
```

In `docs/tui.md`, replace:

```markdown
and every other one agree on what a heading looks like. With `NO_COLOR` that
theme has no colour in it and the selected row is reversed. Everything in
```

with:

```markdown
and every other one agree on what a heading looks like. The terminal is asked
for its background when the shell opens, and an answer that comes late repaints
the screen, the running question included. With `NO_COLOR` that theme has no
colour in it and the selected row is reversed. Everything in
```

- [ ] **Step 2: Test two keys that came with the shared controls**

Page Up and Page Down leap on a dial, and Backspace takes a joined character as
one. A person sees both, and so far only the toolkit's own tests look at them.
They pass at once, because the controls came with earlier slices.

In `tests/form_controls.rs`, replace:

```rust
    assert!(shown.starts_with("Which setting?"), "{shown}");
}
```

with:

```rust
    assert!(shown.starts_with("Which setting?"), "{shown}");
}

#[test]
fn a_page_key_leaps_on_a_dial_as_an_arrow_with_shift_does() {
    let keys = [
        (KeyCode::PageDown, KeyCode::Down),
        (KeyCode::PageUp, KeyCode::Up),
    ];
    for create_page in [amount, time] {
        for (page, arrow) in keys {
            let shown_after = |key: KeyEvent| {
                let mut form = ask(create_page);
                let _ = press_key(&mut form, key);
                shown(&mut form)
            };
            let paged = shown_after(page.into());
            let leapt = shown_after(KeyEvent::new(arrow, KeyModifiers::SHIFT));
            assert_eq!(paged, leapt, "{page:?}");
            assert_ne!(paged, shown_after(arrow.into()), "{page:?}");
        }
    }
}

#[test]
fn backspace_takes_a_whole_joined_character() {
    let mut form = ask(note);
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    let pasted = Input::Pasted(format!("fed by{family}"));
    let _ = flow::apply(&mut form, &pasted, 1000.0);
    let _ = press(&mut form, KeyCode::Backspace);
    let outcome = press(&mut form, KeyCode::Enter);
    let expected = FormValue::Text("fed by".into());
    assert!(matches!(outcome, FormOutcome::Completed(answer) if answer == expected));
}
```

Run: `cargo test --test form_controls`

Expected: PASS, 13 tests.

```sh
git add tests
git commit -m "test: leap with the page keys and delete a joined character"
```

- [ ] **Step 3: Check that nothing the toolkit replaced is left**

These are all the files that the app lost to the toolkit, in this slice and in
those before it, and what its own copies were made of:

```sh
for path in \
  src/commands/prepared/forms.rs src/listing/layout.rs src/listing/model.rs \
  src/listing/screen.rs src/listing/state.rs src/prompt/dial/draw.rs \
  src/prompt/dial/model.rs src/prompt/dial/terminal.rs \
  src/prompt/dial/volume.rs src/prompt/dial/wheel.rs src/prompt/flow/fields.rs \
  src/prompt/flow/listing.rs src/prompt/flow/model.rs src/prompt/flow/view.rs \
  src/prompt/flow/volume.rs src/prompt/question.rs src/prompt/secret.rs \
  src/prompt/select/draw.rs src/prompt/select/model.rs \
  src/prompt/select/question.rs src/prompt/text.rs \
  src/render/summary/comparison/axis.rs src/render/summary/comparison/plot.rs \
  src/theme/painted.rs src/tui/forms.rs src/tui/version_task.rs
do test ! -e "$path" || echo "still there: $path"; done
grep -rnE "enable_raw_mode|AlternateScreen|event::(read|poll)|set_hook|ratatui::(init|restore)" src tests
grep -rnE "struct (Wheel|Question|QuestionChoice|FormState|FormSession|PreparedForm|MenuState|SelectState|ListingState|TextFieldState|VersionTask)\b" src
grep -rnE "painted_to_lines|for_screen" src tests
```

Expected: no output.

Then read the entries of [the inventory](../inventory/huckleberry-cli.md) next to
the code. Every file it names is in the list above or in this table:

| Files of the inventory | What they hold now |
| --- | --- |
| `src/tui/shell.rs`, `src/prompt/terminal.rs` | Which screen is taken, and the keyboard. Taking and giving back is the toolkit's. |
| `src/tui/keys.rs`, `src/tui/input.rs` | The app's table of motions, and the order of its layers |
| `src/tui/state.rs`, `src/interactive/catalog.rs`, `src/tui/draw/menu.rs` | The app's tree of menus and its state. The stack, the walk over clap's commands and the rows are the toolkit's. |
| `src/prompt/select/`, `src/listing/` | This app's keys, words and colors for the toolkit's `SelectState` and `ListingState` |
| `src/prompt/mod.rs` | When to ask, and what a pipe is told. The markers for back and home are in `src/prompt/outcome.rs`. |
| `src/prompt/dial/`, `src/prompt/flow/` | The time dial and the amounts of this app, and its pages as models of the toolkit's form |
| `src/commands/prepared/`, `src/commands/edit/retained.rs` and `retained/`, `src/commands/prepared/gates.rs` | What a command asks and does. The two patterns are described in the toolkit's guide to forms. |
| `src/interactive/draft.rs`, `src/interactive/options/`, `src/interactive/session_menu.rs`, `src/interactive/interrupt.rs` | As before. No command reaches them, and no slice replaces them. |
| `src/interactive/mod.rs`, `src/interactive/operation.rs`, `src/prompt/host.rs` | The help, the list of commands that only read, and the bridge between a command and the shell |
| `src/tui/draw/`, `src/render/now/layout.rs`, `src/dashboard/state.rs`, `src/dashboard/draw/` | What this app shows, in the toolkit's frames, panels, tabs and charts |
| `src/render/format.rs`, `src/render/stripes.rs`, `src/render/trends.rs`, `src/render/summary/`, `src/render/output.rs` | Its rows, units and words for the toolkit's bars, stripes, plots and tables |
| `src/domain/cumulative/interpolation.rs` | The averages. The curve through them is the toolkit's. |
| `src/theme.rs`, `src/theme/` | The eleven roles about a baby's day, and a style as escape codes |
| `src/tui/job.rs`, `src/tui/job/`, `src/tui/facts.rs`, `src/tui/data.rs`, `src/tui/version.rs`, `src/tui/draw/version.rs`, `src/version/` | What runs, what it brings and what it says. The tasks, the queue and the last good reading are the toolkit's. |
| `src/tui/mod.rs`, `src/commands/dash.rs` | The two loops. The toolkit owns none. |

- [ ] **Step 4: Checks**

Run:

```sh
export RUSTUP_TOOLCHAIN=1.95.0
just check
cargo test --locked
cargo +1.88.0 check --locked --all-targets
python3 tests/support/piped_output.py "$BEFORE/huckleberry-cli" target/debug/huckleberry-cli
python3 tests/support/interactive_pty.py --scenario all
```

Expected: everything passes, with 1,470 tests in all. The comparison ends in
`158 outputs compared, 0 different`, and the journeys in `PTY checks passed`. Fix
what they report, then run all of them again. The journeys need
`CARGO_TARGET_DIR` unset, and reach no account and no network.

- [ ] **Step 5: Commit and push**

```sh
git add docs
git commit -m "docs: say who asks the terminal for its background"
git push -u origin HEAD
rm -r "$BEFORE"
```

The app has no checks that run on a branch, so step 4 is what counts. Landing
means that `feat/toolkit` holds these commits. The app's `main` does not move
and nothing is published.

- [ ] **Step 6 (needs a person): Judge the palettes**

Not needed to land. **It has to be done before any push to `main` that carries
this slice**, because that push publishes a release. In a terminal with a white
background, in one with a black one, and in one that does not answer:

```sh
cargo run -- --offline snapshot.json
cargo run -- --offline snapshot.json log
cargo run -- --offline snapshot.json summary
cargo run -- --offline snapshot.json dash
cargo run -- --offline snapshot.json now
cargo run -- config set
```

`cargo run -- export --out snapshot.json` makes the snapshot. It holds a family's
own data, so it stays out of the repository. Look for text that is hard to read,
and for a row under the cursor, or a warning, that does not stand out. An old
`tmux`, such as 3.3a, does not answer.
