# `m4-dif-theme` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Everything dif draws has a role of the toolkit's theme, the theme fits
the terminal's background, `NO_COLOR` turns color off, and text is measured in
terminal cells.

**Architecture:** `App` holds one `Theme` and hands it to every draw. The new
`src/tui/theme.rs` makes the first theme from `NO_COLOR`, asks the terminal for
its background before the first frame, and takes an answer that comes late. The
new `src/tui/app/log.rs` turns a role into the terminal output of dif's own
lines in the panes.

**Tech Stack:** Rust edition 2024, ratatui 0.30, `avandar-tui-widgets` (its
`style` family), `avandar-tui-term` (its `colors` and `environment`), all from
one commit of `AvandarLabs/avandar-tui-kit`.

**Repository:** `AvandarLabs/avandar`. Every path is relative to the
repository's root, and the app is in `apps/difit-wrapper/`.

**Specs:** [roadmap, M4](../specs/roadmap.md#m4-widgets-style),
[terminal color to theme](../specs/roadmap.md#terminal-color-to-theme),
[behavior that changes on purpose](../specs/roadmap.md#behavior-that-changes-on-purpose),
[the adoption](../specs/avandar-tui-widgets.md#dif),
[the theme](../specs/avandar-tui-widgets.md#theme) and
[`colors`](../specs/avandar-tui-term.md#colors).

---

## Before you start

Work on a branch from `develop`, for example `feat/dif-theme`. While the pull
request of `m3-dif-term` is open, start from its branch instead, and rebase when
it is merged.

| Needs | Command | Expected |
| --- | --- | --- |
| `m4-style`, on the toolkit's `main` | `git clone --quiet --depth 1 https://github.com/AvandarLabs/avandar-tui-kit "$TOOLKIT" && ls "$TOOLKIT/crates/avandar-tui-widgets/src/style"`, after `export TOOLKIT="$(mktemp -d)/avandar-tui-kit"` | `theme.rs`, `width.rs` and `fit.rs` are in the list |
| `m4-style-corrections` (ATK-35 and ATK-37) | In `$TOOLKIT` run `cargo test --locked -p avandar-tui-widgets --lib style::` | Require `near_black_bands_meet_contrast`, `drawn_flag_owns_one_range` and `portable_rows_match_the_seeded_reference` passing on the exact revision to pin. Stop if any is absent. |
| `m3-dif-term` | `grep -c 'avandar-tui-term' apps/difit-wrapper/Cargo.toml && ls apps/difit-wrapper/src/clipboard_tests.rs` | `1` and the file |
| dif at its base passes | `cargo test --lib` in `apps/difit-wrapper` | PASS, 599 tests |

Tests that run a program in a pane start `$SHELL -ic` and wait 5 seconds. A slow
shell profile fails them. With zsh, `export ZDOTDIR="$(mktemp -d)"` gives the
tests an empty profile.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| The items under [Consumes](#consumes) exist with these signatures and in these modules | Read `$TOOLKIT/crates/avandar-tui-widgets/src/style/` and `$TOOLKIT/crates/avandar-tui-term/src/{colors,environment,input}.rs` | Use the name the crate has. A missing item or another meaning is a toolkit change: stop and say so. |
| `Theme::style` is a `const fn` | The same files | Drop `const` from `emphasis` in `theme.rs`. Nothing else depends on it. |
| `Theme` is `Copy` | The same files | Clone it where dif passes `app.theme` by value |
| `Palette::Unknown` uses only the terminal's own sixteen colors | The palette table in the crate's `style/palette.rs` | Add the missing color to `color_code` in `app/log.rs`: `log_lines_keep_their_rows_and_take_the_color_of_their_role` names it |
| The dif files have the shape `m3-dif-term` left | Every edit below finds its text once | Apply the edit by its meaning |

## Interfaces

### Consumes

```rust
// avandar_tui_widgets::style::theme
pub enum Role { Heading, Accent, Value, Muted, Faint, Info, Success, Warning, Error, Selected, Prompt }
pub enum Palette { Unknown, Dark, Light, NoColor }
impl Theme {
    pub const fn from_palette(palette: Palette) -> Self;
    pub fn from_background(background: Option<Color>, is_color_disabled: bool) -> Self;
    pub const fn palette(&self) -> Palette;
    pub const fn style(&self, role: Role) -> Style;
}
// avandar_tui_widgets::style::width and style::fit
pub fn cell_width(text: &str) -> usize;
pub fn truncate_to_width(text: &str, width: usize) -> Cow<'_, str>;
// avandar_tui_term::environment
pub fn is_color_disabled(no_color: Option<&OsStr>) -> bool;
// avandar_tui_term::colors: BackgroundSettings: Default, Color: From<BackgroundColor>
// avandar_tui_term::input
impl<S: EventSource> InputReader<S> {
    pub fn request_background(
        &mut self,
        writer: &mut impl Write,
        settings: &BackgroundSettings,
    ) -> Result<Option<BackgroundColor>, TermError>;
    pub fn take_late_background(&mut self) -> Option<BackgroundColor>;
}
```

### Produces

```rust
// src/tui/theme.rs
pub fn launch_theme(no_color: Option<&OsStr>) -> Theme;
pub(super) fn ask_for_theme<S: EventSource>(
    launch: Theme,
    input: &mut InputReader<S>,
    writer: &mut impl Write,
) -> Result<Theme>;
pub(super) fn take_late_theme<S: EventSource>(input: &mut InputReader<S>) -> Option<Theme>;
pub(super) const fn emphasis(theme: &Theme) -> Style;
// src/tui/app/mod.rs
pub struct App { pub theme: Theme, /* and what it had */ }
// src/tui/app/log.rs
impl App {
    pub(crate) fn log(&self, role: Role, text: &str);
    pub(crate) fn log_below(&self, role: Role, text: &str);
}
pub fn write_log(pane: &PtyPane, theme: &Theme, role: Role, text: &str);
pub fn write_log_below(pane: &PtyPane, theme: &Theme, role: Role, text: &str);
// src/tui/markdown/mod.rs
pub fn render(md: &str, width: u16, theme: &Theme) -> Text<'static>;
```

## Files

| File, under `apps/difit-wrapper/` | Create, change or delete | What it holds |
| --- | --- | --- |
| `Cargo.toml`, `Cargo.lock` | Change | `avandar-tui-widgets`, and one pin for the three toolkit crates |
| `src/tui/theme.rs`, `src/tui/theme_tests.rs` | Create | Which theme fits the terminal, with a scripted terminal in the tests |
| `src/tui/mod.rs`, `src/tui/event_loop.rs`, `src/tui/startup/mod.rs`, `src/tui/app/mod.rs` | Change | The theme in `App`: at launch, before the first frame, and late |
| `src/tui/draw.rs`, `draw_help.rs`, `draw_palette.rs`, `start_review/draw.rs` | Change | Roles in place of color constants. The palette's filter cursor counts cells. |
| `src/tui/app/color_tests.rs` | Create | Colors of whole frames and of log lines, by palette |
| `src/tui/app/select_tests.rs`, `src/tui/shortcuts.rs` | Change | The test app has a theme |
| `src/tui/markdown/mod.rs`, `inline.rs`, `table.rs` | Change | Roles, and widths in cells |
| `src/tui/markdown/theme_tests.rs` | Create | Wide characters, long addresses, headings without color |
| `src/tui/app/log.rs` | Create | dif's own lines in the panes, by role |
| `src/tui/app/llm.rs`, `app/review_surface.rs`, `start_review/control.rs`, `startup/mod.rs`, `change_alert.rs` | Change | Words only: the escape codes go |
| `docs/architecture.md`, `features.md`, `keybindings.md`, `integrations.md`, `testing.md` | Change | Roles, `NO_COLOR`, and no color names in descriptions |

## Rules for this slice

- The rules are in the repository's `AGENTS.md` and in
  `apps/difit-wrapper/AGENTS.md`. Comments never mention a plan or an earlier
  version of the code.
- Color and width only. No layout, key, wording or order of anything changes.
- dif keeps its own word wrap in the markdown views, measured in cells. A word
  wider than the pane stays on one row there, because `o` opens the address
  under the cursor from what is drawn.
- `select_tests.rs` is one line under the app's limit of 400. New frame tests go
  in `color_tests.rs`.
- The colors a program uses in its pane are its own and are drawn as they are.

## Tasks

Commands run in `apps/difit-wrapper` unless a step says otherwise.

### Task 1: The theme fits the terminal

**Files:** `src/tui/theme_tests.rs`, `src/tui/theme.rs`, `src/tui/mod.rs`,
`Cargo.toml`, `Cargo.lock`, `src/tui/event_loop.rs`, `src/tui/app/mod.rs`,
`src/tui/app/select_tests.rs`, `src/tui/startup/mod.rs`

- [ ] **Step 1: Write the failing tests**

The scripted terminal answers the background question after a set time, on a
clock of its own, so no test waits. What a person types meanwhile comes out of
the same reader afterwards.

Create `apps/difit-wrapper/src/tui/theme_tests.rs`:

```rust
use std::cell::Cell;
use std::collections::VecDeque;
use std::ffi::OsStr;
use std::rc::Rc;
use std::time::{Duration, Instant};
use std::{io, iter};

use avandar_tui_term::input::{EventSource, InputReader, InputSettings};
use avandar_tui_widgets::style::theme::{Palette, Theme};
use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};

use super::{ask_for_theme, launch_theme, take_late_theme};

/// A terminal whose input comes after a silence, on a clock of its own.
struct ScriptedTerminal {
    clock: Rc<Cell<Instant>>,
    speaks_at: Instant,
    input: VecDeque<Event>,
}

fn key(character: char, modifiers: KeyModifiers) -> Event {
    Event::Key(KeyEvent::new(KeyCode::Char(character), modifiers))
}

/// The answer that names `color`, for example `ffff/ffff/ffff`.
fn answer(color: &str) -> Vec<Event> {
    let words = format!("11;rgb:{color}");
    let words = words.chars().map(|c| key(c, KeyModifiers::NONE));
    let start = key(']', KeyModifiers::ALT);
    let end = key('g', KeyModifiers::CONTROL);
    iter::once(start).chain(words).chain([end]).collect()
}

impl EventSource for ScriptedTerminal {
    fn poll(&mut self, wait: Duration) -> io::Result<bool> {
        let now = self.clock.get();
        let silence = self.speaks_at.saturating_duration_since(now);
        let has_input = !self.input.is_empty() && silence <= wait;
        self.clock.set(now + if has_input { silence } else { wait });
        Ok(has_input)
    }

    fn read(&mut self) -> io::Result<Event> {
        self.input
            .pop_front()
            .ok_or_else(|| io::ErrorKind::UnexpectedEof.into())
    }

    fn now(&self) -> Instant {
        self.clock.get()
    }
}

/// A reader of `input`, which comes after `silence`, and the terminal's clock.
fn reader(
    silence: Duration,
    input: Vec<Event>,
) -> (InputReader<ScriptedTerminal>, Rc<Cell<Instant>>) {
    let clock = Rc::new(Cell::new(Instant::now()));
    let terminal = ScriptedTerminal {
        clock: Rc::clone(&clock),
        speaks_at: clock.get() + silence,
        input: input.into(),
    };
    let reader = InputReader::with_source(terminal, InputSettings::default());
    (reader, clock)
}

#[test]
fn the_palette_follows_the_background_the_terminal_names() {
    for (color, expected) in [
        ("ffff/ffff/ffff", Palette::Light),
        ("1a1a/1b1b/2626", Palette::Dark),
    ] {
        let mut asked = Vec::new();
        let (mut input, _) = reader(Duration::ZERO, answer(color));
        let theme = ask_for_theme(launch_theme(None), &mut input, &mut asked).unwrap();
        assert_eq!(asked, b"\x1b]11;?\x07");
        assert_eq!(theme.palette(), expected, "{color}");
    }
}

#[test]
fn the_first_frame_waits_200_ms_and_a_late_answer_replaces_the_unknown_palette() {
    let (mut input, clock) = reader(Duration::from_secs(1), answer("ffff/ffff/ffff"));
    let asked_at = clock.get();
    let theme = ask_for_theme(launch_theme(None), &mut input, &mut Vec::new()).unwrap();
    assert_eq!(clock.get() - asked_at, Duration::from_millis(200));
    assert_eq!(theme, Theme::from_palette(Palette::Unknown));
    assert!(take_late_theme(&mut input).is_none());
    let late = (0..60).find_map(|_| {
        assert!(
            input
                .next_event(Duration::from_millis(50))
                .unwrap()
                .is_none()
        );
        take_late_theme(&mut input)
    });
    assert_eq!(late.unwrap().palette(), Palette::Light);
}

#[test]
fn keys_typed_while_dif_waits_for_the_answer_are_kept() {
    let typed = ['x', 'y'].map(|character| key(character, KeyModifiers::NONE));
    let around_an_answer = [
        vec![typed[0].clone()],
        answer("ffff/ffff/ffff"),
        vec![typed[1].clone()],
    ];
    for (events, expected) in [
        (around_an_answer.concat(), Palette::Light),
        (typed.to_vec(), Palette::Unknown),
    ] {
        let (mut input, _) = reader(Duration::ZERO, events);
        let theme = ask_for_theme(launch_theme(None), &mut input, &mut Vec::new()).unwrap();
        assert_eq!(theme.palette(), expected);
        for key in &typed {
            let event = input.next_event(Duration::from_millis(50)).unwrap();
            assert_eq!(event.as_ref(), Some(key), "{expected:?}");
        }
    }
}

#[test]
fn no_color_asks_nothing_and_uses_modifiers_only() {
    let mut asked = Vec::new();
    let (mut input, _) = reader(Duration::ZERO, answer("ffff/ffff/ffff"));
    let launch = launch_theme(Some(OsStr::new("1")));
    let theme = ask_for_theme(launch, &mut input, &mut asked).unwrap();
    assert!(asked.is_empty());
    assert_eq!(theme.palette(), Palette::NoColor);
    // An empty value means nothing, as the convention says.
    assert_eq!(
        launch_theme(Some(OsStr::new(""))).palette(),
        Palette::Unknown
    );
}
```

In `apps/difit-wrapper/src/tui/mod.rs`, replace:

```rust
pub mod startup;
```

with:

```rust
pub mod startup;
pub mod theme;
```

- [ ] **Step 2: Run them**

Run:

```sh
cargo test --lib tui::theme
```

Expected: FAIL to compile, with ``file not found for module `theme` ``.

- [ ] **Step 3: Depend on the crate**

In `apps/difit-wrapper/Cargo.toml`, before:

```toml
clap = { version = "4", features = ["derive", "env"] }
```

add:

```toml
# Colors by role for the terminal's background, and text measured in cells.
avandar-tui-widgets = { git = "https://github.com/AvandarLabs/avandar-tui-kit", rev = "0000000000000000000000000000000000000000" }
```

- [ ] **Step 4: Pin all three to the newest commit of the toolkit's `main`**

Run:

```sh
TOOLKIT_REV="$(git ls-remote https://github.com/AvandarLabs/avandar-tui-kit refs/heads/main | cut -f1)"
TOOLKIT_REV="$TOOLKIT_REV" perl -pi -e 's/(avandar-tui-kit", rev = ")[0-9a-f]{40}/$1$ENV{TOOLKIT_REV}/' Cargo.toml
cargo update -p avandar-tui-term -p ratatui-mouse
git diff Cargo.toml Cargo.lock
```

Expected: the three `rev` values are the same 40 characters. In the lockfile
`avandar-tui-widgets` and what it needs are new, the two other toolkit crates
have the new commit, and no other package changes its version.

- [ ] **Step 5: Pick the theme**

Create `apps/difit-wrapper/src/tui/theme.rs`:

```rust
//! What dif's colors follow: the terminal's background and `NO_COLOR`.
//!
//! dif names a role for everything it draws, and the theme decides how a role
//! looks. The app holds one theme and hands it to every draw. It starts without
//! a background, the event loop asks the terminal for one before the first
//! frame, and an answer that comes later gives a new theme.

use std::ffi::OsStr;
use std::io::Write;

use anyhow::Result;
use avandar_tui_term::colors::{BackgroundColor, BackgroundSettings};
use avandar_tui_term::environment::is_color_disabled;
use avandar_tui_term::input::{EventSource, InputReader};
use avandar_tui_widgets::style::theme::{Palette, Theme};
use ratatui::style::Color;

/// The theme before the terminal said anything, given the value of `NO_COLOR`.
#[must_use]
pub fn launch_theme(no_color: Option<&OsStr>) -> Theme {
    Theme::from_background(None, is_color_disabled(no_color))
}

/// Ask the terminal for its background and return the theme that fits it.
/// `launch` stays as it is without an answer, and when colors are off, which
/// also leaves the question out.
pub(super) fn ask_for_theme<S: EventSource>(
    launch: Theme,
    input: &mut InputReader<S>,
    writer: &mut impl Write,
) -> Result<Theme> {
    if launch.palette() == Palette::NoColor {
        return Ok(launch);
    }
    let answer = input.request_background(writer, &BackgroundSettings::default())?;
    Ok(answer.map_or(launch, theme_on))
}

/// The theme for a background the terminal named after the first frame, once.
pub(super) fn take_late_theme<S: EventSource>(input: &mut InputReader<S>) -> Option<Theme> {
    input.take_late_background().map(theme_on)
}

fn theme_on(background: BackgroundColor) -> Theme {
    Theme::from_background(Some(Color::from(background)), false)
}

#[cfg(test)]
#[path = "theme_tests.rs"]
mod tests;
```

- [ ] **Step 6: Keep it in the app**

The question goes out after the terminal is in raw mode and before the first
frame. A terminal that is silent costs one short wait at launch.

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
use super::main_diff_view::MainDiffView;
```

with:

```rust
use super::main_diff_view::MainDiffView;
use avandar_tui_widgets::style::theme::Theme;
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
    pub start_review: Option<StartReviewModal>,
```

with:

```rust
    pub start_review: Option<StartReviewModal>,
    /// How each role looks on this terminal. Every draw and log line reads it.
    pub theme: Theme,
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
use super::start_review::StartReviewModal;
```

with:

```rust
use super::start_review::StartReviewModal;
use super::theme::launch_theme;
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
        prompts: panes.prompts,
```

with:

```rust
        prompts: panes.prompts,
        theme: launch_theme(std::env::var_os("NO_COLOR").as_deref()),
```

In `apps/difit-wrapper/src/tui/event_loop.rs`, replace:

```rust

use std::time::{Duration, Instant};
```

with:

```rust

use std::io::stdout;
use std::time::{Duration, Instant};
```

In `apps/difit-wrapper/src/tui/event_loop.rs`, replace:

```rust
use super::terminal::{DrawingTerminal, repaint_after_background_panic};
```

with:

```rust
use super::terminal::{DrawingTerminal, repaint_after_background_panic};
use super::theme::{ask_for_theme, take_late_theme};
```

In `apps/difit-wrapper/src/tui/event_loop.rs`, replace:

```rust
    input.settings_mut().paste_burst = None;
```

with:

```rust
    input.settings_mut().paste_burst = None;
    app.theme = ask_for_theme(app.theme, &mut input, &mut stdout())?;
```

In `apps/difit-wrapper/src/tui/event_loop.rs`, replace:

```rust
            dispatch_input(app, &event, Instant::now(), &mut crate::clipboard::copy);
```

with:

```rust
            dispatch_input(app, &event, Instant::now(), &mut crate::clipboard::copy);
        }
        if let Some(theme) = take_late_theme(&mut input) {
            app.theme = theme;
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
use avandar_tui_term::clipboard::CopyDelivery;
```

with:

```rust
use avandar_tui_term::clipboard::CopyDelivery;
use avandar_tui_widgets::style::theme::{Palette, Theme};
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
        start_review: None,
```

with:

```rust
        start_review: None,
        theme: Theme::from_palette(Palette::Dark),
```

- [ ] **Step 7: Run the tests**

Run:

```sh
cargo test --lib tui::
```

Expected: PASS, 125 tests. Four of them are in `tui::theme`.

- [ ] **Step 8: Commit**

```sh
git add Cargo.toml Cargo.lock src/tui/theme.rs src/tui/theme_tests.rs src/tui/mod.rs src/tui/event_loop.rs src/tui/app/mod.rs src/tui/app/select_tests.rs src/tui/startup/mod.rs
git commit -m "feat(difit-wrapper): ask the terminal for its background"
```

### Task 2: Panes, status line and modals

**Files:** `src/tui/app/color_tests.rs`, `src/tui/app/select_tests.rs`,
`src/tui/draw.rs`, `src/tui/draw_help.rs`, `src/tui/draw_palette.rs`,
`src/tui/start_review/draw.rs`, `src/tui/shortcuts.rs`, `src/tui/theme.rs`

- [ ] **Step 1: Write the failing tests**

Whole frames are checked: without colors no cell has one, and the same frame
takes the colors of either background. The palette's cursor follows cells, so it
stands right after a filter with wide characters. The tests that call a draw
function hand it a theme.

Create `apps/difit-wrapper/src/tui/app/color_tests.rs`:

```rust
//! The colors of whole frames, by palette.

use avandar_tui_widgets::style::theme::{Palette, Role, Theme};
use ratatui::buffer::Buffer;
use ratatui::style::{Color, Modifier};

use super::{App, fixture, frame};
use crate::tui::palette::PaletteState;
use crate::tui::start_review::StartReviewModal;

/// A frame of each thing dif draws itself: both panes, then every overlay.
fn frames(app: &mut App) -> Vec<Buffer> {
    let mut buffers = vec![frame(app).backend().buffer().clone()];
    app.palette = Some(PaletteState::new());
    buffers.push(frame(app).backend().buffer().clone());
    app.palette = None;
    app.help_open = true;
    buffers.push(frame(app).backend().buffer().clone());
    app.help_open = false;
    app.start_review = Some(StartReviewModal::new(&app.prompts, ".".into()));
    buffers.push(frame(app).backend().buffer().clone());
    app.start_review = None;
    buffers
}

#[test]
fn no_frame_has_a_color_when_colors_are_off() {
    let (_dir, mut app) = fixture();
    app.theme = Theme::from_palette(Palette::NoColor);
    // What a program draws in its pane is its own, so the pane is empty.
    app.llm = None;
    app.open_url = Some("http://127.0.0.1:4675/".into());
    for buffer in frames(&mut app) {
        for cell in buffer.content() {
            assert_eq!((cell.fg, cell.bg), (Color::Reset, Color::Reset), "{cell:?}");
        }
    }
}

#[test]
fn the_same_frame_takes_the_colors_of_the_terminals_background() {
    let (_dir, mut app) = fixture();
    for background in [Color::Rgb(255, 255, 255), Color::Rgb(26, 27, 38)] {
        app.theme = Theme::from_background(Some(background), false);
        let buffer = frame(&mut app).backend().buffer().clone();
        // The agent pane has the focus, so its corner has the accent.
        let corner = &buffer[(50, 0)];
        assert_eq!(Some(corner.fg), app.theme.style(Role::Accent).fg);
        assert!(corner.modifier.contains(Modifier::BOLD));
        assert_eq!(Some(buffer[(0, 0)].fg), app.theme.style(Role::Muted).fg);
    }
}
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust

#[path = "forward_tests.rs"]
```

with:

```rust

#[path = "color_tests.rs"]
mod colors;
#[path = "forward_tests.rs"]
```

In `apps/difit-wrapper/src/tui/draw_palette.rs`, replace:

```rust
mod tests {
```

with:

```rust
mod tests {
    use avandar_tui_widgets::style::theme::Palette;
```

In `apps/difit-wrapper/src/tui/draw_palette.rs`, replace:

```rust
    fn rendered_text(state: &PaletteState) -> String {
        let mut terminal = Terminal::new(TestBackend::new(100, 40)).expect("test terminal");
        terminal
            .draw(|f| draw_palette(f, state, f.area()))
            .expect("draw palette");
```

with:

```rust
    fn rendered(state: &PaletteState) -> Terminal<TestBackend> {
        let theme = Theme::from_palette(Palette::Dark);
        let mut terminal = Terminal::new(TestBackend::new(100, 40)).expect("test terminal");
        terminal
            .draw(|f| draw_palette(f, state, f.area(), &theme))
            .expect("draw palette");
        terminal
    }

    fn rendered_text(state: &PaletteState) -> String {
        let terminal = rendered(state);
```

In `apps/difit-wrapper/src/tui/draw_palette.rs`, replace:

```rust
    }
}
```

with:

```rust
    }

    #[test]
    fn the_cursor_follows_the_cells_of_the_filter() {
        let mut empty = rendered(&PaletteState::new());
        let start = empty.get_cursor_position().expect("cursor");
        let mut state = PaletteState::new();
        for character in "日本".chars() {
            state.append(character);
        }
        let end = rendered(&state).get_cursor_position().expect("cursor");
        assert_eq!(end.x, start.x + 4);
    }
}
```

In `apps/difit-wrapper/src/tui/shortcuts.rs`, replace:

```rust
        use ratatui::{Terminal, backend::TestBackend};

        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal
            .draw(|f| crate::tui::draw_help::draw_help(f, f.area()))
```

with:

```rust
        use avandar_tui_widgets::style::theme::{Palette, Theme};
        use ratatui::{Terminal, backend::TestBackend};

        let theme = Theme::from_palette(Palette::Dark);
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal
            .draw(|f| crate::tui::draw_help::draw_help(f, f.area(), &theme))
```

In `apps/difit-wrapper/src/tui/start_review/draw.rs`, replace:

```rust
mod tests {
```

with:

```rust
mod tests {
    use avandar_tui_widgets::style::theme::Palette;
    use ratatui::style::Style;

```

In `apps/difit-wrapper/src/tui/start_review/draw.rs`, replace:

```rust
        button_row(choice)
```

with:

```rust
        button_row(choice, &Theme::from_palette(Palette::Dark))
```

In `apps/difit-wrapper/src/tui/start_review/draw.rs`, replace:

```rust
        let lines = build_lines(&StartReviewModal::new(
```

with:

```rust
        let modal = StartReviewModal::new(
```

In `apps/difit-wrapper/src/tui/start_review/draw.rs`, replace:

```rust
        ));
```

with:

```rust
        );
        let lines = build_lines(&modal, &Theme::from_palette(Palette::Dark));
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
mod tests {
```

with:

```rust
mod tests {
    use avandar_tui_widgets::style::theme::{Palette, Theme};

```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
        let text: String = review_url_line("http://127.0.0.1:4675/")
```

with:

```rust
        let theme = Theme::from_palette(Palette::Dark);
        let text: String = review_url_line("http://127.0.0.1:4675/", &theme)
```

- [ ] **Step 2: Run them**

Run:

```sh
cargo test --lib tui::
```

Expected: FAIL to compile, with
``this function takes 1 argument but 2 arguments were supplied``.

- [ ] **Step 3: Name the look dif uses most**

In `apps/difit-wrapper/src/tui/theme.rs`, replace:

```rust
use avandar_tui_widgets::style::theme::{Palette, Theme};
use ratatui::style::Color;
```

with:

```rust
use avandar_tui_widgets::style::theme::{Palette, Role, Theme};
use ratatui::style::{Color, Modifier, Style};
```

In `apps/difit-wrapper/src/tui/theme.rs`, replace:

```rust

#[cfg(test)]
```

with:

```rust

/// The accent in bold: a key, the active tab, the focused border, the chosen
/// row.
pub(super) const fn emphasis(theme: &Theme) -> Style {
    theme.style(Role::Accent).add_modifier(Modifier::BOLD)
}

#[cfg(test)]
```

- [ ] **Step 4: Draw through roles**

A key, the active tab, the focused border and the chosen row have the emphasis.
Titles are `Heading`, labels, hints and unfocused borders are `Muted`, the
separators are `Faint`, a notice is `Value`, a modal's border is `Accent`, and
the drag highlight is `Selected`.

**ATK-35.** Check the toolkit's `docs/testing.md` judgments row at the pin.
The prerequisite toolkit slice replaces "The light and the dark palette read
well on their background, and the unknown palette on both" with "The light
and the dark palette read well on their background, and the unknown palette
on both. A selected row without a marker is seen at a glance on pure black
(#000000) and on pure white". Keep that edit in the toolkit.

Extend the frame test in `src/tui/app/color_tests.rs` before changing
`draw.rs`. Use the drag fixture from the selection tests to highlight a
known cell with no marker and leave its neighbor unselected. With
`Theme::from_background(Some(Color::Rgb(0, 0, 0)), false)` require the
rendered highlight background to match `Role::Selected` and have contrast
at least 1.30 to 1 against black. For RGB(34,34,34) the ratio is
`(((34.0_f64 / 255.0 + 0.055) / 1.055).powf(2.4) + 0.05) / 0.05`.
Assert the unselected cell is unchanged. Repeat on white with its darker
band. Run `cargo test --lib the_same_frame_takes_the_colors_of_the_terminals_background`
before and after and check that the named frame test ran. The fixed-color highlight must fail first.

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
```

with:

```rust
use avandar_tui_widgets::style::theme::{Role, Theme};
use avandar_tui_widgets::style::width::cell_width;
use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::Modifier;
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
use super::shortcuts::{self, Group};
```

with:

```rust
use super::shortcuts::{self, Group};
use super::theme::emphasis;
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
        Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).split(root[0]);
```

with:

```rust
        Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).split(root[0]);
    let theme = app.theme;
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
        highlight.render(f.buffer_mut(), Style::new().bg(Color::Rgb(62, 88, 140)));
```

with:

```rust
        highlight.render(f.buffer_mut(), theme.style(Role::Selected));
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
    draw_statusline(f, root[1], status);
```

with:

```rust
    draw_statusline(f, root[1], status, &theme);
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
        super::draw_palette::draw_palette(f, palette, f.area());
    }
    if app.help_open {
        super::draw_help::draw_help(f, f.area());
```

with:

```rust
        super::draw_palette::draw_palette(f, palette, f.area(), &theme);
    }
    if app.help_open {
        super::draw_help::draw_help(f, f.area(), &theme);
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
        super::start_review::draw_start_review(f, modal, f.area());
```

with:

```rust
        super::start_review::draw_start_review(f, modal, f.area(), &theme);
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
fn draw_statusline(f: &mut Frame, area: Rect, notice: Option<&str>) {
    let key = Style::new()
        .fg(Color::Rgb(255, 199, 119))
        .add_modifier(Modifier::BOLD);
    let lbl = Style::new().fg(Color::Rgb(154, 165, 199));
    let sep = Style::new().fg(Color::Rgb(78, 92, 122));
```

with:

```rust
fn draw_statusline(f: &mut Frame, area: Rect, notice: Option<&str>, theme: &Theme) {
    let key = emphasis(theme);
    let lbl = theme.style(Role::Muted);
    let sep = theme.style(Role::Faint);
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
        left.push(Span::styled(text.to_owned(), key));
```

with:

```rust
        left.push(Span::styled(text.to_owned(), theme.style(Role::Value)));
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
    let block = bordered(&title, focused);
```

with:

```rust
    let block = bordered(&title, focused, &app.theme);
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
    f.render_widget(Paragraph::new(tab_strip(app.active_diff_view)), rows[0]);
    if let Some(url) = app.open_url.as_deref() {
        f.render_widget(Paragraph::new(review_url_line(url)), rows[1]);
```

with:

```rust
    let strip = tab_strip(app.active_diff_view, &app.theme);
    f.render_widget(Paragraph::new(strip), rows[0]);
    if let Some(url) = app.open_url.as_deref() {
        f.render_widget(Paragraph::new(review_url_line(url, &app.theme)), rows[1]);
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
            &mut app.test_plan,
```

with:

```rust
            &mut app.test_plan,
            &app.theme,
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
            &mut app.guide,
```

with:

```rust
            &mut app.guide,
            &app.theme,
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
        let width = u16::try_from(view.label().len()).unwrap_or_default();
```

with:

```rust
        let width = u16::try_from(cell_width(view.label())).unwrap_or_default();
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
fn tab_strip(active: MainDiffView) -> Line<'static> {
    let dim = Style::new().fg(Color::Rgb(122, 134, 173));
```

with:

```rust
fn tab_strip(active: MainDiffView, theme: &Theme) -> Line<'static> {
    let dim = theme.style(Role::Muted);
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
        let style = if *v == active {
            Style::new()
                .fg(Color::Rgb(255, 199, 119))
                .add_modifier(Modifier::BOLD)
        } else {
            dim
        };
```

with:

```rust
        let style = if *v == active { emphasis(theme) } else { dim };
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
fn review_url_line(url: &str) -> Line<'static> {
    let dim = Style::new().fg(Color::Rgb(122, 134, 173));
```

with:

```rust
fn review_url_line(url: &str, theme: &Theme) -> Line<'static> {
    let dim = theme.style(Role::Muted);
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
            Style::new()
                .fg(Color::Rgb(130, 170, 255))
                .add_modifier(Modifier::UNDERLINED),
```

with:

```rust
            theme.style(Role::Accent).add_modifier(Modifier::UNDERLINED),
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
    doc: &mut super::guide::Guide,
```

with:

```rust
    doc: &mut super::guide::Guide,
    theme: &Theme,
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
        let hint = Style::default().fg(Color::Rgb(122, 134, 173));
```

with:

```rust
        let hint = theme.style(Role::Muted);
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
fn draw_llm(f: &mut Frame, area: Rect, app: &mut App) {
```

with:

```rust
fn draw_llm(f: &mut Frame, area: Rect, app: &mut App) {
    let theme = app.theme;
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
        let content = render_pane(f, area, &title, llm, focused);
```

with:

```rust
        let block = bordered(&title, focused, &theme);
        let content = render_pane(f, area, block, llm, focused);
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
        let block = bordered(&title, focused);
```

with:

```rust
        let block = bordered(&title, focused, &theme);
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
fn render_pane(f: &mut Frame, area: Rect, title: &str, pane: &mut PtyPane, focused: bool) -> Rect {
    let block = bordered(title, focused);
```

with:

```rust
fn render_pane(
    f: &mut Frame,
    area: Rect,
    block: Block<'_>,
    pane: &mut PtyPane,
    focused: bool,
) -> Rect {
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
/// A bordered block whose border brightens when focused.
fn bordered(title: &str, focused: bool) -> Block<'_> {
    let border_style = if focused {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default().fg(Color::DarkGray)
```

with:

```rust
/// A bordered block whose border stands out when focused.
fn bordered<'a>(title: &'a str, focused: bool, theme: &Theme) -> Block<'a> {
    let border_style = if focused {
        emphasis(theme)
    } else {
        theme.style(Role::Muted)
```

Replace all of `apps/difit-wrapper/src/tui/draw_help.rs` with:

```rust
//! The `Alt+S` keyboard-shortcuts help modal.
//!
//! A centered, bordered box over the two panes listing every binding grouped by
//! surface (from [`super::shortcuts`]). Read-only; `Esc` / `Alt+S` / `Ctrl+C`
//! close it (handled in `event_loop`). Mirrors the palette modal's chrome.

use avandar_tui_widgets::style::theme::{Role, Theme};
use ratatui::{
    Frame,
    layout::Rect,
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
};

use super::modal_layout::centered_rect;
use super::shortcuts::{self, Group};
use super::theme::emphasis;

/// Render the shortcuts help modal centered over `area`.
pub fn draw_help(f: &mut Frame, area: Rect, theme: &Theme) {
    let lines = build_lines(theme);
    let content_h = u16::try_from(lines.len()).unwrap_or(u16::MAX);
    // borders (2) around the content.
    let height = content_h.saturating_add(2).min(area.height);
    let width = 66.min(area.width);
    let modal = centered_rect(width, height, area);
    f.render_widget(Clear, modal);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.style(Role::Accent))
        .title(Line::from(vec![
            Span::raw(" "),
            Span::styled("Keyboard shortcuts", theme.style(Role::Heading)),
            Span::styled("  ·  Esc to close ", theme.style(Role::Muted)),
        ]));
    let inner = block.inner(modal);
    f.render_widget(block, modal);
    f.render_widget(Paragraph::new(lines), inner);
}

/// Build the grouped shortcut lines: a heading per [`Group::ORDER`], then each
/// binding as `keys` (bold, padded) + `desc` (dim).
fn build_lines(theme: &Theme) -> Vec<Line<'static>> {
    let heading = theme.style(Role::Heading);
    let key = emphasis(theme);
    let desc = theme.style(Role::Muted);

    let mut lines: Vec<Line<'static>> = Vec::new();
    for (gi, group) in Group::ORDER.iter().enumerate() {
        if gi > 0 {
            lines.push(Line::default());
        }
        lines.push(Line::from(Span::styled(group.title(), heading)));
        for s in shortcuts::in_group(*group) {
            lines.push(Line::from(vec![
                Span::raw("  "),
                Span::styled(format!("{:<15}", s.keys), key),
                Span::styled(s.desc, desc),
            ]));
        }
    }
    lines
}
```

Replace all of `apps/difit-wrapper/src/tui/draw_palette.rs` with:

```rust
//! Drawing the global command-palette modal.
//!
//! A centered, bordered box over the two panes: a filter input, a separator,
//! the numbered command list, and a key-hint footer. Adapted from the `tasks`
//! shell's palette renderer, minus its task-context subtitle.

use avandar_tui_widgets::style::theme::{Role, Theme};
use avandar_tui_widgets::style::width::cell_width;
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::Style,
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
};

use super::modal_layout::centered_rect;
use super::palette::PaletteState;
use super::theme::emphasis;

/// Render the command palette centered over `area`.
pub fn draw_palette(f: &mut Frame, state: &PaletteState, area: Rect, theme: &Theme) {
    let entries = state.numbered_entries();
    // Outer height: two borders + filter + separator + footer = 5 + list rows.
    let list_h = u16::try_from(entries.len()).unwrap_or(u16::MAX);
    let height = list_h.saturating_add(5).max(7).min(area.height);
    let modal = centered_rect(60.min(area.width), height, area);
    f.render_widget(Clear, modal);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.style(Role::Accent))
        .title(Line::from(vec![
            Span::raw(" "),
            Span::styled(state.title(), theme.style(Role::Heading)),
            Span::raw(" "),
        ]));
    let inner = block.inner(modal);
    f.render_widget(block, modal);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // filter
            Constraint::Length(1), // separator
            Constraint::Min(1),    // list
            Constraint::Length(1), // footer
        ])
        .split(inner);

    // Filter input with a visible cursor.
    let filter_area = chunks[0];
    let prompt = Line::from(vec![
        Span::styled(" > ", theme.style(Role::Prompt)),
        Span::styled(state.filter().to_owned(), theme.style(Role::Value)),
    ]);
    f.render_widget(Paragraph::new(prompt), filter_area);
    let cursor_x = filter_area
        .x
        .saturating_add(3)
        .saturating_add(u16::try_from(cell_width(state.filter())).unwrap_or(u16::MAX))
        .min(filter_area.x + filter_area.width.saturating_sub(1));
    f.set_cursor_position((cursor_x, filter_area.y));

    // Separator.
    let sep_area = chunks[1];
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "─".repeat(usize::from(sep_area.width)),
            theme.style(Role::Faint),
        ))),
        sep_area,
    );

    render_list(f, &entries, state.selected(), chunks[2], theme);
    f.render_widget(Paragraph::new(footer(theme)), chunks[3]);
}

/// The palette's key-hint footer.
fn footer(theme: &Theme) -> Line<'static> {
    let key = emphasis(theme);
    let dim = theme.style(Role::Muted);
    Line::from(vec![
        Span::raw(" "),
        Span::styled("↑↓", key),
        Span::styled(" navigate  ", dim),
        Span::styled("Enter", key),
        Span::styled(" run  ", dim),
        Span::styled("Esc", key),
        Span::styled(" close", dim),
    ])
}

/// Render the numbered command rows, highlighting the selection. Each row's
/// direct-key shortcut (if any) is shown dimmed as `[…]`, matching the `tasks`
/// shell.
fn render_list(
    f: &mut Frame,
    entries: &[(String, Option<&'static str>)],
    selected: usize,
    area: Rect,
    theme: &Theme,
) {
    if entries.is_empty() {
        f.render_widget(
            Paragraph::new(Line::from(Span::styled(
                "  no matches",
                theme.style(Role::Muted),
            ))),
            area,
        );
        return;
    }
    let active = emphasis(theme);
    let inactive = Style::default();
    // The shortcut hint stays dim regardless of selection: it is metadata, not
    // part of the focused-row emphasis.
    let hint = theme.style(Role::Muted);
    let lines: Vec<Line<'_>> = entries
        .iter()
        .enumerate()
        .map(|(i, (label, shortcut))| {
            let (prefix, style) = if i == selected {
                (" ▎ ", active)
            } else {
                ("   ", inactive)
            };
            let mut spans = vec![
                Span::styled(prefix, style),
                Span::styled(label.clone(), style),
            ];
            if let Some(key) = shortcut {
                spans.push(Span::styled(format!("  [{key}]"), hint));
            }
            Line::from(spans)
        })
        .collect();
    f.render_widget(Paragraph::new(lines), area);
}

#[cfg(test)]
mod tests {
    use avandar_tui_widgets::style::theme::Palette;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use super::*;
    use crate::tui::palette::PALETTE_COMMANDS;

    fn rendered(state: &PaletteState) -> Terminal<TestBackend> {
        let theme = Theme::from_palette(Palette::Dark);
        let mut terminal = Terminal::new(TestBackend::new(100, 40)).expect("test terminal");
        terminal
            .draw(|f| draw_palette(f, state, f.area(), &theme))
            .expect("draw palette");
        terminal
    }

    fn rendered_text(state: &PaletteState) -> String {
        let terminal = rendered(state);
        let buffer = terminal.backend().buffer();
        buffer
            .content()
            .chunks(usize::from(buffer.area.width))
            .map(|row| {
                row.iter()
                    .map(ratatui::buffer::Cell::symbol)
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn every_command_row_fits_in_the_modal() {
        let text = rendered_text(&PaletteState::new());
        for (number, command) in PALETTE_COMMANDS.iter().enumerate() {
            let row = format!("{}. {}", number + 1, command.label);
            assert!(text.contains(&row), "missing palette row {row:?}:\n{text}");
        }
    }

    #[test]
    fn the_cursor_follows_the_cells_of_the_filter() {
        let mut empty = rendered(&PaletteState::new());
        let start = empty.get_cursor_position().expect("cursor");
        let mut state = PaletteState::new();
        for character in "日本".chars() {
            state.append(character);
        }
        let end = rendered(&state).get_cursor_position().expect("cursor");
        assert_eq!(end.x, start.x + 4);
    }
}
```

Replace all of `apps/difit-wrapper/src/tui/start_review/draw.rs` with:

```rust
//! Rendering for the launch-time "start a diff review?" modal.
//!
//! A centred, bordered box over both panes with a row of review actions, sharing
//! the palette and help modals' chrome and their placement helper. State and
//! wording live in [`modal`](super::modal); key handling in
//! [`keys`](super::keys).

use avandar_tui_widgets::style::theme::{Role, Theme};
use ratatui::{
    Frame,
    layout::Rect,
    style::Modifier,
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap},
};

use super::modal::{self, Choice, StartReviewModal};
use crate::tui::modal_layout::centered_rect;
use crate::tui::theme::emphasis;

/// Left indent shared by every row, so the modal's text lines up.
const INDENT: &str = "  ";
/// Modal width before clamping to the terminal.
const WIDTH: u16 = 70;

/// Render the start-review modal centred over `area`.
pub fn draw_start_review(
    f: &mut Frame,
    start_review_modal: &StartReviewModal,
    area: Rect,
    theme: &Theme,
) {
    let lines = build_lines(start_review_modal, theme);
    // Wrapping can push the body past its line count, so reserve the borders
    // (2), the leading padding row, and a little slack for a wrapped sentence.
    let content_height = u16::try_from(lines.len()).unwrap_or(u16::MAX);
    let height = content_height.saturating_add(5).min(area.height);
    let modal_area = centered_rect(WIDTH, height, area);
    f.render_widget(Clear, modal_area);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.style(Role::Accent))
        .title(Line::from(vec![
            Span::raw(" "),
            Span::styled(modal::title(), theme.style(Role::Heading)),
            Span::raw(" "),
        ]));
    let inner = block.inner(modal_area);
    f.render_widget(block, modal_area);
    // Wrapped, not pre-wrapped: an unbounded comparison label or a narrow
    // terminal must reflow rather than truncate the sentence naming the diff.
    f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
}

/// The modal's rows: a padding row, the body, the buttons, then the key hints.
fn build_lines(start_review_modal: &StartReviewModal, theme: &Theme) -> Vec<Line<'static>> {
    let body = modal::body_lines(start_review_modal.comparison_label())
        .into_iter()
        .map(|text| Line::from(vec![Span::raw(INDENT), Span::raw(text)]));

    std::iter::once(Line::default())
        .chain(body)
        .chain([
            Line::default(),
            button_row(start_review_modal.choice(), theme),
            Line::default(),
            Line::from(vec![
                Span::raw(INDENT),
                Span::styled(
                    "p prepare · c critique · n not now · ←/→ move · enter choose",
                    theme.style(Role::Muted),
                ),
            ]),
        ])
        .collect()
}

/// Review action buttons with the current choice emphasized.
fn button_row(choice: Choice, theme: &Theme) -> Line<'static> {
    Line::from(vec![
        Span::raw(INDENT),
        button("Prepare", choice == Choice::Prepare, theme),
        Span::raw("   "),
        button("Critique", choice == Choice::Critique, theme),
        Span::raw("   "),
        button("Not now", choice == Choice::NotNow, theme),
    ])
}

/// One button. The chosen one is filled with the accent.
fn button(label: &str, selected: bool, theme: &Theme) -> Span<'static> {
    let text = format!("  {label}  ");
    let style = if selected {
        emphasis(theme).add_modifier(Modifier::REVERSED)
    } else {
        theme.style(Role::Muted)
    };
    Span::styled(text, style)
}

#[cfg(test)]
mod tests {
    use avandar_tui_widgets::style::theme::Palette;
    use ratatui::style::Style;

    use super::*;

    /// The rendered style of the button whose label contains `label`.
    fn button_style(choice: Choice, label: &str) -> Style {
        button_row(choice, &Theme::from_palette(Palette::Dark))
            .spans
            .iter()
            .find(|span| span.content.contains(label))
            .expect("the row renders all review actions")
            .style
    }

    #[test]
    fn exactly_the_selected_button_is_emphasised() {
        for (choice, selected) in [
            (Choice::Prepare, "Prepare"),
            (Choice::Critique, "Critique"),
            (Choice::NotNow, "Not now"),
        ] {
            for label in ["Prepare", "Critique", "Not now"] {
                assert_eq!(
                    button_style(choice, label)
                        .add_modifier
                        .contains(Modifier::BOLD),
                    label == selected
                );
            }
        }
    }

    #[test]
    fn every_row_shares_the_same_left_indent() {
        let modal = StartReviewModal::new(
            &crate::inject::prompt::PromptTarget {
                agent: crate::session::AgentKind::Claude,
                comparison: "develop".into(),
            },
            "@ develop".to_owned(),
        );
        let lines = build_lines(&modal, &Theme::from_palette(Palette::Dark));

        let indents: Vec<String> = lines
            .iter()
            .filter(|line| !line.spans.is_empty())
            .map(|line| {
                line.spans
                    .first()
                    .map(|span| span.content.to_string())
                    .unwrap_or_default()
            })
            .collect();

        assert!(
            !indents.is_empty(),
            "the modal renders at least one row of content"
        );
        assert!(
            indents.iter().all(|indent| indent == INDENT),
            "body, buttons, and hints must all start at the same column"
        );
    }
}
```

- [ ] **Step 5: Run the tests**

Run:

```sh
cargo test --lib tui::
```

Expected: PASS, 128 tests.

- [ ] **Step 6: Commit**

```sh
git add src/tui/theme.rs src/tui/draw.rs src/tui/draw_help.rs src/tui/draw_palette.rs src/tui/start_review/draw.rs src/tui/shortcuts.rs src/tui/app/color_tests.rs src/tui/app/select_tests.rs
git commit -m "feat(difit-wrapper): draw the panes and modals through roles"
```

### Task 3: The guide and the test plan

**Files:** `src/tui/markdown/theme_tests.rs`, `src/tui/markdown/mod.rs`,
`src/tui/markdown/inline.rs`, `src/tui/markdown/table.rs`, `src/tui/draw.rs`

- [ ] **Step 1: Write the failing tests**

Create `apps/difit-wrapper/src/tui/markdown/theme_tests.rs`:

```rust
//! Cells and roles, for text whose characters are not one cell wide.

use avandar_tui_widgets::style::theme::{Palette, Theme};
use ratatui::text::Line;

use super::render;

/// Each drawn row, without the blanks at its end.
fn rows(md: &str, width: u16) -> Vec<String> {
    render(md, width, &Theme::from_palette(Palette::Dark))
        .lines
        .iter()
        .map(|line| line.to_string().trim_end().to_owned())
        .collect()
}

#[test]
fn wide_characters_wrap_by_cells() {
    // Each character takes two cells, so three of them fit in seven.
    let expected = ["日本", "語日", "本語"];
    assert_eq!(rows("日本 語日 本語", 7)[..3], expected);
}

#[test]
fn table_borders_line_up_beside_wide_characters() {
    let md = "| a | b |\n| --- | --- |\n| 日本 | x |\n| y | z |";
    let widths: Vec<usize> = rows(md, 40)
        .iter()
        .filter(|row| !row.is_empty())
        .map(|row| Line::from(row.as_str()).width())
        .collect();
    assert_eq!(widths, [12; 6]);
}

#[test]
fn a_cut_cell_keeps_its_column_width() {
    let widths: Vec<usize> = rows("| 日本語日本語 |\n| --- |", 9)
        .iter()
        .filter(|row| !row.is_empty())
        .map(|row| Line::from(row.as_str()).width())
        .collect();
    assert_eq!(widths, [9; 4]);
}

#[test]
fn an_address_wider_than_the_pane_stays_on_one_row() {
    let address = "https://example.com/a/very/long/path";
    let rows = rows(&format!("see {address} now"), 16);
    assert!(rows.iter().any(|row| row == address), "{rows:?}");
}

#[test]
fn heading_levels_differ_without_color() {
    let theme = Theme::from_palette(Palette::NoColor);
    let [first, second, third] = ["# a", "## a", "### a"].map(|md| {
        let text = render(md, 20, &theme);
        text.lines
            .iter()
            .flat_map(|line| &line.spans)
            .next()
            .unwrap()
            .style
    });
    assert_ne!(first, second);
    assert_ne!(second, third);
    assert!(
        [first, second, third]
            .iter()
            .all(|style| style.fg.is_none())
    );
}
```

In `apps/difit-wrapper/src/tui/markdown/mod.rs`, replace:

```rust
    use super::*;
```

with:

```rust
    use avandar_tui_widgets::style::theme::Palette;

    use super::*;

    fn dark() -> Theme {
        Theme::from_palette(Palette::Dark)
    }
```

In `apps/difit-wrapper/src/tui/markdown/mod.rs`, replace:

```rust
        let t = render("# Group 1", 60);
```

with:

```rust
        let t = render("# Group 1", 60, &dark());
```

In `apps/difit-wrapper/src/tui/markdown/mod.rs`, replace:

```rust
        let t = render("a **strong** word", 60);
```

with:

```rust
        let t = render("a **strong** word", 60, &dark());
```

In `apps/difit-wrapper/src/tui/markdown/mod.rs`, replace:

```rust
        let t = render("- alpha\n- beta", 60);
```

with:

```rust
        let t = render("- alpha\n- beta", 60, &dark());
```

In `apps/difit-wrapper/src/tui/markdown/mod.rs`, replace:

```rust
        let out = plain(&render(md, 60));
```

with:

```rust
        let out = plain(&render(md, 60, &dark()));
```

In `apps/difit-wrapper/src/tui/markdown/mod.rs`, replace:

```rust
        let t = render("one two three four five six seven eight nine ten", 16);
        for l in &t.lines {
            let w: usize = l.iter().map(|s| s.content.chars().count()).sum();
```

with:

```rust
        let t = render(
            "one two three four five six seven eight nine ten",
            16,
            &dark(),
        );
        for l in &t.lines {
            let w: usize = l.iter().map(|s| cell_width(&s.content)).sum();
```

In `apps/difit-wrapper/src/tui/markdown/mod.rs`, replace:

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

#[cfg(test)]
mod theme_tests;
```

In `apps/difit-wrapper/src/tui/markdown/table.rs`, replace:

```rust
mod tests {
```

with:

```rust
mod tests {
    use avandar_tui_widgets::style::theme::Palette;

```

In `apps/difit-wrapper/src/tui/markdown/table.rs`, replace:

```rust
        let lines = build().render(60);
```

with:

```rust
        let lines = build().render(60, &Theme::from_palette(Palette::Dark));
```

In `apps/difit-wrapper/src/tui/markdown/table.rs`, replace:

```rust
        let lines = t.render(12);
```

with:

```rust
        let lines = t.render(12, &Theme::from_palette(Palette::Dark));
```

- [ ] **Step 2: Run them**

Run:

```sh
cargo test --lib tui::markdown
```

Expected: FAIL to compile, with
``this function takes 2 arguments but 3 arguments were supplied``.

- [ ] **Step 3: Style spans by role and measure them in cells**

In `apps/difit-wrapper/src/tui/markdown/inline.rs`, replace:

```rust
use ratatui::style::{Color, Modifier, Style};
```

with:

```rust
use avandar_tui_widgets::style::width::cell_width;
use ratatui::style::{Modifier, Style};
```

In `apps/difit-wrapper/src/tui/markdown/inline.rs`, replace:

```rust
    /// Layer a foreground colour on top of the current style (inline code,
    /// links).
    pub fn push_fg(&mut self, c: Color) {
        self.stack.push(self.cur);
        self.cur = self.cur.fg(c);
```

with:

```rust
    /// Layer a whole style on top of the current one (headings, links).
    pub fn push_style(&mut self, style: Style) {
        self.stack.push(self.cur);
        self.cur = self.cur.patch(style);
```

In `apps/difit-wrapper/src/tui/markdown/inline.rs`, replace:

```rust
/// Greedily wrap `spans` to `width` columns, breaking only at whitespace and
/// keeping each word's style. Leading whitespace on a wrapped line is dropped.
```

with:

```rust
/// Greedily wrap `spans` to `width` cells, breaking only at whitespace and
/// keeping each word's style. Leading whitespace on a wrapped line is dropped.
/// A word wider than the pane stays on one row, which the view scrolls
/// sideways, so an address under the cursor is always the whole address.
```

In `apps/difit-wrapper/src/tui/markdown/inline.rs`, replace:

```rust
            let w = text.chars().count();
```

with:

```rust
            let w = cell_width(&text);
```

In `apps/difit-wrapper/src/tui/markdown/mod.rs`, replace:

```rust
use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use ratatui::style::{Color, Modifier, Style};
```

with:

```rust
use avandar_tui_widgets::style::theme::{Role, Theme};
use avandar_tui_widgets::style::width::cell_width;
use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use ratatui::style::{Modifier, Style};
```

In `apps/difit-wrapper/src/tui/markdown/mod.rs`, replace:

```rust
pub fn render(md: &str, width: u16) -> Text<'static> {
    let mut r = Renderer::new(width);
```

with:

```rust
pub fn render(md: &str, width: u16, theme: &Theme) -> Text<'static> {
    let mut r = Renderer::new(width, *theme);
```

In `apps/difit-wrapper/src/tui/markdown/mod.rs`, replace:

```rust
    width: usize,
```

with:

```rust
    width: usize,
    theme: Theme,
```

In `apps/difit-wrapper/src/tui/markdown/mod.rs`, replace:

```rust
    fn new(width: u16) -> Self {
        Self {
            width: usize::from(width).max(1),
```

with:

```rust
    fn new(width: u16, theme: Theme) -> Self {
        Self {
            width: usize::from(width).max(1),
            theme,
```

In `apps/difit-wrapper/src/tui/markdown/mod.rs`, replace:

```rust
                self.push_span(Span::styled(
                    mark,
                    Style::default().fg(Color::Rgb(122, 134, 173)),
                ));
```

with:

```rust
                self.push_span(Span::styled(mark, self.theme.style(Role::Muted)));
```

In `apps/difit-wrapper/src/tui/markdown/mod.rs`, replace:

```rust
                self.style.push_fg(heading_color(*level));
                self.style.push_modifier(Modifier::BOLD);
```

with:

```rust
                self.style.push_style(heading_style(*level, &self.theme));
```

In `apps/difit-wrapper/src/tui/markdown/mod.rs`, replace:

```rust
            Tag::Link { .. } => self.style.push_fg(Color::Rgb(125, 207, 255)),
```

with:

```rust
            Tag::Link { .. } => {
                let accent = self.theme.style(Role::Accent);
                self.style
                    .push_style(accent.add_modifier(Modifier::UNDERLINED));
            }
```

In `apps/difit-wrapper/src/tui/markdown/mod.rs`, replace:

```rust
            TagEnd::Heading(_) => {
                self.style.pop();
```

with:

```rust
            TagEnd::Heading(_) => {
```

In `apps/difit-wrapper/src/tui/markdown/mod.rs`, replace:

```rust
                    self.lines.extend(t.render(width));
```

with:

```rust
                    self.lines.extend(t.render(width, &self.theme));
```

In `apps/difit-wrapper/src/tui/markdown/mod.rs`, replace:

```rust
        let style = self.style.current().fg(Color::Rgb(158, 206, 106));
```

with:

```rust
        let style = self.style.current().patch(self.theme.style(Role::Info));
```

In `apps/difit-wrapper/src/tui/markdown/mod.rs`, replace:

```rust
    /// A fenced code block: one rendered line per source line, dimmed/indented.
    fn emit_code_block(&mut self, text: &str) {
        let style = Style::default().fg(Color::Rgb(158, 206, 106));
```

with:

```rust
    /// A fenced code block: one rendered line per source line, indented.
    fn emit_code_block(&mut self, text: &str) {
        let style = self.theme.style(Role::Info);
```

In `apps/difit-wrapper/src/tui/markdown/mod.rs`, replace:

```rust
        self.indent = prefix.chars().count();
```

with:

```rust
        self.indent = cell_width(&prefix);
```

In `apps/difit-wrapper/src/tui/markdown/mod.rs`, replace:

```rust
            Style::default().fg(Color::Rgb(78, 92, 122)),
```

with:

```rust
            self.theme.style(Role::Muted),
```

In `apps/difit-wrapper/src/tui/markdown/mod.rs`, replace:

```rust
        let prefix_w = prefix.as_ref().map_or(self.indent, |p| p.chars().count());
        let avail = self.width.saturating_sub(prefix_w).max(1);
        let wrapped = wrap_spans(&self.cur, avail);
        let dim = Style::default().fg(Color::Rgb(122, 134, 173));
```

with:

```rust
        let prefix_w = prefix.as_deref().map_or(self.indent, cell_width);
        let avail = self.width.saturating_sub(prefix_w).max(1);
        let wrapped = wrap_spans(&self.cur, avail);
        let dim = self.theme.style(Role::Muted);
```

In `apps/difit-wrapper/src/tui/markdown/mod.rs`, replace:

```rust
/// Heading colour by level (h1/h2 stand out; deeper headings reuse h3's hue).
const fn heading_color(level: HeadingLevel) -> Color {
    match level {
        HeadingLevel::H1 => Color::Rgb(187, 154, 247),
        HeadingLevel::H2 => Color::Rgb(125, 207, 255),
        _ => Color::Rgb(255, 199, 119),
```

with:

```rust
/// Headings differ by modifier too, so their levels read without color.
fn heading_style(level: HeadingLevel, theme: &Theme) -> Style {
    let heading = theme.style(Role::Heading);
    match level {
        HeadingLevel::H1 => heading.add_modifier(Modifier::UNDERLINED),
        HeadingLevel::H2 => heading,
        _ => theme
            .style(Role::Accent)
            .add_modifier(Modifier::BOLD | Modifier::ITALIC),
```

In `apps/difit-wrapper/src/tui/markdown/table.rs`, replace:

```rust
use pulldown_cmark::Alignment;
use ratatui::style::{Color, Modifier, Style};
```

with:

```rust
use std::borrow::Cow;

use avandar_tui_widgets::style::fit::truncate_to_width;
use avandar_tui_widgets::style::theme::{Role, Theme};
use avandar_tui_widgets::style::width::cell_width;
use pulldown_cmark::Alignment;
use ratatui::style::Style;
```

In `apps/difit-wrapper/src/tui/markdown/table.rs`, replace:

```rust
    pub fn render(&self, width: u16) -> Vec<Line<'static>> {
```

with:

```rust
    pub fn render(&self, width: u16, theme: &Theme) -> Vec<Line<'static>> {
```

In `apps/difit-wrapper/src/tui/markdown/table.rs`, replace:

```rust
        let border = Style::default().fg(Color::Rgb(78, 92, 122));
        let head_style = Style::default()
            .fg(Color::Rgb(187, 154, 247))
            .add_modifier(Modifier::BOLD);
```

with:

```rust
        let border = theme.style(Role::Muted);
        let head_style = theme.style(Role::Heading);
```

In `apps/difit-wrapper/src/tui/markdown/table.rs`, replace:

```rust
            let head = self.head.get(i).map_or(0, |c| c.chars().count());
```

with:

```rust
            let head = self.head.get(i).map_or(0, |c| cell_width(c));
```

In `apps/difit-wrapper/src/tui/markdown/table.rs`, replace:

```rust
                .map(|r| r.get(i).map_or(0, |c| c.chars().count()))
```

with:

```rust
                .map(|r| r.get(i).map_or(0, |c| cell_width(c)))
```

In `apps/difit-wrapper/src/tui/markdown/table.rs`, replace:

```rust
/// Truncate (`…`) or pad `text` to exactly `width` columns under `align`.
fn pad(text: &str, width: usize, align: Alignment) -> String {
    let len = text.chars().count();
    if len > width {
        let keep = width.saturating_sub(1);
        let mut t: String = text.chars().take(keep).collect();
        t.push('…');
        return t;
    }
    let fill = width - len;
```

with:

```rust
/// Truncate (`…`) or pad `text` to exactly `width` cells under `align`. Text
/// that fits stays as it is, since the view is also what a copy reads.
fn pad(text: &str, width: usize, align: Alignment) -> String {
    let cut = if cell_width(text) > width {
        truncate_to_width(text, width)
    } else {
        Cow::Borrowed(text)
    };
    let text = cut.as_ref();
    let fill = width - cell_width(text);
```

- [ ] **Step 4: Hand the theme to the view**

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
    let text = super::markdown::render(md, area.width);
```

with:

```rust
    let text = super::markdown::render(md, area.width, theme);
```

- [ ] **Step 5: Run the tests**

Run:

```sh
cargo test --lib tui::
```

Expected: PASS, 133 tests.

- [ ] **Step 6: Commit**

```sh
git add src/tui/markdown/mod.rs src/tui/markdown/inline.rs src/tui/markdown/table.rs src/tui/markdown/theme_tests.rs src/tui/draw.rs
git commit -m "feat(difit-wrapper): draw markdown through roles, measured in cells"
```

### Task 4: dif's own lines in the panes

**Files:** `src/tui/app/color_tests.rs`, `src/tui/app/log.rs`,
`src/tui/app/mod.rs`, `src/tui/app/llm.rs`, `src/tui/app/review_surface.rs`,
`src/tui/start_review/control.rs`, `src/tui/startup/mod.rs`,
`src/tui/change_alert.rs`

- [ ] **Step 1: Write the failing tests**

In `apps/difit-wrapper/src/tui/app/color_tests.rs`, replace:

```rust
use super::{App, fixture, frame};
```

with:

```rust
use super::{App, fixture, frame};
use crate::tui::main_diff_view::MainDiffView;
```

In `apps/difit-wrapper/src/tui/app/color_tests.rs`, replace:

```rust
        assert_eq!(Some(buffer[(0, 0)].fg), app.theme.style(Role::Muted).fg);
    }
}
```

with:

```rust
        assert_eq!(Some(buffer[(0, 0)].fg), app.theme.style(Role::Muted).fg);
    }
}

/// The row of the log view with `text`, and the style of its first letter.
fn log_row(app: &mut App, text: &str) -> (u16, Color, bool) {
    app.active_diff_view = MainDiffView::Log;
    let buffer = frame(app).backend().buffer().clone();
    let found = buffer.area.rows().find_map(|row| {
        let cells: String = row.positions().map(|at| buffer[at].symbol()).collect();
        let column = u16::try_from(cells.split_once(text)?.0.chars().count()).ok()?;
        let cell = &buffer[(column, row.y)];
        Some((row.y, cell.fg, cell.modifier.contains(Modifier::BOLD)))
    });
    found.unwrap_or_else(|| panic!("no row with {text:?}"))
}

#[test]
fn log_lines_keep_their_rows_and_take_the_color_of_their_role() {
    for palette in [Palette::Dark, Palette::Light, Palette::Unknown] {
        let (_dir, mut app) = fixture();
        app.theme = Theme::from_palette(palette);
        app.log(Role::Info, "one");
        app.log(Role::Warning, "two");
        app.log_below(Role::Error, "six");
        app.difit.write_to_screen("plain");
        let [info, warning, error, plain] =
            ["one", "two", "six", "plain"].map(|text| log_row(&mut app, text));
        assert_eq!([warning.0, error.0], [info.0 + 2, info.0 + 3]);
        assert_eq!(plain, (info.0 + 4, Color::Reset, false));
        let colors = [info.1, warning.1, error.1, plain.1];
        for (index, color) in colors.iter().enumerate() {
            assert!(!colors[index + 1..].contains(color), "{colors:?}");
        }
    }
}

#[test]
fn log_lines_have_no_color_when_colors_are_off() {
    let (_dir, mut app) = fixture();
    app.theme = Theme::from_palette(Palette::NoColor);
    app.log(Role::Info, "one");
    app.log(Role::Error, "two");
    let (_, info, is_info_bold) = log_row(&mut app, "one");
    let (_, error, is_error_bold) = log_row(&mut app, "two");
    assert_eq!((info, error), (Color::Reset, Color::Reset));
    assert_eq!((is_info_bold, is_error_bold), (false, true));
}
```

- [ ] **Step 2: Run them**

Run:

```sh
cargo test --lib tui::app
```

Expected: FAIL to compile, with
``no method named `log` found for struct `app::App` in the current scope``.

- [ ] **Step 3: Write a line in the style of its role**

Create `apps/difit-wrapper/src/tui/app/log.rs`:

```rust
//! dif's own lines in the panes, in the style of their role.

use avandar_tui_widgets::style::theme::{Role, Theme};
use ratatui::style::{Color, Modifier};

use crate::pty_pane::PtyPane;

use super::App;

impl App {
    /// Write `text` to the log view, below an empty row.
    pub(crate) fn log(&self, role: Role, text: &str) {
        write_log(&self.difit, &self.theme, role, text);
    }

    /// Write `text` to the log view, right below the line before it.
    pub(crate) fn log_below(&self, role: Role, text: &str) {
        write_log_below(&self.difit, &self.theme, role, text);
    }
}

/// Write `text` to `pane`, below an empty row.
pub fn write_log(pane: &PtyPane, theme: &Theme, role: Role, text: &str) {
    pane.write_to_screen(&format!("\r\n{}", style_line(theme, role, text)));
}

/// Write `text` to `pane`, right below the line before it.
pub fn write_log_below(pane: &PtyPane, theme: &Theme, role: Role, text: &str) {
    pane.write_to_screen(&style_line(theme, role, text));
}

/// `text` as one row of terminal output that ends in the pane's own style.
fn style_line(theme: &Theme, role: Role, text: &str) -> String {
    let style = theme.style(role);
    let bold = style.add_modifier.contains(Modifier::BOLD).then_some(1);
    let codes: Vec<String> = bold
        .into_iter()
        .chain(style.fg.and_then(color_code))
        .map(|code| code.to_string())
        .collect();
    if codes.is_empty() {
        return format!("{text}\r\n");
    }
    format!("\x1b[{}m{text}\x1b[0m\r\n", codes.join(";"))
}

/// The terminal's code for a color that a role of a log line can have.
const fn color_code(color: Color) -> Option<u8> {
    match color {
        Color::Red => Some(31),
        Color::Yellow => Some(33),
        Color::Cyan => Some(36),
        Color::LightRed => Some(91),
        Color::LightYellow => Some(93),
        Color::LightBlue => Some(94),
        _ => None,
    }
}
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
mod llm;
```

with:

```rust
mod llm;
pub(crate) mod log;
```

- [ ] **Step 4: Use it for every line**

Cyan lines are `Info`, yellow and orange ones `Warning`, red ones `Error`. The
words stay, and so does the empty row before a line, or none.

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust
use std::time::Instant;
```

with:

```rust
use std::time::Instant;

use avandar_tui_widgets::style::theme::Role;
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust
            self.difit
                .write_to_screen(&format!("\r\n\x1b[36m{line}\x1b[0m\r\n"));
```

with:

```rust
            self.log(Role::Info, &line);
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust
                self.difit.write_to_screen(&format!(
                    "\r\n\x1b[36m💬 Added response to comment on {location}\x1b[0m\r\n"
                ));
```

with:

```rust
                self.log(
                    Role::Info,
                    &format!("💬 Added response to comment on {location}"),
                );
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust
        self.difit.write_to_screen(
            "\r\n\x1b[36m[dif] Diff guide ready. The browser sidebar is filling in.\x1b[0m\r\n",
```

with:

```rust
        self.log(
            Role::Info,
            "[dif] Diff guide ready. The browser sidebar is filling in.",
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust
            self.difit.write_to_screen(&format!(
                "\r\n\x1b[31m[dif] Could not write {}: {error}\x1b[0m\r\n",
                path.display()
            ));
```

with:

```rust
            self.log(
                Role::Error,
                &format!("[dif] Could not write {}: {error}", path.display()),
            );
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust
            self.difit.write_to_screen(&format!(
                "\r\n\x1b[31m[dif] Review state is disabled for this session ({reason}). Comments, viewed files, and private files are not saved, and comments are not sent to the LLM.\x1b[0m\r\n"
```

with:

```rust
            self.log(Role::Error, &format!(
                "[dif] Review state is disabled for this session ({reason}). Comments, viewed files, and private files are not saved, and comments are not sent to the LLM."
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust
            self.difit
                .write_to_screen(&format!("\r\n\x1b[33m{line}\x1b[0m\r\n"));
```

with:

```rust
            self.log(Role::Warning, &line);
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust
                    self.difit.write_to_screen(&format!(
                        "\r\n\x1b[33m[dif] {} viewed file(s) changed since you viewed them: {}\x1b[0m\r\n",
                        dismissed.len(),
                        dismissed.join(", ")
                    ));
```

with:

```rust
                    self.log(
                        Role::Warning,
                        &format!(
                            "[dif] {} viewed file(s) changed since you viewed them: {}",
                            dismissed.len(),
                            dismissed.join(", ")
                        ),
                    );
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust
                self.difit.write_to_screen(&format!(
                    "\r\n\x1b[33m[dif] Could not refresh viewed files: {error}\x1b[0m\r\n"
                ));
```

with:

```rust
                self.log(
                    Role::Warning,
                    &format!("[dif] Could not refresh viewed files: {error}"),
                );
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust
    /// Warn (in orange, in the log view) that difit must be restarted when the
```

with:

```rust
    /// Warn in the log view that difit must be restarted when the
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust
            self.difit
                .write_to_screen(&change_alert_for(author, self.agent_kind.label()));
```

with:

```rust
            self.log(
                Role::Warning,
                &change_alert_for(author, self.agent_kind.label()),
            );
```

In `apps/difit-wrapper/src/tui/app/llm.rs`, replace:

```rust
            self.difit.write_to_screen(
                "\r\n\x1b[36m↪ Sending held review comments to the LLM (requested from the browser)…\x1b[0m\r\n",
```

with:

```rust
            self.log(
                Role::Info,
                "↪ Sending held review comments to the LLM (requested from the browser)…",
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
use std::time::Instant;
```

with:

```rust
use std::time::Instant;

use avandar_tui_widgets::style::theme::Role;
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
use super::App;
```

with:

```rust
use super::App;
use super::log::{write_log, write_log_below};
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
            self.difit.write_to_screen(
                "\r\n\x1b[36m↻ Regenerating diff guide (requested from the browser)…\x1b[0m\r\n",
```

with:

```rust
            self.log(
                Role::Info,
                "↻ Regenerating diff guide (requested from the browser)…",
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
            self.difit.write_to_screen(
                "\r\n\x1b[31m[dif] Can't auto-resolve the merge conflicts: the LLM pane isn't running.\x1b[0m\r\n",
```

with:

```rust
            self.log(
                Role::Error,
                "[dif] Can't auto-resolve the merge conflicts: the LLM pane isn't running.",
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
        self.difit.write_to_screen(
            "\r\n\x1b[36m↻ Asking the LLM to resolve the merge conflicts from the GitHub pull…\x1b[0m\r\n",
```

with:

```rust
        self.log(
            Role::Info,
            "↻ Asking the LLM to resolve the merge conflicts from the GitHub pull…",
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
        llm.write_to_screen(&format!(
            "\r\n\x1b[33m[dif] Starting a new {label} session...\x1b[0m\r\n"
        ));
```

with:

```rust
        let starting = format!("[dif] Starting a new {label} session...");
        write_log(llm, &self.theme, Role::Warning, &starting);
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
            llm.write_to_screen(&format!(
                "\x1b[31m[dif] Failed to start a new {label} session: {e}\x1b[0m\r\n"
            ));
```

with:

```rust
            let failure = format!("[dif] Failed to start a new {label} session: {e}");
            write_log_below(llm, &self.theme, Role::Error, &failure);
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
        self.difit
            .write_to_screen("\r\n\x1b[33m[dif] Refreshing diff: stopping difit…\x1b[0m\r\n");
```

with:

```rust
        self.log(Role::Warning, "[dif] Refreshing diff: stopping difit…");
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
        self.difit
            .write_to_screen("\x1b[33m[dif] Refreshing diff: starting difit…\x1b[0m\r\n");
```

with:

```rust
        self.log_below(Role::Warning, "[dif] Refreshing diff: starting difit…");
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
            self.difit.write_to_screen(&format!(
                "\x1b[31m[dif] Failed to refresh the diff: {e}\x1b[0m\r\n"
            ));
```

with:

```rust
            self.log_below(
                Role::Error,
                &format!("[dif] Failed to refresh the diff: {e}"),
            );
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
        let line = if self
```

with:

```rust
        if self
```

In `apps/difit-wrapper/src/tui/app/review_surface.rs`, replace:

```rust
            "\r\n\x1b[36m↻ Resyncing with GitHub…\x1b[0m\r\n"
        } else {
            "\r\n\x1b[33m[dif] This branch has no open GitHub PR to resync with.\x1b[0m\r\n"
        };
        self.difit.write_to_screen(line);
```

with:

```rust
            self.log(Role::Info, "↻ Resyncing with GitHub…");
        } else {
            self.log(
                Role::Warning,
                "[dif] This branch has no open GitHub PR to resync with.",
            );
        }
```

In `apps/difit-wrapper/src/tui/start_review/control.rs`, replace:

```rust
use super::modal::{Choice, Outcome};
use crate::tui::app::App;
```

with:

```rust
use avandar_tui_widgets::style::theme::Role;

use super::modal::{Choice, Outcome};
use crate::tui::app::App;
use crate::tui::app::log::{write_log, write_log_below};
```

In `apps/difit-wrapper/src/tui/start_review/control.rs`, replace:

```rust
            llm.write_to_screen("\r\n\x1b[36m[dif] Starting a diff review...\x1b[0m\r\n");
```

with:

```rust
            write_log(
                llm,
                &self.theme,
                Role::Info,
                "[dif] Starting a diff review...",
            );
```

In `apps/difit-wrapper/src/tui/start_review/control.rs`, replace:

```rust
            self.difit.write_to_screen(
                "\r\n\x1b[31m[dif] No LLM pane is running, so the review could not be \
                 started. Restart dif to get one.\x1b[0m\r\n",
```

with:

```rust
            self.log(
                Role::Error,
                "[dif] No LLM pane is running, so the review could not be \
                 started. Restart dif to get one.",
```

In `apps/difit-wrapper/src/tui/start_review/control.rs`, replace:

```rust
            llm.write_to_screen(&format!(
                "\x1b[31m[dif] Failed to start the review session: {e}\x1b[0m\r\n"
            ));
```

with:

```rust
            let failure = format!("[dif] Failed to start the review session: {e}");
            write_log_below(llm, &self.theme, Role::Error, &failure);
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
use anyhow::Result;
```

with:

```rust
use anyhow::Result;
use avandar_tui_widgets::style::theme::Role;
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
        app.difit
            .write_to_screen(&preparing_notice(&app.comparison_label));
```

with:

```rust
        let [live, prepare, comment] = preparing_notice(&app.comparison_label);
        app.log(Role::Info, &live);
        app.log_below(Role::Info, &prepare);
        app.log_below(Role::Info, &comment);
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
/// The banner shown in the difit pane when the diff is live but no review has
/// been prepared. Says the diff is fully usable as-is, and how to start a review
/// if the modal was dismissed (nothing runs one automatically).
fn preparing_notice(comparison_label: &str) -> String {
    format!(
        "\r\n\x1b[36m[dif] No prepared diff review for {comparison_label}: the diff is live anyway.\x1b[0m\r\n\
         \x1b[36m[dif] Nothing is generating a review: choose Prepare in the prompt, or run review-prep in the LLM pane yourself.\x1b[0m\r\n\
         \x1b[36m[dif] Comment now if you like: your comments are saved and queued to the LLM.\x1b[0m\r\n"
    )
```

with:

```rust
/// The lines shown in the difit pane when the diff is live but no review has
/// been prepared. Says the diff is fully usable as-is, and how to start a review
/// if the modal was dismissed (nothing runs one automatically).
fn preparing_notice(comparison_label: &str) -> [String; 3] {
    [
        format!("[dif] No prepared diff review for {comparison_label}: the diff is live anyway."),
        "[dif] Nothing is generating a review: choose Prepare in the prompt, or run review-prep in the LLM pane yourself.".to_owned(),
        "[dif] Comment now if you like: your comments are saved and queued to the LLM.".to_owned(),
    ]
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
        let notice = preparing_notice("@ develop");
```

with:

```rust
        let notice = preparing_notice("@ develop").join(" ");
```

In `apps/difit-wrapper/src/tui/change_alert.rs`, replace:

```rust
/// The orange, ANSI-wrapped alert line (CR/LF-padded) for the log view, worded
/// by `author` and ready to hand to `PtyPane::write_to_screen`.
```

with:

```rust
/// The alert line for the log view, worded by `author`.
```

In `apps/difit-wrapper/src/tui/change_alert.rs`, replace:

```rust
    let body = match author {
```

with:

```rust
    match author {
```

In `apps/difit-wrapper/src/tui/change_alert.rs`, replace:

```rust
    };
    format!("\r\n\x1b[1;38;5;208m{body}\x1b[0m\r\n")
```

with:

```rust
    }
```

- [ ] **Step 5: Run the tests**

Run:

```sh
cargo test --lib tui::
```

Expected: PASS, 135 tests.

- [ ] **Step 6: Commit**

```sh
git add src/tui/app/log.rs src/tui/app/mod.rs src/tui/app/color_tests.rs src/tui/app/llm.rs src/tui/app/review_surface.rs src/tui/start_review/control.rs src/tui/startup/mod.rs src/tui/change_alert.rs
git commit -m "feat(difit-wrapper): color dif's log lines by role"
```

### Task 5: Finish

**Files:** `docs/architecture.md`, `docs/features.md`, `docs/keybindings.md`,
`docs/integrations.md`, `docs/testing.md`

- [ ] **Step 1: Update the app's docs**

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
    │   ├── review_surface.rs  web shell requests and pane restarts
```

with:

```markdown
    │   ├── review_surface.rs  web shell requests and pane restarts
    │   ├── log.rs     dif's own lines in the panes, in the style of their role
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
    ├── terminal.rs    taking the terminal and giving it back; the repaint after a background panic
```

with:

```markdown
    ├── terminal.rs    taking the terminal and giving it back; the repaint after a background panic
    ├── theme.rs       the theme from the terminal's background and `NO_COLOR`
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown

## Markdown navigation
```

with:

```markdown

## Colors

`dif` names no color. Everything it draws has a **role** of the toolkit's theme
(`Role::Heading`, `Role::Muted`, `Role::Accent`), and the theme gives the role
its look. `App.theme` is the one theme, and every draw receives it.

`tui/theme.rs` picks it. At launch the background is unknown, so the theme uses
the terminal's own sixteen colors. Before the first frame the event loop asks
the terminal for its background and takes the palette that is readable on it: a
dark or a light one. A terminal that answers late is heard on a later pass of
the loop, and one that never answers keeps the first theme. With `NO_COLOR`
present and not empty nothing is asked and nothing has a color: what a color
said is said by bold, underline or reverse video, which every palette has too.

The lines `dif` writes into the panes go through `App::log`, which turns the
style of a role into terminal output. A line keeps the colors it was written
with when the theme changes after it. What a program draws in its own pane is
its own.

## Markdown navigation
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
cursor**, drawn over the fully **styled** (colored) markdown render. `dif` keeps
the heading colors, bold, code, and tables. The cursor `(row, col)` in `Guide` is the single source
```

with:

```markdown
cursor**, drawn over the fully **styled** markdown render. `dif` keeps
the headings, bold, code, and tables. The cursor `(row, col)` in `Guide` is the single source
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
keeping the colored markdown render matters more than offloading the small
```

with:

```markdown
keeping the styled markdown render matters more than offloading the small
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
status lines into it via `PtyPane::write_to_screen` (the same primitive restart
```

with:

```markdown
status lines into it via `App::log` (the same call restart
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
  writes a cyan `💬 Added response to comment on <file>:Lx` line per reply
```

with:

```markdown
  writes a `💬 Added response to comment on <file>:Lx` line per reply
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
  holds steady for `CODE_CHANGE_SETTLE` (3s), it writes one orange restart
```

with:

```markdown
  holds steady for `CODE_CHANGE_SETTLE` (3s), it writes one restart
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
- `avandar-tui-term` and `ratatui-mouse` come from one commit of
  [avandar-tui-kit](https://github.com/AvandarLabs/avandar-tui-kit), pinned in
  `Cargo.toml` by its full SHA. The first takes the terminal and gives it back,
  handles panics, reads input and sets the clipboard. The second turns mouse
  events into gestures and selections. Both pins move together.
```

with:

```markdown
- `avandar-tui-term`, `avandar-tui-widgets` and `ratatui-mouse` come from one
  commit of
  [avandar-tui-kit](https://github.com/AvandarLabs/avandar-tui-kit), pinned in
  `Cargo.toml` by its full SHA. The first takes the terminal and gives it back,
  handles panics, reads input and sets the clipboard. The second has the theme
  and measures text in terminal cells. The third turns mouse events into
  gestures and selections. The three pins move together.
```

In `apps/difit-wrapper/docs/features.md`, replace:

```markdown
    markdown with full styling (colored headings, **bold**, `code`, lists, and
```

with:

```markdown
    markdown with full styling (headings, **bold**, `code`, lists, and
```

In `apps/difit-wrapper/docs/features.md`, replace:

```markdown
- **`💬 Added response to comment on <file>:Lx`** (cyan) each time the agent posts a
  reply back to difit.
- **A refresh-needed warning** (orange) when the code changes since launch. The
```

with:

```markdown
- **`💬 Added response to comment on <file>:Lx`** each time the agent posts a
  reply back to difit.
- **A refresh-needed warning** when the code changes since launch. The
```

In `apps/difit-wrapper/docs/features.md`, replace:

```markdown
  warning still alerts; it also re-baselines after a refresh.
```

with:

```markdown
  warning still alerts; it also re-baselines after a refresh.

### Colors

`dif` asks the terminal for its background color and uses a dark or a light
palette to match. A terminal that does not say gets its own sixteen colors. Set
`NO_COLOR` to any value to turn color off in everything `dif` draws: bold,
underline and reverse video then carry the difference. Programs in the panes
choose their own colors.
```

In `apps/difit-wrapper/docs/keybindings.md`, replace:

```markdown
styled/colored markdown):
```

with:

```markdown
styled markdown):
```

In `apps/difit-wrapper/docs/integrations.md`, replace:

```markdown
logging an orange warning in the left pane once it detects (via the git-watcher)
```

with:

```markdown
logging a warning in the left pane once it detects (via the git-watcher)
```

In `apps/difit-wrapper/docs/testing.md`, replace:

```markdown
  and cell-range rules.
```

with:

```markdown
  and cell-range rules.
- `tui::theme`: the first theme with and without `NO_COLOR`, the palette for a
  white and a dark background the terminal names, no question when colors are
  off, and an answer that comes after the first frame.
- `tui::app::select::colors`: whole frames. Without colors no cell of a pane, a
  modal or a log line has one, the same frame takes the colors of either
  background, and a log line keeps its row and has the color of its role.
```

In `apps/difit-wrapper/docs/testing.md`, replace:

```markdown
  within the pane width; plus the inline style stack and table truncation.
```

with:

```markdown
  within the pane width; plus the inline style stack and table truncation.
  Wide characters wrap by terminal cells and keep a table's borders straight, an
  address wider than the pane stays on one row, and heading levels differ
  without color.
```

- [ ] **Step 2: Run every check of the app, once**

Run:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Expected: no output from the first, no warning from the second, and every suite
passes. The library has 615 tests. If `tests/web_shell.rs` fails on macOS with
`Address already in use`, run it alone with
`cargo test --test web_shell -- --test-threads=1`: its tests pick free ports in
parallel.

- [ ] **Step 3: Check what is gone**

Run:

```sh
grep -rnE 'Color::|x1b\[[0-9;]*m' src/tui --include='*.rs' --exclude='*_tests.rs'
```

Expected: only `src/tui/theme.rs`, which hands the terminal's background to the
theme, and `src/tui/app/log.rs`, which writes the codes.

- [ ] **Step 4: Commit and push the branch**

```sh
git add docs/architecture.md docs/features.md docs/keybindings.md docs/integrations.md docs/testing.md
git commit -m "docs(difit-wrapper): describe roles and NO_COLOR"
git push -u origin HEAD
```

- [ ] **Step 5: Hand over the pull request's text**

Whoever owns the slice opens the pull request into `develop`, or into the branch
of `m3-dif-term` while that one is open. Merging needs the maintainer's
approval, and the next dif slice may build on this branch until then.

Title: `feat(difit-wrapper): fit the colors to the terminal and honor NO_COLOR`

```markdown
Everything dif draws now has a role of the theme in `avandar-tui-widgets`, and
the theme fits the terminal.

What a person sees:

- dif asks the terminal for its background before the first frame and uses a
  dark or a light palette. The first frame waits up to 200 ms for the answer.
  Until one comes the terminal's own sixteen colors are used, and a late one
  still counts.
- With `NO_COLOR` set, nothing dif draws has a color, and the terminal is not
  asked. Bold, underline and reverse video carry the difference.
- Tables and wrapped text in the diff guide and the test plan stay straight with
  wide characters and emoji.
- The warning about newer code is in the warning color instead of orange.

Programs in the panes keep their own colors. The layout, the keys and the
wording are the same.

If you want to look at it: open dif on a light and on a dark terminal profile,
and once with `NO_COLOR=1`. Nothing waits for that.

Checks: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and
`cargo test` in `apps/difit-wrapper`.
```

- [ ] **Step 6: Read the checks once the pull request is open into `develop`**

They run on pull requests into `develop`, not on pushed branches.

Run:

```sh
gh pr checks --watch
```

Expected: `difit-wrapper` and `lint-pr-title` succeed, and no job fails.

The slice has landed when that pull request is merged into `develop`. This plan
is deleted in the toolkit's repository by a docs change after that.
