# `m13-brain-style` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every full-screen view of brain follows the terminal's background, and
every width, cut and wrap counts cells.

**Architecture:** `src/render/theme.rs` makes the toolkit's `Theme` for a
background, with brain's own colors on the roles of a dark one. `FullScreen` asks
the terminal for its background and carries the theme. Every drawer takes it and
names roles. Widths, elision and wrapping come from the toolkit's `style` module.
The colors only a task has stay brain's.

**Tech Stack:** Rust 1.88 (edition 2024), ratatui 0.30, crossterm 0.29,
`avandar-tui-kit` with `pty`, `term` and `widgets`.

**Repository:** `jpsyx/brain`, from `main`.

**Specs:** [`avandar-tui-widgets`, brain's adoption](../specs/avandar-tui-widgets.md#brain),
[an app's own look](../specs/avandar-tui-widgets.md#an-apps-own-look-kept-when-the-theme-is-rebuilt),
[the terminal's background](../specs/avandar-tui-term.md#colors),
[roadmap, M13](../specs/roadmap.md#m13-brain),
[inventory](../inventory/brain.md).

---

## Before you start

Follow the [Brain checks](README.md#brain-checks) in the plan index first.

`m13-brain-agent-control` is on brain's `main`, and `m10-widget-lab` is on the
toolkit's.

```sh
ls src/render/oklab.rs src/full_screen.rs src/agent/pane.rs
curl -s https://raw.githubusercontent.com/AvandarLabs/avandar-tui-kit/main/crates/avandar-tui-kit/Cargo.toml | grep -E '^(term|pty|widgets) = '
```

Expected: the three files, and one line each for `term`, `pty` and `widgets`.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| The umbrella re-exports the widgets crate flat, as `avandar_tui_kit::widgets` | `docs/widgets.md` in the toolkit | Change the `use` lines |
| `FullScreen` in `src/full_screen.rs` is the one place that opens the terminal, and it has the fields `terminal` and `guard` | `grep -n 'pub(crate)' src/full_screen.rs` | Put the theme where the terminal is opened |
| `Theme::from_palette(Palette::Dark)` gives the bright named colors | Task 4's test `colored_theme_wraps_tokens_in_their_sgr_codes` | Name the color in `style_to_sgr`. What brain prints does not change. |
| The roles brain does not name in `DARK_ROLES` (`Emphasis`, `Selected`) look right in the toolkit's dark palette | Task 1's test `a_dark_terminal_keeps_the_colors_brain_always_had` | Add the role to `DARK_ROLES` |

## Interfaces

### Consumes

From `avandar_tui_kit::widgets::style`:

```rust
Theme::from_background(Option<Color>, is_color_disabled: bool) -> Theme
Theme::{from_palette, palette, style, selected_over, with_role}
Role::{Heading, Accent, Value, Selected, Muted, Faint, Success, Warning, Error, Info, Prompt}
Palette::{Dark, Light, Unknown, NoColor}
shift_lightness(Color, f64) -> Color
cell_width(&str) -> usize
truncate_to_width(&str, usize) -> Cow<str>
elide_file_name(&str, usize) -> String, elide_directory(&str, usize) -> String
wrap_ranges(&str, u16) -> Vec<Range<usize>>, wrap_line(&Line, u16) -> Vec<Line>
text_to_portable(&str) -> Cow<str>, line_to_portable(&Line) -> Line
```

From `avandar_tui_kit::term`:

```rust
input::InputReader::{new, with_source, request_background, take_late_background, next_event}
colors::BackgroundSettings::default()                          // waits 200 ms
environment::is_color_disabled(Option<&OsStr>) -> bool
```

From `m13-brain-guard`: `FullScreen::open(&TerminalSettings)`.

### Produces

```rust
// brain::render::theme, inside brain
pub(crate) fn create_theme(background: Option<Color>, is_color_disabled: bool) -> Theme;
pub(crate) fn lifted(theme: &Theme, style: Style) -> Style;             // the text of a selected row
pub(crate) fn lifted_color(theme: &Theme, color: Color) -> Color;
pub(crate) const fn filled(theme: &Theme, role: Role) -> Style;         // a chosen button
pub(crate) const fn own_style(theme: &Theme, color: Color) -> Style;    // a color of brain's own
#[cfg(test)] pub(crate) fn create_dark_theme() -> Theme;

// brain::full_screen
pub(crate) const REDRAW_EVERY: Duration;                                // 250 ms
impl FullScreen { pub(crate) theme: Theme; pub(crate) fn next_event(&mut self, wait: Duration) -> Result<Option<Event>>; }

// brain::tui
impl App { pub(crate) fn set_theme(&mut self, theme: Theme); }
impl ShellState { pub(crate) const fn theme(&self) -> Theme; }
```

Every function that draws takes `theme: &Theme` after the frame, and every
function that builds a line takes it first.

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/render/theme.rs`, `src/render/theme/tests.rs` | create | brain's look, as roles |
| `src/render/oklab.rs` | delete | Replaced by the toolkit's Oklab |
| `src/full_screen.rs`, `src/full_screen/tests.rs` | change, create | The question for the background, and every event |
| `src/tui/app_brain/tests/colors.rs`, `src/tui/app_brain/tests/width.rs`, `tests/color_boundary.rs` | create | Whole frames, and who may name a color |
| `tests/printed_colors.rs` | create | A printed line asks the terminal nothing |
| `src/full_screen/child_terminal.rs`, `src/agent/pane/tests.rs` | change | More variables for a test on a terminal, and what an agent is told |
| `src/render/mod.rs`, `src/picker/view.rs`, `src/tree/`, `src/confirm.rs`, `src/tasks/render/`, `src/command/logs/interactive/` | change | Lines and drawers take the theme |
| `src/tui/draw/`, `src/tui/draw_*.rs`, `src/tui/draw_modals/`, `src/tui/share/draw.rs`, `src/tui/sync_conflicts/draw.rs`, `src/tui/task_removal/render.rs`, `src/tui/status_warning.rs`, `src/tui/logs_view.rs` | change | The same |
| `src/tui/state/shell.rs`, `src/tui/state/tasks.rs`, `src/tui/app_brain_tab.rs`, `src/tui/runtime/`, `src/tui/event_loop/run.rs` | change | Where the theme is kept, and how a late answer reaches it |
| `src/tui/palette/command/labels.rs`, `src/tui/sync_engine/view.rs`, `src/personalization/checklist/run.rs` | change | Elision, a cut error, the checklist's events |
| `src/theme.rs` | change | What brain prints, from the same roles |
| `tests/tui_state_aggregates_architecture/` | change | The two new fields and one signature |
| `Cargo.toml`, `Cargo.lock` | change | The `widgets` feature |
| 7 files in `docs/`, including `docs/rules/terminal-output.md` | change | Roles, the background, cells |

What moved away with its tests: the Oklab conversion, elision of names and paths,
and wrapping. The toolkit tests them. brain keeps the tests about its own part.

## Rules for this slice

- Every commit bumps brain's version, as its `AGENTS.md` asks: the minor number
  in Task 2, which a person sees, the patch number in the others.
- Priority, status and due date keep brain's colors on every background. They go
  through `own_style`, which only drops them where color is off.
- These change on purpose, each with a test: colors a role covers follow the
  terminal's background; a joined emoji is drawn as its first person and stored
  whole; text is measured in cells. The space where a message wraps is in neither
  row, and a long name in the palette is cut with `…`.
- The two kinds of theme stay apart. `brain::theme` is what brain prints, and
  `brain::render::theme` is what it draws.
- An agent is still told white on black. What agents show does not change here.
- Do not run `cargo fmt` over the repository: many files of `main` are not in
  rustfmt's form. Format the files this plan creates.
- If the toolkit is wrong, the fix is a slice there. Never patch it from here.

### Task 1: Every view draws roles

**Files:** Create `src/render/theme.rs`, `src/render/theme/tests.rs`,
`src/tui/app_brain/tests/colors.rs`, `tests/color_boundary.rs`. Delete
`src/render/oklab.rs`. Change `Cargo.toml`, 49 files under `src/`, 2 under
`tests/tui_state_aggregates_architecture/`, 4 in `docs/`.

On a dark terminal this looks as before. Task 2 lets the terminal say what its
background is.

- [ ] **Keep the upgraded rendering paths when adding a theme.**

Apply the [Brain checks](README.md#brain-checks) to the tree header and
row, picker header and query, confirmation, checklist, logs, panel tabs,
error text, palette, sharing and modal views. Change the color at the
inner span or style call, preserving `screen_text::{text, line, lines}`
and the existing measurement and frame updates. Keep the picker query's
local `input` and the conversion of the tree label to owned text.
In `src/tui/app_brain/tests/screen_surfaces.rs` update each direct
drawer call, including the sync log, to pass the dark test theme. In
`src/tui/draw_modals/wrap_tests.rs` pass
`&crate::render::theme::create_dark_theme()` after the frame to
`draw_brain_input`. Keep the wrap cases running through Task 3.

```sh
cargo test --profile fast-test --lib -- wrap_tests:: screen_surfaces:: a_tab_keeps_its_column || exit 1
```

Run before changing signatures and again after adapting the calls.
Require all three groups to pass.

- [ ] **Step 1: Move the pin and turn on the widgets**

```sh
TOOLKIT_REV="$(git ls-remote https://github.com/AvandarLabs/avandar-tui-kit refs/heads/main | cut -f1)"
TOOLKIT_REV="$TOOLKIT_REV" perl -pi -e 's/(avandar-tui-kit", rev = ")[0-9a-f]{40}(", features = \[.*?)\]/$1$ENV{TOOLKIT_REV}$2, "widgets"]/' Cargo.toml
cargo update -p avandar-tui-kit
grep -c 'avandar-tui-kit".*, "widgets"\]' Cargo.toml
```

Expected: `1`. In `Cargo.lock` every toolkit crate comes from the new commit.

- [ ] **Step 2: Write the failing tests**

`color_boundary.rs` reads the source and lists the files that name a color.
`colors.rs` draws whole frames of the shell. `theme/tests.rs` is compiled once
Step 4 declares its module. The two guards learn the new fields and the new
signature of `draw_brain`.

Create `tests/color_boundary.rs`:

```rust
//! Where brain names a color. Everything else names a role of the theme, so
//! that it reads on a light terminal too.

use std::fs;
use std::path::{Path, PathBuf};

/// The files that may: brain's look on a dark terminal, the colors only a task
/// has, and what an agent is told its terminal looks like.
const COLOR_FILES: [&str; 3] = [
    "src/agent/pane.rs",
    "src/render/theme.rs",
    "src/tasks/render/style.rs",
];

fn rust_files(directory: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(directory).expect("read a source directory") {
        let path = entry.expect("read a source entry").path();
        let is_test = path
            .file_stem()
            .is_some_and(|stem| stem.to_string_lossy().ends_with("tests"));
        if is_test {
            continue;
        }
        if path.is_dir() {
            rust_files(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

/// `Color::from` passes a color on and `Color::Reset` is the terminal's own.
fn names_a_color(line: &str) -> bool {
    line.split("Color::")
        .skip(1)
        .any(|rest| !rest.starts_with("from") && !rest.starts_with("Reset"))
}

#[test]
fn only_the_theme_and_the_tasks_own_colors_name_a_color() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    rust_files(&root.join("src"), &mut files);

    let mut naming_a_color: Vec<String> = files
        .iter()
        .filter(|path| {
            let source = fs::read_to_string(path).expect("read a source file");
            let production = source
                .split("#[cfg(test)]\nmod tests {")
                .next()
                .unwrap_or("");
            let code = production
                .lines()
                .filter(|line| !line.trim_start().starts_with("//"));
            code.into_iter().any(names_a_color)
        })
        .map(|path| {
            path.strip_prefix(root)
                .expect("a file of this crate")
                .display()
                .to_string()
        })
        .collect();
    naming_a_color.sort();

    assert_eq!(naming_a_color, COLOR_FILES);
}
```

Create `src/render/theme/tests.rs`:

```rust
use avandar_tui_kit::widgets::style::{Oklab, Palette, Role, Theme};
use ratatui::style::{Color, Modifier, Style};

use super::{create_dark_theme, create_theme, filled, lifted, own_style};

const LIGHT: Color = Color::Rgb(0xff, 0xff, 0xff);

fn color(theme: &Theme, role: Role) -> Option<Color> {
    theme.style(role).fg
}

fn lightness(style: Style) -> f64 {
    let color = style.fg.expect("the text has a color");
    Oklab::from_color(color)
        .expect("the color is RGB")
        .lightness
}

#[test]
fn the_palette_follows_the_background() {
    assert_eq!(create_dark_theme().palette(), Palette::Dark);
    assert_eq!(create_theme(Some(LIGHT), false).palette(), Palette::Light);
    assert_eq!(create_theme(None, false).palette(), Palette::Unknown);
    assert_eq!(create_theme(Some(LIGHT), true).palette(), Palette::NoColor);
}

#[test]
fn a_dark_terminal_keeps_the_colors_brain_always_had() {
    let theme = create_dark_theme();
    for (role, expected) in [
        (Role::Heading, Color::Rgb(187, 154, 247)),
        (Role::Accent, Color::Rgb(125, 207, 255)),
        (Role::Value, Color::Rgb(192, 202, 245)),
        (Role::Muted, Color::Rgb(122, 134, 173)),
        (Role::Faint, Color::Rgb(78, 92, 122)),
        (Role::Success, Color::Rgb(158, 206, 106)),
        (Role::Error, Color::Rgb(247, 118, 142)),
    ] {
        assert_eq!(color(&theme, role), Some(expected), "{role:?}");
    }
}

#[test]
fn a_light_or_silent_terminal_gets_none_of_the_dark_colors() {
    let dark = create_dark_theme();
    for theme in [create_theme(Some(LIGHT), false), create_theme(None, false)] {
        for role in Role::ALL {
            if let Some(color) = color(&theme, *role) {
                assert_ne!(Some(color), dark.style(*role).fg, "{role:?}");
            }
        }
    }
}

#[test]
fn the_selected_text_moves_away_from_the_background() {
    let dark = create_dark_theme();
    let text = dark.style(Role::Muted);
    assert!(lightness(lifted(&dark, text)) > lightness(text));

    let light = create_theme(Some(LIGHT), false);
    let text = Style::new().fg(Color::Rgb(90, 90, 90));
    assert!(lightness(lifted(&light, text)) < lightness(text));

    // The terminal decides what its own colors look like.
    let unknown = create_theme(None, false);
    let text = Style::new().fg(Color::Cyan);
    assert_eq!(lifted(&unknown, text), text);
}

#[test]
fn without_color_only_modifiers_are_left() {
    let theme = create_theme(None, true);
    let priority = Color::Rgb(255, 158, 100);
    assert_eq!(own_style(&theme, priority), Style::new());
    let button = filled(&theme, Role::Error);
    assert_eq!((button.fg, button.bg), (None, None));
    assert!(button.add_modifier.contains(Modifier::REVERSED));

    let colored = create_theme(None, false);
    assert_eq!(own_style(&colored, priority).fg, Some(priority));
}
```

In `src/tui/app_brain/tests/mod.rs`, replace:

```rust
mod paste;
```

with:

```rust
mod paste;
mod colors;
```

Create `src/tui/app_brain/tests/colors.rs`:

```rust
//! What a whole frame is colored with, and that a new theme reaches the lines
//! the state keeps between frames.

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::{Buffer, Cell};
use ratatui::style::Color;

use avandar_tui_kit::widgets::style::{Role, Theme};

use super::*;
use crate::render::theme::{create_dark_theme, create_theme};
use crate::tui::action::GlobalAction;
use crate::tui::draw::draw;

fn app(temporary: &tempfile::TempDir) -> App {
    let cli = Cli::parse_from(["tasks"]);
    let mut app = test_app(temporary, &cli, AgentKind::Claude);
    let root = app.context.workspace_root().to_path_buf();
    std::fs::create_dir_all(root.join("projects")).unwrap();
    std::fs::write(root.join("projects/plan.md"), "# plan").unwrap();
    let mut task = crate::tasks::task::test_task("T1", "in_progress");
    task.name = "Draft the plan".to_owned();
    task.priority = "p1".to_owned();
    app.tasks.replace_rows(vec![task], Vec::new());
    app
}

fn frame(app: &mut App) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(100, 24)).unwrap();
    terminal.draw(|frame| draw(frame, app)).unwrap();
    terminal.backend().buffer().clone()
}

/// The cell where `text` starts.
fn cell_of(buffer: &Buffer, text: &str) -> Cell {
    let area = buffer.area;
    for y in area.top()..area.bottom() {
        let cells: Vec<&str> = (area.left()..area.right())
            .map(|x| buffer[(x, y)].symbol())
            .collect();
        if let Some(byte) = cells.concat().find(text) {
            let mut end = 0;
            let column = cells
                .iter()
                .position(|cell| {
                    end += cell.len();
                    end > byte
                })
                .unwrap();
            return buffer[(u16::try_from(column).unwrap(), y)].clone();
        }
    }
    panic!("{text:?} is not on the screen");
}

fn color(theme: &Theme, role: Role) -> Color {
    theme.style(role).fg.unwrap_or_default()
}

#[test]
fn a_new_theme_reaches_the_tasks_and_the_tree() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    frame(&mut app);

    let light = create_theme(Some(Color::Rgb(0xff, 0xff, 0xff)), false);
    for theme in [create_dark_theme(), light] {
        app.set_theme(theme);
        let tasks = frame(&mut app);
        assert_eq!(cell_of(&tasks, "TASKS").fg, color(&theme, Role::Heading));

        app.open_file_explorer();
        app.shell.select_tree_path(std::path::Path::new("/nowhere"));
        let tree = frame(&mut app);
        assert_eq!(cell_of(&tree, "projects/").fg, color(&theme, Role::Accent));
        app.execute_global_action(GlobalAction::ShowTasks);
    }
}

#[test]
fn the_priority_color_is_brains_own_on_every_background() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    let mut second = crate::tasks::task::test_task("T2", "not_started");
    second.priority = "p1".to_owned();
    let mut first = second.clone();
    first.id = "T1".to_owned();
    app.tasks.replace_rows(vec![first, second], Vec::new());

    for background in [
        None,
        Some(Color::Rgb(0xff, 0xff, 0xff)),
        Some(Color::Rgb(0, 0, 0)),
    ] {
        app.set_theme(create_theme(background, false));
        let tasks = frame(&mut app);
        let chip = cell_of(&tasks, "T2");
        assert_ne!(chip.fg, Color::Rgb(255, 158, 100), "the id has a role");
        let edge = cells_of(&tasks, "▎").pop().expect("a card edge");
        assert_eq!(edge.fg, Color::Rgb(255, 158, 100), "{background:?}");
    }
}

/// Every cell that draws `symbol`.
fn cells_of(buffer: &Buffer, symbol: &str) -> Vec<Cell> {
    let is_match = |cell: &&Cell| cell.symbol() == symbol;
    buffer.content.iter().filter(is_match).cloned().collect()
}

#[test]
fn with_color_off_no_cell_has_a_color() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    app.set_theme(create_theme(None, true));
    let assert_colorless = |app: &mut App, screen: &str| {
        for cell in &frame(app).content {
            assert_eq!(
                (cell.fg, cell.bg),
                (Color::Reset, Color::Reset),
                "{screen}: {cell:?}"
            );
        }
    };

    assert_colorless(&mut app, "tasks");
    app.execute_global_action(GlobalAction::ShowBrainSearch);
    assert_colorless(&mut app, "search");
    app.open_file_explorer();
    assert_colorless(&mut app, "tree");
    app.execute_global_action(GlobalAction::ShowShortcuts);
    assert_colorless(&mut app, "help");
}
```

In `tests/tui_state_aggregates_architecture/encapsulation.rs`, replace:

```rust
        "fndraw_brain(f:&mutFrame,context:&mutBrainPanelContext<'_>,area:Rect)"
```

with:

```rust
        "fndraw_brain(f:&mutFrame,theme:&Theme,context:&mutBrainPanelContext<'_>,area:Rect)"
```

In `tests/tui_state_aggregates_architecture/support/constants.rs`, replace:

```rust
    "set_assignment_filter",
```

with:

```rust
    "set_assignment_filter",
    "set_theme",
```

In `tests/tui_state_aggregates_architecture/support/constants.rs`, replace:

```rust
    "last_content_rows",
```

with:

```rust
    "last_content_rows",
    "row_theme",
```

In `tests/tui_state_aggregates_architecture/support/constants.rs`, replace:

```rust
    "restart_requested",
```

with:

```rust
    "restart_requested",
    "theme",
```

- [ ] **Step 3: Watch them fail**

```sh
cargo test --profile fast-test --test color_boundary
cargo test --profile fast-test --lib colors
```

Expected: FAIL. The first one's left side names 19 files, from
`src/agent/pane.rs` to `src/tui/sync_conflicts/draw.rs`. The second one does not
compile: `unresolved import` of `crate::render::theme`, and no method
`set_theme`.

- [ ] **Step 4: Make the theme**

Create `src/render/theme.rs`:

```rust
//! How brain's full-screen views look: the toolkit's roles, in brain's own
//! colors on a dark terminal.
//!
//! A view names a role for what it draws and never a color. The theme gives the
//! role its look: brain's own on a dark background, the toolkit's on a light
//! one, and the terminal's own colors when it does not say what its background
//! is. `NO_COLOR` leaves bold, dim, underline and reverse.
//!
//! Colors with a meaning only brain knows are not roles: a task's priority, its
//! status and how close its due date is. They live in `tasks::render::style` and
//! are the same on every background.

use avandar_tui_kit::widgets::style::{Palette, Role, Theme, shift_lightness};
use ratatui::style::{Color, Modifier, Style};

#[cfg(test)]
mod tests;

/// How far the text of a selected row moves away from the background, in Oklab
/// lightness.
///
/// Enough to read as lit next to a style that is already bold, little enough
/// that the hue still says what the row is: a larger step takes the commonest
/// rows out of sRGB, where they clip to near white.
const LIFT: f64 = 0.125;

/// brain's own look on a dark background. Roles that are not here look the way
/// the toolkit draws them.
const DARK_ROLES: [(Role, Style); 10] = [
    (Role::Heading, bold(187, 154, 247)),
    (Role::Accent, plain(125, 207, 255)),
    (Role::Value, plain(192, 202, 245)),
    (Role::Muted, plain(122, 134, 173)),
    (Role::Faint, plain(78, 92, 122)),
    (Role::Success, plain(158, 206, 106)),
    (Role::Warning, plain(255, 199, 119)),
    (Role::Error, plain(247, 118, 142)),
    (Role::Info, plain(187, 154, 247)),
    (Role::Prompt, bold(125, 207, 255)),
];

const fn plain(red: u8, green: u8, blue: u8) -> Style {
    Style::new().fg(Color::Rgb(red, green, blue))
}

const fn bold(red: u8, green: u8, blue: u8) -> Style {
    plain(red, green, blue).add_modifier(Modifier::BOLD)
}

/// The theme for a terminal with this background, or for one that did not say.
///
/// The one place brain's theme is made, so that a terminal that answers late
/// gets the same look as one that answered at once.
#[must_use]
pub(crate) fn create_theme(background: Option<Color>, is_color_disabled: bool) -> Theme {
    let theme = Theme::from_background(background, is_color_disabled);
    if theme.palette() != Palette::Dark {
        return theme;
    }
    DARK_ROLES
        .iter()
        .fold(theme, |theme, (role, style)| theme.with_role(*role, *style))
}

/// `style` as the text of a selected row: its color moved away from the
/// background.
#[must_use]
pub(crate) fn lifted(theme: &Theme, style: Style) -> Style {
    Style {
        fg: style.fg.map(|color| lifted_color(theme, color)),
        ..style
    }
}

/// `color` moved away from the background. A color that the terminal decides
/// stays as it is.
#[must_use]
pub(crate) fn lifted_color(theme: &Theme, color: Color) -> Color {
    match theme.palette() {
        Palette::Dark => shift_lightness(color, LIFT),
        Palette::Light => shift_lightness(color, -LIFT),
        Palette::Unknown | Palette::NoColor => color,
    }
}

/// The chosen button of a dialog: text on a fill in the role's color.
#[must_use]
pub(crate) const fn filled(theme: &Theme, role: Role) -> Style {
    theme
        .style(role)
        .add_modifier(Modifier::REVERSED.union(Modifier::BOLD))
}

/// A style with a color of brain's own, left out where color is off.
#[must_use]
pub(crate) const fn own_style(theme: &Theme, color: Color) -> Style {
    match theme.palette() {
        Palette::NoColor => Style::new(),
        Palette::Dark | Palette::Light | Palette::Unknown => Style::new().fg(color),
    }
}

/// The look on a dark background.
#[must_use]
pub(crate) fn create_dark_theme() -> Theme {
    create_theme(Some(Color::Rgb(0x1a, 0x1b, 0x26)), false)
}
```

Delete `src/render/oklab.rs`.

In `src/full_screen.rs`, replace:

```rust
use ratatui::{Terminal, backend::CrosstermBackend};
```

with:

```rust
use avandar_tui_kit::widgets::style::Theme;
use ratatui::{Terminal, backend::CrosstermBackend};

use crate::render::theme::create_dark_theme;
```

In `src/full_screen.rs`, replace:

```rust
    pub(crate) guard: TerminalGuard,
```

with:

```rust
    pub(crate) guard: TerminalGuard,
    /// How this screen looks.
    pub(crate) theme: Theme,
```

In `src/full_screen.rs`, replace:

```rust
        Ok(Some(Self { terminal, guard }))
```

with:

```rust
        Ok(Some(Self {
            terminal,
            guard,
            theme: create_dark_theme(),
        }))
```

In `src/tui/runtime/terminal.rs`, replace:

```rust
use avandar_tui_kit::term::guard::{TerminalGuard, TerminalSettings, TerminalStep};
```

with:

```rust
use avandar_tui_kit::term::guard::{TerminalSettings, TerminalStep};
use avandar_tui_kit::widgets::style::Theme;
```

In `src/tui/runtime/terminal.rs`, replace:

```rust
    // Dropped before the guard, like `FullScreen::terminal`.
    terminal: Option<ScreenTerminal>,
    guard: TerminalGuard,
```

with:

```rust
    /// `None` only in a test that has no terminal.
    screen: Option<FullScreen>,
```

In `src/tui/runtime/terminal.rs`, replace:

```rust
        let FullScreen { terminal, guard } = FullScreen::open(&shell_settings())?
            .context("brain's shell needs a terminal, and this process has none")?;
        for skipped in guard.report().skipped_steps {
```

with:

```rust
        let screen = FullScreen::open(&shell_settings())?
            .context("brain's shell needs a terminal, and this process has none")?;
        for skipped in screen.guard.report().skipped_steps {
```

In `src/tui/runtime/terminal.rs`, replace:

```rust
            terminal: Some(terminal),
            guard,
```

with:

```rust
            screen: Some(screen),
```

In `src/tui/runtime/terminal.rs`, replace:

```rust
    pub(crate) fn terminal_mut(&mut self) -> &mut ScreenTerminal {
        self.terminal
```

with:

```rust
    fn screen_mut(&mut self) -> &mut FullScreen {
        self.screen
```

In `src/tui/runtime/terminal.rs`, replace:

```rust
    /// Gives the terminal back. Repeating it tries again only what failed.
    pub(crate) fn restore(&mut self) -> Result<()> {
        Ok(self.guard.restore()?)
```

with:

```rust
    pub(crate) fn terminal_mut(&mut self) -> &mut ScreenTerminal {
        &mut self.screen_mut().terminal
    }

    /// The look for this terminal.
    pub(crate) fn theme(&mut self) -> Theme {
        self.screen_mut().theme
    }

    /// Gives the terminal back. Repeating it tries again only what failed.
    pub(crate) fn restore(&mut self) -> Result<()> {
        if let Some(screen) = &mut self.screen {
            screen.guard.restore()?;
        }
        Ok(())
```

In `src/tui/runtime/terminal.rs`, replace:

```rust
        Self {
            terminal: None,
            guard: TerminalGuard::inactive(),
        }
```

with:

```rust
        Self { screen: None }
```

In `src/tui/runtime/builder.rs`, replace:

```rust
        let terminal = timed_stage("acquire_terminal", || self.acquire_terminal())?;
```

with:

```rust
        let mut terminal = timed_stage("acquire_terminal", || self.acquire_terminal())?;
```

In `src/tui/runtime/builder.rs`, replace:

```rust
        })?;
        let restore_started = Instant::now();
```

with:

```rust
        })?;
        app.set_theme(terminal.theme());
        let restore_started = Instant::now();
```

In `src/tui/app_brain_tab.rs`, replace:

```rust

    /// Select a showable brain-panel tab and focus the panel. A receiver-run
```

with:

```rust

    /// Draw everything with `theme`.
    pub(crate) fn set_theme(&mut self, theme: avandar_tui_kit::widgets::style::Theme) {
        self.shell.set_theme(theme);
        self.tasks.set_theme(theme);
    }

    /// Select a showable brain-panel tab and focus the panel. A receiver-run
```

In `src/tui/state/shell.rs`, replace:

```rust

use crossterm::event::KeyCode;
```

with:

```rust

use avandar_tui_kit::widgets::style::Theme;
use crossterm::event::KeyCode;
```

In `src/tui/state/shell.rs`, replace:

```rust
use crate::main_view::{Dir, MainView, StartupDestination};
```

with:

```rust
use crate::main_view::{Dir, MainView, StartupDestination};
use crate::render::theme::create_theme;
```

In `src/tui/state/shell.rs`, replace:

```rust
    restart_requested: bool,
```

with:

```rust
    restart_requested: bool,
    /// How the whole shell looks. It follows the terminal's background.
    theme: Theme,
```

In `src/tui/state/shell.rs`, replace:

```rust
        let mut tree = crate::tree::TreeView::empty(brain_root);
```

with:

```rust
        let theme = create_theme(None, false);
        let mut tree = crate::tree::TreeView::empty(brain_root, theme);
```

In `src/tui/state/shell.rs`, replace:

```rust
            restart_requested: false,
        }
```

with:

```rust
            restart_requested: false,
            theme,
        }
    }

    pub(crate) const fn theme(&self) -> Theme {
        self.theme
    }

    pub(crate) fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
        self.tree.set_theme(self.search.entries(), theme);
```

In `src/tui/state/shell.rs`, replace:

```rust
        crate::picker::draw_into(frame, &mut self.search, area);
```

with:

```rust
        crate::picker::draw_into(frame, &self.theme, &mut self.search, area);
```

In `src/tui/state/tasks.rs`, replace:

```rust

use chrono::NaiveDate;
```

with:

```rust

use avandar_tui_kit::widgets::style::Theme;
use chrono::NaiveDate;
```

In `src/tui/state/tasks.rs`, replace:

```rust
use crate::personalization::tags::TagStyles;
```

with:

```rust
use crate::personalization::tags::TagStyles;
use crate::render::theme::create_theme;
```

In `src/tui/state/tasks.rs`, replace:

```rust
    last_content_rows: u16,
```

with:

```rust
    last_content_rows: u16,
    /// What the header and the body lines are colored with.
    row_theme: Theme,
```

In `src/tui/state/tasks.rs`, replace:

```rust
        let header = header_lines(&view, &task_options, active_view);
```

with:

```rust
        let row_theme = create_theme(None, false);
        let header = header_lines(&row_theme, &view, &task_options, active_view);
```

In `src/tui/state/tasks.rs`, replace:

```rust
            last_content_rows: 1,
```

with:

```rust
            last_content_rows: 1,
            row_theme,
```

In `src/tui/state/tasks.rs`, replace:

```rust
        self.header = header_lines(&spec, &self.task_options, Some(active_view));
```

with:

```rust
        self.header = header_lines(
            &self.row_theme,
            &spec,
            &self.task_options,
            Some(active_view),
        );
```

In `src/tui/state/tasks.rs`, replace:

```rust

    fn rematerialize_active_view(&mut self) {
```

with:

```rust

    /// Color the view with `theme`. Its lines are kept between frames, so they
    /// are made again.
    pub(crate) fn set_theme(&mut self, theme: Theme) {
        self.row_theme = theme;
        self.rematerialize_active_view();
    }

    fn rematerialize_active_view(&mut self) {
```

In `src/tui/state/tasks.rs`, replace:

```rust
        self.header = header_lines(&spec, &self.task_options, self.active_view);
```

with:

```rust
        self.header = header_lines(&self.row_theme, &spec, &self.task_options, self.active_view);
```

In `src/tui/state/tasks.rs`, replace:

```rust
            self.body_lines = no_matches_lines(&description);
```

with:

```rust
            self.body_lines = no_matches_lines(&self.row_theme, &description);
```

In `src/tui/state/tasks.rs`, replace:

```rust
        let (lines, ranges) = build_body_lines_with_ranges(
```

with:

```rust
        let (lines, ranges) = build_body_lines_with_ranges(
            &self.row_theme,
```

In `src/tui/state/shell/tree.rs`, replace:

```rust
        let brain_root = self.tree.brain_root().to_path_buf();
        let show_hidden = self.tree.show_hidden();
        self.tree =
            crate::tree::TreeView::explore(self.search.entries(), &brain_root, target, show_hidden);
```

with:

```rust
        self.tree.explore(self.search.entries(), target);
```

In `src/tui/state/shell/tree.rs`, replace:

```rust
        let brain_root = self.tree.brain_root().to_path_buf();
        let show_hidden = self.tree.show_hidden();
        self.tree = crate::tree::TreeView::explore(entries, &brain_root, target, show_hidden);
```

with:

```rust
        self.tree.explore(entries, target);
```

In `src/tui/state/shell/tree.rs`, replace:

```rust
        let brain_root = self.tree.brain_root().to_path_buf();
        let show_hidden = self.tree.show_hidden();
        self.tree = crate::tree::TreeView::collapsed(entries, &brain_root, show_hidden);
```

with:

```rust
        self.tree.collapse(entries);
```

In `src/tui/mod.rs`, replace:

```rust
use ratatui::style::Color;

use self::overlay::Overlay;
use self::state::{AppContext, AppServices, BrainPanelState, ShellState, StatusState, TasksState};

/// Subtle "elevation" background for the row(s) belonging to the currently
/// selected task.
const SELECTED_BG: Color = Color::Rgb(50, 56, 78);
```

with:

```rust
use self::overlay::Overlay;
use self::state::{AppContext, AppServices, BrainPanelState, ShellState, StatusState, TasksState};
```

- [ ] **Step 5: Draw lines with it**

The builders of lines take the theme first. In their own tests the dark theme
stands where a constant was.

In `src/render/mod.rs`, replace:

```rust
//! Palette + styled line helpers for the picker UI. Tokyo-Night-inspired,
//! tuned to match the `tasks` aesthetic.

pub(crate) mod oklab;
```

with:

```rust
//! Styled line helpers for the brain-directory views, and the theme every
//! full-screen view of brain draws with.

pub(crate) mod theme;
```

In `src/render/mod.rs`, replace:

```rust
use ratatui::{
    style::{Color, Modifier, Style},
```

with:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::{
    style::{Modifier, Style},
```

In `src/render/mod.rs`, replace:

```rust
// ---------------------------------------------------------------------------
// Palette
// ---------------------------------------------------------------------------

pub const TEXT_PRIMARY: Color = Color::Rgb(192, 202, 245);
pub const TEXT_DIM: Color = Color::Rgb(122, 134, 173);
pub const TEXT_VERY_DIM: Color = Color::Rgb(78, 92, 122);

pub const ACCENT_PURPLE: Color = Color::Rgb(187, 154, 247);
pub const ACCENT_CYAN: Color = Color::Rgb(125, 207, 255);
pub const ACCENT_YELLOW: Color = Color::Rgb(224, 175, 104);
/// Positive-action green (Tokyo-Night). Used for the "Create PDF"
/// confirmation modal — a constructive, non-destructive action.
pub const ACCENT_GREEN: Color = Color::Rgb(158, 206, 106);
/// Destructive-action red (Tokyo-Night). Used for the "Delete" confirmation
/// modal to warn that the action is irreversible-looking (it trashes a file).
pub const ACCENT_RED: Color = Color::Rgb(247, 118, 142);

const MATCH_HIGHLIGHT: Color = Color::Rgb(255, 199, 119);
pub const SELECTED_BG: Color = Color::Rgb(36, 40, 59);

/// How much of its own lightness the cursor's tree row gains.
///
/// Enough to read as lit next to a base style that is already bold, little
/// enough that the hue still says what the row is. Measured against the
/// palette rather than picked: by 0.18 the two commonest rows are far enough
/// outside the sRGB gamut to clip to near-white, throwing away exactly the
/// colour the highlight exists to show off. At 0.125 every kind still reads as
/// itself (a note lands on `226,237,255`, a directory on `158,241,255`) while
/// gaining a clear step of +0.11 in Oklab L.
const SELECTION_LIFT: f32 = 0.125;

// ---------------------------------------------------------------------------
// Reusable styles
// ---------------------------------------------------------------------------

const fn primary_bold() -> Style {
    Style::new().fg(TEXT_PRIMARY).add_modifier(Modifier::BOLD)
}

const fn dim() -> Style {
    Style::new().fg(TEXT_DIM)
}

const fn very_dim() -> Style {
    Style::new().fg(TEXT_VERY_DIM)
}

fn sep_span() -> Span<'static> {
    Span::styled(" · ", very_dim())
```

with:

```rust
use self::theme::lifted;

fn primary_bold(theme: &Theme) -> Style {
    theme.style(Role::Value).add_modifier(Modifier::BOLD)
}

/// `style` on the row the cursor is on.
fn on_the_selection(theme: &Theme, style: Style) -> Style {
    theme.selected_over(style).add_modifier(Modifier::BOLD)
}

fn sep_span(theme: &Theme) -> Span<'static> {
    Span::styled(" · ", theme.style(Role::Faint))
```

In `src/render/mod.rs`, replace:

```rust
pub fn header_line(scope: &str, total: usize, matched: usize) -> Line<'static> {
    let title = Style::new().fg(ACCENT_PURPLE).add_modifier(Modifier::BOLD);
```

with:

```rust
pub fn header_line(theme: &Theme, scope: &str, total: usize, matched: usize) -> Line<'static> {
    let title = theme.style(Role::Heading);
```

In `src/render/mod.rs`, replace:

```rust
        sep_span(),
        Span::styled(scope.to_owned(), primary_bold()),
        sep_span(),
        Span::styled(format!("{matched} of {total}"), dim()),
```

with:

```rust
        sep_span(theme),
        Span::styled(scope.to_owned(), primary_bold(theme)),
        sep_span(theme),
        Span::styled(format!("{matched} of {total}"), theme.style(Role::Muted)),
```

In `src/render/mod.rs`, replace:

```rust
pub fn input_line(query: &str) -> Line<'static> {
    let prompt = Style::new().fg(ACCENT_PURPLE).add_modifier(Modifier::BOLD);
    let text = Style::new().fg(TEXT_PRIMARY);
```

with:

```rust
pub fn input_line(theme: &Theme, query: &str) -> Line<'static> {
    let prompt = theme.style(Role::Heading);
    let text = theme.style(Role::Value);
```

In `src/render/mod.rs`, replace:

```rust
pub fn separator_line(width: usize) -> Line<'static> {
    Line::from(Span::styled("─".repeat(width), very_dim()))
```

with:

```rust
pub fn separator_line(theme: &Theme, width: usize) -> Line<'static> {
    Line::from(Span::styled("─".repeat(width), theme.style(Role::Faint)))
```

In `src/render/mod.rs`, replace:

```rust
pub fn section_header_line(label: &str, count: usize) -> Line<'static> {
```

with:

```rust
pub fn section_header_line(theme: &Theme, label: &str, count: usize) -> Line<'static> {
```

In `src/render/mod.rs`, replace:

```rust
            Style::new().fg(ACCENT_CYAN).add_modifier(Modifier::BOLD),
        ),
        sep_span(),
        Span::styled(format!("{count}"), very_dim()),
```

with:

```rust
            theme.style(Role::Accent).add_modifier(Modifier::BOLD),
        ),
        sep_span(theme),
        Span::styled(format!("{count}"), theme.style(Role::Faint)),
```

In `src/render/mod.rs`, replace:

```rust
pub fn empty_line(query_empty: bool) -> Line<'static> {
```

with:

```rust
pub fn empty_line(theme: &Theme, query_empty: bool) -> Line<'static> {
```

In `src/render/mod.rs`, replace:

```rust
        Style::new().fg(TEXT_DIM).add_modifier(Modifier::ITALIC),
```

with:

```rust
        theme.style(Role::Muted).add_modifier(Modifier::ITALIC),
```

In `src/render/mod.rs`, replace:

```rust
pub fn entry_line(
```

with:

```rust
pub fn entry_line(
    theme: &Theme,
```

In `src/render/mod.rs`, replace:

```rust
        Style::new()
            .fg(TEXT_PRIMARY)
            .bg(SELECTED_BG)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::new().fg(TEXT_DIM)
    };
    let hl = if selected {
        Style::new()
            .fg(MATCH_HIGHLIGHT)
            .bg(SELECTED_BG)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::new()
            .fg(MATCH_HIGHLIGHT)
            .add_modifier(Modifier::BOLD)
```

with:

```rust
        on_the_selection(theme, theme.style(Role::Value))
    } else {
        theme.style(Role::Muted)
    };
    let hl = if selected {
        on_the_selection(theme, theme.style(Role::Warning))
    } else {
        theme.style(Role::Warning).add_modifier(Modifier::BOLD)
```

In `src/render/mod.rs`, replace:

```rust
        Style::new()
            .fg(ACCENT_CYAN)
            .bg(SELECTED_BG)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::new().fg(TEXT_VERY_DIM)
```

with:

```rust
        on_the_selection(theme, theme.style(Role::Accent))
    } else {
        theme.style(Role::Faint)
```

In `src/render/mod.rs`, replace:

```rust
pub const fn selected_row_background() -> Style {
    Style::new().bg(SELECTED_BG).add_modifier(Modifier::BOLD)
```

with:

```rust
pub fn selected_row_background(theme: &Theme) -> Style {
    on_the_selection(theme, Style::new())
```

In `src/render/mod.rs`, replace:

```rust
pub(crate) fn tree_row_style(kind: FileKind, hidden: bool) -> Style {
    let base = match kind {
        FileKind::ParentRow => very_dim(),
        FileKind::Directory => Style::new().fg(ACCENT_CYAN).add_modifier(Modifier::BOLD),
        FileKind::Runnable => Style::new().fg(ACCENT_GREEN),
        FileKind::Note => Style::new().fg(TEXT_PRIMARY),
        FileKind::Data => Style::new().fg(ACCENT_YELLOW),
        FileKind::Rendered => Style::new().fg(ACCENT_PURPLE),
        FileKind::Archive => Style::new().fg(ACCENT_RED),
        FileKind::Other => dim(),
```

with:

```rust
pub(crate) fn tree_row_style(theme: &Theme, kind: FileKind, hidden: bool) -> Style {
    let base = match kind {
        FileKind::ParentRow => theme.style(Role::Faint),
        FileKind::Directory => theme.style(Role::Accent).add_modifier(Modifier::BOLD),
        FileKind::Runnable => theme.style(Role::Success),
        FileKind::Note => theme.style(Role::Value),
        FileKind::Data => theme.style(Role::Warning),
        FileKind::Rendered => theme.style(Role::Info),
        FileKind::Archive => theme.style(Role::Error),
        FileKind::Other => theme.style(Role::Muted),
```

In `src/render/mod.rs`, replace:

```rust
/// The cursor brightens the row's own colour rather than only bolding it: a
/// directory's base style is already bold, so bold alone left the one row the
/// reader is looking at visually unchanged. A hidden row stays dimmed under
/// the cursor, because being hidden is a fact about the file rather than about
/// where the cursor is; the lift is measured against the row's own unselected
/// colour, so a dimmed row still brightens relative to itself.
#[must_use]
pub(crate) fn tree_row_selected_style(kind: FileKind, hidden: bool) -> Style {
    let base = tree_row_style(kind, hidden);
    let Some(foreground) = base.fg else {
        return selected_row_background();
    };
    base.fg(oklab::lighten(foreground, SELECTION_LIFT))
        .bg(SELECTED_BG)
        .add_modifier(Modifier::BOLD)
```

with:

```rust
/// The cursor moves the row's own colour away from the background rather than
/// only bolding it: a directory's base style is already bold, so bold alone
/// left the one row the reader is looking at visually unchanged. A hidden row stays dimmed under
/// the cursor, because being hidden is a fact about the file rather than about
/// where the cursor is; the lift is measured against the row's own unselected
/// colour, so a dimmed row still stands out from itself.
#[must_use]
pub(crate) fn tree_row_selected_style(theme: &Theme, kind: FileKind, hidden: bool) -> Style {
    let base = tree_row_style(theme, kind, hidden);
    on_the_selection(theme, lifted(theme, base))
```

In `src/render/mod.rs`, replace:

```rust
pub fn tree_header_line(scope: &str, count: usize) -> Line<'static> {
    let title = Style::new().fg(ACCENT_PURPLE).add_modifier(Modifier::BOLD);
```

with:

```rust
pub fn tree_header_line(theme: &Theme, scope: &str, count: usize) -> Line<'static> {
    let title = theme.style(Role::Heading);
```

In `src/render/mod.rs`, replace:

```rust
        sep_span(),
        Span::styled(scope.to_owned(), primary_bold()),
        sep_span(),
        Span::styled(
            format!("{count} {}", if count == 1 { "item" } else { "items" }),
            dim(),
```

with:

```rust
        sep_span(theme),
        Span::styled(scope.to_owned(), primary_bold(theme)),
        sep_span(theme),
        Span::styled(
            format!("{count} {}", if count == 1 { "item" } else { "items" }),
            theme.style(Role::Muted),
```

In `src/render/mod.rs`, replace:

```rust
pub fn tree_footer_line() -> Line<'static> {
    let key = primary_bold();
    let lbl = dim();
    let dot = very_dim();
```

with:

```rust
pub fn tree_footer_line(theme: &Theme) -> Line<'static> {
    let key = primary_bold(theme);
    let lbl = theme.style(Role::Muted);
    let dot = theme.style(Role::Faint);
```

In `src/render/mod.rs`, replace:

```rust
pub fn footer_line() -> Line<'static> {
    let key = primary_bold();
    let lbl = dim();
    let dot = very_dim();
```

with:

```rust
pub fn footer_line(theme: &Theme) -> Line<'static> {
    let key = primary_bold(theme);
    let lbl = theme.style(Role::Muted);
    let dot = theme.style(Role::Faint);
```

In `src/render/mod.rs`, replace:

```rust
mod tests {
```

with:

```rust
mod tests {
    use avandar_tui_kit::widgets::style::Oklab;
    use ratatui::style::Color;

    use super::theme::create_dark_theme;
```

In `src/render/mod.rs`, replace:

```rust
        let line = header_line("search · 'rust'", 120, 7);
```

with:

```rust
        let line = header_line(&create_dark_theme(), "search · 'rust'", 120, 7);
```

In `src/render/mod.rs`, replace:

```rust
        let line = input_line("borrow");
```

with:

```rust
        let line = input_line(&create_dark_theme(), "borrow");
```

In `src/render/mod.rs`, replace:

```rust
        let text = text_of(&section_header_line("Projects", 12));
```

with:

```rust
        let text = text_of(&section_header_line(&create_dark_theme(), "Projects", 12));
```

In `src/render/mod.rs`, replace:

```rust
            text_of(&empty_line(true)),
            "  No entries found in this workspace."
        );
        assert!(text_of(&empty_line(false)).contains("No matches"));
```

with:

```rust
            text_of(&empty_line(&create_dark_theme(), true)),
            "  No entries found in this workspace."
        );
        assert!(text_of(&empty_line(&create_dark_theme(), false)).contains("No matches"));
```

In `src/render/mod.rs`, replace:

```rust
        let line = entry_line(display, &BTreeSet::new(), false);
```

with:

```rust
        let line = entry_line(&create_dark_theme(), display, &BTreeSet::new(), false);
```

In `src/render/mod.rs`, replace:

```rust
        let line = entry_line(display, &hl, false);
```

with:

```rust
        let line = entry_line(&create_dark_theme(), display, &hl, false);
```

In `src/render/mod.rs`, replace:

```rust
        assert_eq!(highlighted.style.fg, Some(MATCH_HIGHLIGHT));
```

with:

```rust
        assert_eq!(
            highlighted.style.fg,
            create_dark_theme().style(Role::Warning).fg
        );
```

In `src/render/mod.rs`, replace:

```rust
        let line = entry_line("note.md", &BTreeSet::new(), true);
        assert!(
            line.spans.iter().any(|s| s.style.bg == Some(SELECTED_BG)),
```

with:

```rust
        let line = entry_line(&create_dark_theme(), "note.md", &BTreeSet::new(), true);
        assert!(
            line.spans
                .iter()
                .any(|s| s.style.bg == create_dark_theme().style(Role::Selected).bg),
```

In `src/render/mod.rs`, replace:

```rust
            .map(|kind| tree_row_style(kind, false).fg)
```

with:

```rust
            .map(|kind| tree_row_style(&create_dark_theme(), kind, false).fg)
```

In `src/render/mod.rs`, replace:

```rust
            let plain = tree_row_style(kind, false);
            let hidden = tree_row_style(kind, true);
```

with:

```rust
            let plain = tree_row_style(&create_dark_theme(), kind, false);
            let hidden = tree_row_style(&create_dark_theme(), kind, true);
```

In `src/render/mod.rs`, replace:

```rust
            tree_row_style(FileKind::Directory, false)
```

with:

```rust
            tree_row_style(&create_dark_theme(), FileKind::Directory, false)
```

In `src/render/mod.rs`, replace:

```rust
            tree_row_style(FileKind::Directory, true)
```

with:

```rust
            tree_row_style(&create_dark_theme(), FileKind::Directory, true)
```

In `src/render/mod.rs`, replace:

```rust
        let style = selected_row_background();
```

with:

```rust
        let style = selected_row_background(&create_dark_theme());
```

In `src/render/mod.rs`, replace:

```rust
        assert_eq!(style.bg, Some(SELECTED_BG));
```

with:

```rust
        assert_eq!(style.bg, create_dark_theme().style(Role::Selected).bg);
```

In `src/render/mod.rs`, replace:

```rust
        oklab::to_oklab(style.fg.expect("every kind names a foreground"))
```

with:

```rust
        Oklab::from_color(style.fg.expect("every kind names a foreground"))
```

In `src/render/mod.rs`, replace:

```rust
            let plain = tree_row_style(kind, false);
            let selected = tree_row_selected_style(kind, false);
```

with:

```rust
            let plain = tree_row_style(&create_dark_theme(), kind, false);
            let selected = tree_row_selected_style(&create_dark_theme(), kind, false);
```

In `src/render/mod.rs`, replace:

```rust
        let plain = tree_row_style(FileKind::Directory, false);
        let selected = tree_row_selected_style(FileKind::Directory, false);

        assert_eq!(plain.fg, Some(ACCENT_CYAN));
```

with:

```rust
        let plain = tree_row_style(&create_dark_theme(), FileKind::Directory, false);
        let selected = tree_row_selected_style(&create_dark_theme(), FileKind::Directory, false);

        assert_eq!(plain.fg, create_dark_theme().style(Role::Accent).fg);
```

In `src/render/mod.rs`, replace:

```rust
            let selected = tree_row_selected_style(kind, false);

            assert_eq!(selected.bg, Some(SELECTED_BG), "{kind:?}");
```

with:

```rust
            let selected = tree_row_selected_style(&create_dark_theme(), kind, false);

            assert_eq!(
                selected.bg,
                create_dark_theme().style(Role::Selected).bg,
                "{kind:?}"
            );
```

In `src/render/mod.rs`, replace:

```rust
            let hidden = tree_row_selected_style(kind, true);
```

with:

```rust
            let hidden = tree_row_selected_style(&create_dark_theme(), kind, true);
```

In `src/render/mod.rs`, replace:

```rust
                lightness_of(hidden) > lightness_of(tree_row_style(kind, true)),
```

with:

```rust
                lightness_of(hidden)
                    > lightness_of(tree_row_style(&create_dark_theme(), kind, true)),
```

In `src/render/mod.rs`, replace:

```rust
        let one = tree_header_line("tree · projects", 1);
```

with:

```rust
        let one = tree_header_line(&create_dark_theme(), "tree · projects", 1);
```

In `src/render/mod.rs`, replace:

```rust
        let many = tree_header_line("tree · projects", 42);
```

with:

```rust
        let many = tree_header_line(&create_dark_theme(), "tree · projects", 42);
```

In `src/tasks/render/style.rs`, replace:

```rust
//! The Tokyo-Night-ish palette plus the small style/label primitives and
//! inline span builders the rest of `render` composes from.

```

with:

```rust
//! What only a task has a color for (its priority, its status and how close its
//! due date is), plus the small style/label primitives and inline span builders
//! the rest of `render` composes from.

use avandar_tui_kit::widgets::style::{Role, Theme};
```

In `src/tasks/render/style.rs`, replace:

```rust
// ---------------------------------------------------------------------------
// Palette (Tokyo-Night-ish; designed to read well on a dark terminal)
// ---------------------------------------------------------------------------

pub(super) const TEXT_PRIMARY: Color = Color::Rgb(192, 202, 245); // soft white
pub(super) const TEXT_DIM: Color = Color::Rgb(122, 134, 173); // medium dim
pub(super) const TEXT_VERY_DIM: Color = Color::Rgb(78, 92, 122); // very dim

pub(super) const ACCENT_PURPLE: Color = Color::Rgb(187, 154, 247); // IDs, brand mark
pub(super) const ACCENT_CYAN: Color = Color::Rgb(125, 207, 255); // project / link
pub(super) const ACCENT_GREEN: Color = Color::Rgb(158, 206, 106); // tomorrow / soon
```

with:

```rust
use crate::render::theme::own_style;

// ---------------------------------------------------------------------------
// brain's own colors, the same on every background
// ---------------------------------------------------------------------------
```

In `src/tasks/render/style.rs`, replace:

```rust
pub(super) const DUE_TODAY: Color = Color::Rgb(255, 199, 119); // gold
pub(super) const DUE_OVERDUE: Color = Color::Rgb(247, 118, 142); // pink-red
```

with:

```rust
const DUE_OVERDUE: Color = Color::Rgb(247, 118, 142); // pink-red
const DUE_TODAY: Color = Color::Rgb(255, 199, 119); // gold
const DUE_WEEK: Color = Color::Rgb(158, 206, 106); // green
const DUE_MONTH: Color = Color::Rgb(125, 207, 255); // cyan
```

In `src/tasks/render/style.rs`, replace:

```rust
pub(super) const STATUS_DONE: Color = Color::Rgb(70, 78, 110); // dim
```

with:

```rust
const STATUS_DONE: Color = Color::Rgb(70, 78, 110); // dim
```

In `src/tasks/render/style.rs`, replace:

```rust
#[must_use]
pub const fn priority_color(p: &str) -> Color {
    match p.as_bytes() {
        b"p0" => PRIO_P0,
        b"p1" => PRIO_P1,
        b"p2" => PRIO_P2,
        b"p3" => PRIO_P3,
        b"p4" => PRIO_P4,
        _ => TEXT_DIM,
```

with:

```rust
/// How a task's priority is drawn, its card's edge included.
#[must_use]
pub fn priority_style(theme: &Theme, priority: &str) -> Style {
    let style = match priority {
        "p0" => own_style(theme, PRIO_P0),
        "p1" => own_style(theme, PRIO_P1),
        "p2" => own_style(theme, PRIO_P2),
        "p3" => own_style(theme, PRIO_P3),
        "p4" => own_style(theme, PRIO_P4),
        _ => theme.style(Role::Muted),
    };
    style.add_modifier(Modifier::BOLD)
}

/// How a task's status is drawn.
#[must_use]
pub fn status_style(theme: &Theme, status: &str) -> Style {
    match status {
        "done" => done_style(theme),
        "in_progress" => own_style(theme, STATUS_PROGRESS),
        _ => theme.style(Role::Muted),
```

In `src/tasks/render/style.rs`, replace:

```rust
#[must_use]
pub const fn priority_style(p: &str) -> Style {
    Style::new()
        .fg(priority_color(p))
        .add_modifier(Modifier::BOLD)
}

#[must_use]
pub const fn status_style(s: &str) -> Style {
    match s.as_bytes() {
        b"done" => Style::new()
            .fg(STATUS_DONE)
            .add_modifier(Modifier::CROSSED_OUT),
        b"in_progress" => Style::new().fg(STATUS_PROGRESS),
        _ => Style::new().fg(TEXT_DIM),
    }
```

with:

```rust
/// What belongs to a finished task: its status, its name and its due date.
pub(super) const fn done_style(theme: &Theme) -> Style {
    own_style(theme, STATUS_DONE).add_modifier(Modifier::CROSSED_OUT)
}

/// What holds a task back: a hard deadline and what it waits for. It looks like
/// an overdue date.
pub(super) const fn alarm_style(theme: &Theme) -> Style {
    own_style(theme, DUE_OVERDUE)
```

In `src/tasks/render/style.rs`, replace:

```rust
pub(super) fn dim(text: impl Into<String>) -> Span<'static> {
    Span::styled(text.into(), Style::new().fg(TEXT_DIM))
}

pub(super) fn very_dim(text: impl Into<String>) -> Span<'static> {
    Span::styled(text.into(), Style::new().fg(TEXT_VERY_DIM))
}

pub(super) fn sep() -> Span<'static> {
    Span::styled(" · ", Style::new().fg(TEXT_VERY_DIM))
}

pub(super) fn accent(priority: &str) -> Span<'static> {
    Span::styled(
        ACCENT_GLYPH,
        Style::new()
            .fg(priority_color(priority))
            .add_modifier(Modifier::BOLD),
    )
```

with:

```rust
pub(super) fn dim(theme: &Theme, text: impl Into<String>) -> Span<'static> {
    Span::styled(text.into(), theme.style(Role::Muted))
}

pub(super) fn very_dim(theme: &Theme, text: impl Into<String>) -> Span<'static> {
    Span::styled(text.into(), theme.style(Role::Faint))
}

pub(super) fn sep(theme: &Theme) -> Span<'static> {
    Span::styled(" · ", theme.style(Role::Faint))
}

pub(super) fn accent(theme: &Theme, priority: &str) -> Span<'static> {
    Span::styled(ACCENT_GLYPH, priority_style(theme, priority))
```

In `src/tasks/render/style.rs`, replace:

```rust
pub fn due_span(due: Option<NaiveDate>, today: NaiveDate, done: bool) -> Span<'static> {
    let Some(d) = due else {
        return Span::styled("no due date", Style::new().fg(TEXT_VERY_DIM));
    };
    if done {
        return Span::styled(
            d.to_string(),
            Style::new()
                .fg(STATUS_DONE)
                .add_modifier(Modifier::CROSSED_OUT),
        );
```

with:

```rust
pub fn due_span(
    theme: &Theme,
    due: Option<NaiveDate>,
    today: NaiveDate,
    done: bool,
) -> Span<'static> {
    let Some(d) = due else {
        return Span::styled("no due date", theme.style(Role::Faint));
    };
    if done {
        return Span::styled(d.to_string(), done_style(theme));
```

In `src/tasks/render/style.rs`, replace:

```rust
        1 => (format!("tomorrow ({d})"), ACCENT_GREEN, true),
        2..=7 => (format!("in {diff}d ({d})"), ACCENT_GREEN, false),
        8..=30 => (format!("in {diff}d ({d})"), ACCENT_CYAN, false),
        _ => (d.to_string(), DUE_FAR, false),
    };
    let mut style = Style::new().fg(color);
```

with:

```rust
        1 => (format!("tomorrow ({d})"), DUE_WEEK, true),
        2..=7 => (format!("in {diff}d ({d})"), DUE_WEEK, false),
        8..=30 => (format!("in {diff}d ({d})"), DUE_MONTH, false),
        _ => (d.to_string(), DUE_FAR, false),
    };
    let mut style = own_style(theme, color);
```

In `src/tasks/render/style.rs`, replace:

```rust
    use super::{due_span, truncate, type_label};
```

with:

```rust
    use super::{due_span, truncate, type_label};
    use crate::render::theme::create_dark_theme;
```

In `src/tasks/render/style.rs`, replace:

```rust
        let span = due_span(None, today, false);
```

with:

```rust
        let span = due_span(&create_dark_theme(), None, today, false);
```

In `src/tasks/render/style.rs`, replace:

```rust
        let span = due_span(Some(today), today, false);
```

with:

```rust
        let span = due_span(&create_dark_theme(), Some(today), today, false);
```

In `src/tasks/render/style.rs`, replace:

```rust
        let span = due_span(Some(d(2026, 6, 24)), today, false);
```

with:

```rust
        let span = due_span(&create_dark_theme(), Some(d(2026, 6, 24)), today, false);
```

In `src/tasks/render/style.rs`, replace:

```rust
        let span = due_span(Some(d(2026, 6, 28)), today, false);
```

with:

```rust
        let span = due_span(&create_dark_theme(), Some(d(2026, 6, 28)), today, false);
```

In `src/tasks/render/style.rs`, replace:

```rust
        let span = due_span(Some(d(2026, 6, 20)), today, false);
```

with:

```rust
        let span = due_span(&create_dark_theme(), Some(d(2026, 6, 20)), today, false);
```

In `src/tasks/render/style.rs`, replace:

```rust
        let span = due_span(Some(d(2026, 6, 20)), today, true);
```

with:

```rust
        let span = due_span(&create_dark_theme(), Some(d(2026, 6, 20)), today, true);
```

In `src/tasks/render/card.rs`, replace:

```rust
use chrono::NaiveDate;
use ratatui::{
    style::{Modifier, Style},
```

with:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme};
use chrono::NaiveDate;
use ratatui::{
    style::Modifier,
```

In `src/tasks/render/card.rs`, replace:

```rust
    ACCENT_CYAN, ACCENT_PURPLE, DUE_OVERDUE, DUE_TODAY, STATUS_DONE, TEXT_DIM, TEXT_PRIMARY,
    accent, dim, due_span, energy_icon, priority_style, sep, status_label, status_style, truncate,
    type_label, very_dim,
```

with:

```rust
    accent, alarm_style, dim, done_style, due_span, energy_icon, priority_style, sep, status_label,
    status_style, truncate, type_label, very_dim,
```

In `src/tasks/render/card.rs`, replace:

```rust
fn header_chip_line(
```

with:

```rust
fn header_chip_line(
    theme: &Theme,
```

In `src/tasks/render/card.rs`, replace:

```rust
    spans.push(accent(&task.priority));
    spans.push(Span::styled(
        format!("{:<5}", task.id),
        Style::new().fg(ACCENT_PURPLE).add_modifier(Modifier::BOLD),
```

with:

```rust
    spans.push(accent(theme, &task.priority));
    spans.push(Span::styled(
        format!("{:<5}", task.id),
        theme.style(Role::Heading),
```

In `src/tasks/render/card.rs`, replace:

```rust
        priority_style(&task.priority),
```

with:

```rust
        priority_style(theme, &task.priority),
```

In `src/tasks/render/card.rs`, replace:

```rust
    if !task.types.is_empty() {
        spans.push(sep());
```

with:

```rust
    if !task.types.is_empty() {
        spans.push(sep(theme));
```

In `src/tasks/render/card.rs`, replace:

```rust
        spans.push(Span::styled(labels.join(" · "), Style::new().fg(TEXT_DIM)));
    }
    if task.hard_deadline {
        spans.push(sep());
        spans.push(Span::styled(
            "⚠ hard",
            Style::new().fg(DUE_OVERDUE).add_modifier(Modifier::BOLD),
```

with:

```rust
        spans.push(Span::styled(labels.join(" · "), theme.style(Role::Muted)));
    }
    if task.hard_deadline {
        spans.push(sep(theme));
        spans.push(Span::styled(
            "⚠ hard",
            alarm_style(theme).add_modifier(Modifier::BOLD),
```

In `src/tasks/render/card.rs`, replace:

```rust
        spans.push(sep());
        spans.push(Span::styled(
            format!("↻ deferred ×{}", task.defer_count),
            Style::new().fg(DUE_TODAY),
```

with:

```rust
        spans.push(sep(theme));
        spans.push(Span::styled(
            format!("↻ deferred ×{}", task.defer_count),
            theme.style(Role::Warning),
```

In `src/tasks/render/card.rs`, replace:

```rust
    if task.has_linear() {
        spans.push(sep());
```

with:

```rust
    if task.has_linear() {
        spans.push(sep(theme));
```

In `src/tasks/render/card.rs`, replace:

```rust
            Style::new().fg(TEXT_DIM),
```

with:

```rust
            theme.style(Role::Muted),
```

In `src/tasks/render/card.rs`, replace:

```rust
fn name_line(task: &Task) -> Line<'static> {
    let style = if task.is_done() {
        Style::new()
            .fg(STATUS_DONE)
            .add_modifier(Modifier::CROSSED_OUT)
    } else {
        Style::new().fg(TEXT_PRIMARY).add_modifier(Modifier::BOLD)
    };
    Line::from(vec![
        accent(&task.priority),
```

with:

```rust
fn name_line(theme: &Theme, task: &Task) -> Line<'static> {
    let style = if task.is_done() {
        done_style(theme)
    } else {
        theme.style(Role::Value).add_modifier(Modifier::BOLD)
    };
    Line::from(vec![
        accent(theme, &task.priority),
```

In `src/tasks/render/card.rs`, replace:

```rust
fn meta_line(task: &Task, today: NaiveDate, show_assignment: bool) -> Line<'static> {
    let mut spans: Vec<Span<'static>> = Vec::with_capacity(12);
    spans.push(accent(&task.priority));
    spans.push(due_span(task.due_date, today, task.is_done()));
    spans.push(sep());
    spans.push(Span::styled(
        status_label(&task.status),
        status_style(&task.status),
```

with:

```rust
fn meta_line(theme: &Theme, task: &Task, today: NaiveDate, show_assignment: bool) -> Line<'static> {
    let mut spans: Vec<Span<'static>> = Vec::with_capacity(12);
    spans.push(accent(theme, &task.priority));
    spans.push(due_span(theme, task.due_date, today, task.is_done()));
    spans.push(sep(theme));
    spans.push(Span::styled(
        status_label(&task.status),
        status_style(theme, &task.status),
```

In `src/tasks/render/card.rs`, replace:

```rust
        spans.push(sep());
        spans.push(dim(format!("assigned to {assigned_to}")));
```

with:

```rust
        spans.push(sep(theme));
        spans.push(dim(theme, format!("assigned to {assigned_to}")));
```

In `src/tasks/render/card.rs`, replace:

```rust
        spans.push(sep());
        spans.push(Span::styled(
            format!("📁 {}", task.project),
            Style::new().fg(ACCENT_CYAN),
```

with:

```rust
        spans.push(sep(theme));
        spans.push(Span::styled(
            format!("📁 {}", task.project),
            theme.style(Role::Accent),
```

In `src/tasks/render/card.rs`, replace:

```rust
        spans.push(sep());
        spans.push(Span::styled(
            format!("@{}", task.context),
            Style::new().fg(ACCENT_PURPLE),
```

with:

```rust
        spans.push(sep(theme));
        spans.push(Span::styled(
            format!("@{}", task.context),
            theme.style(Role::Info),
```

In `src/tasks/render/card.rs`, replace:

```rust
        spans.push(sep());
        spans.push(dim(format!(
            "{} {}",
            energy_icon(&task.energy),
            task.energy
        )));
    }
    if let Some(mins) = task.estimated_duration {
        spans.push(sep());
        spans.push(dim(format!("⏱ {mins}m")));
    }
    if !task.blocked_by.is_empty() {
        spans.push(sep());
        spans.push(Span::styled(
            format!("🚧 blocked by {}", task.blocked_by.join(", ")),
            Style::new().fg(DUE_OVERDUE),
```

with:

```rust
        spans.push(sep(theme));
        spans.push(dim(
            theme,
            format!("{} {}", energy_icon(&task.energy), task.energy),
        ));
    }
    if let Some(mins) = task.estimated_duration {
        spans.push(sep(theme));
        spans.push(dim(theme, format!("⏱ {mins}m")));
    }
    if !task.blocked_by.is_empty() {
        spans.push(sep(theme));
        spans.push(Span::styled(
            format!("🚧 blocked by {}", task.blocked_by.join(", ")),
            alarm_style(theme),
```

In `src/tasks/render/card.rs`, replace:

```rust
fn see_also_line(task: &Task) -> Option<Line<'static>> {
```

with:

```rust
fn see_also_line(theme: &Theme, task: &Task) -> Option<Line<'static>> {
```

In `src/tasks/render/card.rs`, replace:

```rust
        accent(&task.priority),
        very_dim("↪ "),
        Span::styled(truncate(trimmed, 110), Style::new().fg(ACCENT_CYAN)),
```

with:

```rust
        accent(theme, &task.priority),
        very_dim(theme, "↪ "),
        Span::styled(truncate(trimmed, 110), theme.style(Role::Accent)),
```

In `src/tasks/render/card.rs`, replace:

```rust
pub fn task_lines(
```

with:

```rust
pub fn task_lines(
    theme: &Theme,
```

In `src/tasks/render/card.rs`, replace:

```rust
    lines.push(header_chip_line(task, tag_styles));
    lines.push(name_line(task));
    lines.push(meta_line(task, today, show_assignment));
    lines.extend(notes_lines(task, notes_expanded));
    if let Some(l) = see_also_line(task) {
```

with:

```rust
    lines.push(header_chip_line(theme, task, tag_styles));
    lines.push(name_line(theme, task));
    lines.push(meta_line(theme, task, today, show_assignment));
    lines.extend(notes_lines(theme, task, notes_expanded));
    if let Some(l) = see_also_line(theme, task) {
```

In `src/tasks/render/card.rs`, replace:

```rust
pub fn build_body_lines_with_ranges(
```

with:

```rust
pub fn build_body_lines_with_ranges(
    theme: &Theme,
```

In `src/tasks/render/card.rs`, replace:

```rust
        let task_l = task_lines(task, today, is_expanded(task), show_assignment, tag_styles);
```

with:

```rust
        let task_l = task_lines(
            theme,
            task,
            today,
            is_expanded(task),
            show_assignment,
            tag_styles,
        );
```

In `src/tasks/render/card.rs`, replace:

```rust
    use super::task_lines;
```

with:

```rust
    use super::task_lines;
    use crate::render::theme::create_dark_theme;
```

In `src/tasks/render/card.rs`, replace:

```rust
        let lines = task_lines(&t, today, false, false, &styles());
```

with:

```rust
        let lines = task_lines(&create_dark_theme(), &t, today, false, false, &styles());
```

In `src/tasks/render/card.rs`, replace:

```rust
        let collapsed = task_lines(&t, today, false, false, &styles());
        let expanded = task_lines(&t, today, true, false, &styles());
```

with:

```rust
        let collapsed = task_lines(&create_dark_theme(), &t, today, false, false, &styles());
        let expanded = task_lines(&create_dark_theme(), &t, today, true, false, &styles());
```

In `src/tasks/render/card.rs`, replace:

```rust
        assert!(!flat(&task_lines(&t, today, false, false, &styles())).contains("AVA"));
```

with:

```rust
        assert!(
            !flat(&task_lines(
                &create_dark_theme(),
                &t,
                today,
                false,
                false,
                &styles()
            ))
            .contains("AVA")
        );
```

In `src/tasks/render/card.rs`, replace:

```rust
        let shared = flat(&task_lines(&task, today, false, true, &styles()));
        let personal = flat(&task_lines(&task, today, false, false, &styles()));
```

with:

```rust
        let shared = flat(&task_lines(
            &create_dark_theme(),
            &task,
            today,
            false,
            true,
            &styles(),
        ));
        let personal = flat(&task_lines(
            &create_dark_theme(),
            &task,
            today,
            false,
            false,
            &styles(),
        ));
```

In `src/tasks/render/chrome.rs`, replace:

```rust
use ratatui::{
    style::{Modifier, Style},
```

with:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::{
    style::Modifier,
```

In `src/tasks/render/chrome.rs`, replace:

```rust
use super::style::{
    ACCENT_CYAN, ACCENT_PURPLE, DUE_TODAY, TEXT_DIM, TEXT_PRIMARY, TEXT_VERY_DIM, sep, very_dim,
};
```

with:

```rust
use super::style::{sep, very_dim};
```

In `src/tasks/render/chrome.rs`, replace:

```rust
pub(crate) fn header_lines(
```

with:

```rust
pub(crate) fn header_lines(
    theme: &Theme,
```

In `src/tasks/render/chrome.rs`, replace:

```rust
    let title_style = Style::new().fg(ACCENT_PURPLE).add_modifier(Modifier::BOLD);
    let primary_style = Style::new().fg(TEXT_PRIMARY).add_modifier(Modifier::BOLD);
    let dim_style = Style::new().fg(TEXT_DIM);
```

with:

```rust
    let title_style = theme.style(Role::Heading);
    let primary_style = theme.style(Role::Value).add_modifier(Modifier::BOLD);
    let dim_style = theme.style(Role::Muted);
```

In `src/tasks/render/chrome.rs`, replace:

```rust
        sep(),
```

with:

```rust
        sep(theme),
```

In `src/tasks/render/chrome.rs`, replace:

```rust
        top.push(sep());
        top.push(Span::styled(view.subtitle.clone(), dim_style));
    }
    top.push(sep());
```

with:

```rust
        top.push(sep(theme));
        top.push(Span::styled(view.subtitle.clone(), dim_style));
    }
    top.push(sep(theme));
```

In `src/tasks/render/chrome.rs`, replace:

```rust
    lines.push(view_strip_line(active_view));
```

with:

```rust
    lines.push(view_strip_line(theme, active_view));
```

In `src/tasks/render/chrome.rs`, replace:

```rust
            very_dim("filters · "),
            Span::styled(chips.join(" · "), Style::new().fg(DUE_TODAY)),
```

with:

```rust
            very_dim(theme, "filters · "),
            Span::styled(chips.join(" · "), theme.style(Role::Warning)),
```

In `src/tasks/render/chrome.rs`, replace:

```rust
fn view_strip_line(active: Option<View>) -> Line<'static> {
    let mut spans: Vec<Span<'static>> = Vec::with_capacity(View::CYCLE.len() * 2 + 2);
    spans.push(Span::raw(" "));
    spans.push(very_dim("view · "));
    for (i, v) in View::CYCLE.iter().enumerate() {
        if i > 0 {
            spans.push(very_dim(" · "));
```

with:

```rust
fn view_strip_line(theme: &Theme, active: Option<View>) -> Line<'static> {
    let mut spans: Vec<Span<'static>> = Vec::with_capacity(View::CYCLE.len() * 2 + 2);
    spans.push(Span::raw(" "));
    spans.push(very_dim(theme, "view · "));
    for (i, v) in View::CYCLE.iter().enumerate() {
        if i > 0 {
            spans.push(very_dim(theme, " · "));
```

In `src/tasks/render/chrome.rs`, replace:

```rust
            Style::new().fg(DUE_TODAY).add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(TEXT_DIM)
```

with:

```rust
            theme.style(Role::Warning).add_modifier(Modifier::BOLD)
        } else {
            theme.style(Role::Muted)
```

In `src/tasks/render/chrome.rs`, replace:

```rust
pub fn compact_footer_line(width: u16, pending_count: Option<usize>) -> Line<'static> {
    let key = Style::new().fg(TEXT_PRIMARY).add_modifier(Modifier::BOLD);
    let lbl = Style::new().fg(TEXT_DIM);
    let dot = Style::new().fg(TEXT_VERY_DIM);
```

with:

```rust
pub fn compact_footer_line(
    theme: &Theme,
    width: u16,
    pending_count: Option<usize>,
) -> Line<'static> {
    let key = theme.style(Role::Value).add_modifier(Modifier::BOLD);
    let lbl = theme.style(Role::Muted);
    let dot = theme.style(Role::Faint);
```

In `src/tasks/render/chrome.rs`, replace:

```rust
            Style::new().fg(ACCENT_CYAN).add_modifier(Modifier::BOLD),
```

with:

```rust
            theme.style(Role::Accent).add_modifier(Modifier::BOLD),
```

In `src/tasks/render/chrome.rs`, replace:

```rust
pub fn search_footer_line() -> Line<'static> {
    let key = Style::new().fg(TEXT_PRIMARY).add_modifier(Modifier::BOLD);
    let lbl = Style::new().fg(TEXT_DIM);
    let dot = Style::new().fg(TEXT_VERY_DIM);
```

with:

```rust
pub fn search_footer_line(theme: &Theme) -> Line<'static> {
    let key = theme.style(Role::Value).add_modifier(Modifier::BOLD);
    let lbl = theme.style(Role::Muted);
    let dot = theme.style(Role::Faint);
```

In `src/tasks/render/chrome.rs`, replace:

```rust
pub fn search_bar_line(query: &str, matches: usize, total: usize) -> Line<'static> {
    Line::from(vec![
        Span::raw(" "),
        Span::styled(
            "/",
            Style::new().fg(ACCENT_PURPLE).add_modifier(Modifier::BOLD),
        ),
```

with:

```rust
pub fn search_bar_line(theme: &Theme, query: &str, matches: usize, total: usize) -> Line<'static> {
    Line::from(vec![
        Span::raw(" "),
        Span::styled("/", theme.style(Role::Heading)),
```

In `src/tasks/render/chrome.rs`, replace:

```rust
            Style::new().fg(TEXT_PRIMARY).add_modifier(Modifier::BOLD),
        ),
        Span::raw("   "),
        very_dim(format!("{matches} of {total} matches")),
```

with:

```rust
            theme.style(Role::Value).add_modifier(Modifier::BOLD),
        ),
        Span::raw("   "),
        very_dim(theme, format!("{matches} of {total} matches")),
```

In `src/tasks/render/chrome.rs`, replace:

```rust
pub fn no_matches_lines(query: &str) -> Vec<Line<'static>> {
```

with:

```rust
pub fn no_matches_lines(theme: &Theme, query: &str) -> Vec<Line<'static>> {
```

In `src/tasks/render/chrome.rs`, replace:

```rust
            Style::new().fg(DUE_TODAY).add_modifier(Modifier::BOLD),
```

with:

```rust
            theme.style(Role::Warning).add_modifier(Modifier::BOLD),
```

In `src/tasks/render/chrome.rs`, replace:

```rust
            Style::new().fg(TEXT_DIM),
```

with:

```rust
            theme.style(Role::Muted),
```

In `src/tasks/render/markdown.rs`, replace:

```rust
use ratatui::{
    style::{Color, Modifier, Style},
```

with:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::{
    style::{Modifier, Style},
```

In `src/tasks/render/markdown.rs`, replace:

```rust
use super::style::{ACCENT_CYAN, TEXT_DIM, TEXT_PRIMARY, accent, truncate, very_dim};

const NOTE_CODE: Color = super::style::ACCENT_GREEN; // inline `code` spans
```

with:

```rust
use super::style::{accent, truncate, very_dim};
```

In `src/tasks/render/markdown.rs`, replace:

```rust
fn inline_spans(text: &str, base: Style) -> Vec<Span<'static>> {
```

with:

```rust
fn inline_spans(theme: &Theme, text: &str, base: Style) -> Vec<Span<'static>> {
```

In `src/tasks/render/markdown.rs`, replace:

```rust
            spans.push(Span::styled(content, Style::new().fg(NOTE_CODE)));
```

with:

```rust
            spans.push(Span::styled(content, theme.style(Role::Success)));
```

In `src/tasks/render/markdown.rs`, replace:

```rust
fn markdown_note_lines(notes: &str, priority: &str) -> Vec<Line<'static>> {
```

with:

```rust
fn markdown_note_lines(theme: &Theme, notes: &str, priority: &str) -> Vec<Line<'static>> {
```

In `src/tasks/render/markdown.rs`, replace:

```rust
        let mut spans: Vec<Span<'static>> = vec![accent(priority), very_dim(glyph)];
```

with:

```rust
        let mut spans: Vec<Span<'static>> = vec![accent(theme, priority), very_dim(theme, glyph)];
```

In `src/tasks/render/markdown.rs`, replace:

```rust
                body,
                Style::new().fg(TEXT_PRIMARY).add_modifier(Modifier::BOLD),
            ));
        } else if let Some(body) = bullet_body(trimmed) {
            spans.push(Span::styled("• ", Style::new().fg(ACCENT_CYAN)));
            spans.extend(inline_spans(body, Style::new().fg(TEXT_DIM)));
        } else if let Some(body) = trimmed.strip_prefix("> ") {
            spans.push(very_dim("▏ "));
            spans.extend(inline_spans(body, Style::new().fg(TEXT_DIM)));
        } else {
            spans.extend(inline_spans(trimmed, Style::new().fg(TEXT_DIM)));
```

with:

```rust
                theme,
                body,
                theme.style(Role::Value).add_modifier(Modifier::BOLD),
            ));
        } else if let Some(body) = bullet_body(trimmed) {
            spans.push(Span::styled("• ", theme.style(Role::Accent)));
            spans.extend(inline_spans(theme, body, theme.style(Role::Muted)));
        } else if let Some(body) = trimmed.strip_prefix("> ") {
            spans.push(very_dim(theme, "▏ "));
            spans.extend(inline_spans(theme, body, theme.style(Role::Muted)));
        } else {
            spans.extend(inline_spans(theme, trimmed, theme.style(Role::Muted)));
```

In `src/tasks/render/markdown.rs`, replace:

```rust
pub(super) fn notes_lines(task: &Task, expanded: bool) -> Vec<Line<'static>> {
```

with:

```rust
pub(super) fn notes_lines(theme: &Theme, task: &Task, expanded: bool) -> Vec<Line<'static>> {
```

In `src/tasks/render/markdown.rs`, replace:

```rust
        return markdown_note_lines(task.notes.trim_matches('\n'), &task.priority);
    }
    vec![Line::from(vec![
        accent(&task.priority),
        very_dim("↳ "),
        Span::styled(truncate(trimmed, 110), Style::new().fg(TEXT_DIM)),
```

with:

```rust
        return markdown_note_lines(theme, task.notes.trim_matches('\n'), &task.priority);
    }
    vec![Line::from(vec![
        accent(theme, &task.priority),
        very_dim(theme, "↳ "),
        Span::styled(truncate(trimmed, 110), theme.style(Role::Muted)),
```

In `src/tasks/render/markdown.rs`, replace:

```rust
    use super::{bullet_body, heading_body, inline_spans, markdown_note_lines, notes_lines};
```

with:

```rust
    use super::{bullet_body, heading_body, inline_spans, markdown_note_lines, notes_lines};
    use crate::render::theme::create_dark_theme;
```

In `src/tasks/render/markdown.rs`, replace:

```rust
        let spans = inline_spans("a **b** c", Style::new());
```

with:

```rust
        let spans = inline_spans(&create_dark_theme(), "a **b** c", Style::new());
```

In `src/tasks/render/markdown.rs`, replace:

```rust
            let spans = inline_spans(src, Style::new());
```

with:

```rust
            let spans = inline_spans(&create_dark_theme(), src, Style::new());
```

In `src/tasks/render/markdown.rs`, replace:

```rust
        let spans = inline_spans("run `cargo test`", Style::new());
```

with:

```rust
        let spans = inline_spans(&create_dark_theme(), "run `cargo test`", Style::new());
```

In `src/tasks/render/markdown.rs`, replace:

```rust
        let spans = inline_spans("a * b", Style::new());
```

with:

```rust
        let spans = inline_spans(&create_dark_theme(), "a * b", Style::new());
```

In `src/tasks/render/markdown.rs`, replace:

```rust
        let lines = markdown_note_lines("first\nsecond\nthird", "p2");
```

with:

```rust
        let lines = markdown_note_lines(&create_dark_theme(), "first\nsecond\nthird", "p2");
```

In `src/tasks/render/markdown.rs`, replace:

```rust
        let lines = markdown_note_lines("a\n\nb", "p2");
```

with:

```rust
        let lines = markdown_note_lines(&create_dark_theme(), "a\n\nb", "p2");
```

In `src/tasks/render/markdown.rs`, replace:

```rust
        assert_eq!(notes_lines(&t, false).len(), 0);
        assert_eq!(notes_lines(&t, true).len(), 0);
```

with:

```rust
        assert_eq!(notes_lines(&create_dark_theme(), &t, false).len(), 0);
        assert_eq!(notes_lines(&create_dark_theme(), &t, true).len(), 0);
```

In `src/tasks/render/markdown.rs`, replace:

```rust
        let lines = notes_lines(&t, false);
```

with:

```rust
        let lines = notes_lines(&create_dark_theme(), &t, false);
```

In `src/tasks/render/markdown.rs`, replace:

```rust
        let lines = notes_lines(&t, true);
```

with:

```rust
        let lines = notes_lines(&create_dark_theme(), &t, true);
```

In `src/tree/build.rs`, replace:

```rust

use ratatui::text::{Line, Span};
```

with:

```rust

use avandar_tui_kit::widgets::style::Theme;
use ratatui::text::{Line, Span};
```

In `src/tree/build.rs`, replace:

```rust
pub(crate) fn build_tree(
```

with:

```rust
pub(crate) fn build_tree(
    theme: &Theme,
```

In `src/tree/build.rs`, replace:

```rust
        items.push(TreeItem::new_leaf(parent, parent_row_line()));
    }
    items.extend(items_under(root, &children));
```

with:

```rust
        items.push(TreeItem::new_leaf(parent, parent_row_line(theme)));
    }
    items.extend(items_under(theme, root, &children));
```

In `src/tree/build.rs`, replace:

```rust
fn items_under(parent: &Path, children: &Children) -> Vec<TreeItem<'static, PathBuf>> {
```

with:

```rust
fn items_under(
    theme: &Theme,
    parent: &Path,
    children: &Children,
) -> Vec<TreeItem<'static, PathBuf>> {
```

In `src/tree/build.rs`, replace:

```rust
            let line = row_line(path, classify(path, node.is_dir), node.hidden);
```

with:

```rust
            let line = row_line(theme, path, classify(path, node.is_dir), node.hidden);
```

In `src/tree/build.rs`, replace:

```rust
                TreeItem::new(path.clone(), line, items_under(path, children)).ok()
```

with:

```rust
                TreeItem::new(path.clone(), line, items_under(theme, path, children)).ok()
```

In `src/tree/build.rs`, replace:

```rust
fn row_line(path: &Path, kind: FileKind, hidden: bool) -> Line<'static> {
    Line::from(Span::styled(
        label_for(path, kind == FileKind::Directory),
        render::tree_row_style(kind, hidden),
```

with:

```rust
fn row_line(theme: &Theme, path: &Path, kind: FileKind, hidden: bool) -> Line<'static> {
    Line::from(Span::styled(
        label_for(path, kind == FileKind::Directory),
        render::tree_row_style(theme, kind, hidden),
```

In `src/tree/build.rs`, replace:

```rust
fn parent_row_line() -> Line<'static> {
    Line::from(Span::styled(
        PARENT_ROW_LABEL,
        render::tree_row_style(FileKind::ParentRow, false),
```

with:

```rust
fn parent_row_line(theme: &Theme) -> Line<'static> {
    Line::from(Span::styled(
        PARENT_ROW_LABEL,
        render::tree_row_style(theme, FileKind::ParentRow, false),
```

In `src/tree/build.rs`, replace:

```rust
    use super::*;
    use crate::entry::Bucket;
```

with:

```rust
    use avandar_tui_kit::widgets::style::Role;

    use super::*;
    use crate::entry::Bucket;
    use crate::render::theme::create_dark_theme;
```

In `src/tree/build.rs`, replace:

```rust
            file("/brain/projects/loose.md"),
        ];

        let items = build_tree(
            &entries,
            Path::new("/brain/projects"),
            Path::new("/brain"),
```

with:

```rust
            file("/brain/projects/loose.md"),
        ];

        let items = build_tree(
            &create_dark_theme(),
            &entries,
            Path::new("/brain/projects"),
            Path::new("/brain"),
```

In `src/tree/build.rs`, replace:

```rust
            dir("/brain/projects/beta"),
        ];

        let items = build_tree(
            &entries,
            Path::new("/brain/projects"),
            Path::new("/brain"),
```

with:

```rust
            dir("/brain/projects/beta"),
        ];

        let items = build_tree(
            &create_dark_theme(),
            &entries,
            Path::new("/brain/projects"),
            Path::new("/brain"),
```

In `src/tree/build.rs`, replace:

```rust
        let entries = vec![dir("/brain/projects/empty")];

        let items = build_tree(
            &entries,
            Path::new("/brain/projects"),
```

with:

```rust
        let entries = vec![dir("/brain/projects/empty")];

        let items = build_tree(
            &create_dark_theme(),
            &entries,
            Path::new("/brain/projects"),
```

In `src/tree/build.rs`, replace:

```rust
        let entries = vec![file("/brain/projects/plan.md")];

        let items = build_tree(
            &entries,
            Path::new("/brain/projects"),
```

with:

```rust
        let entries = vec![file("/brain/projects/plan.md")];

        let items = build_tree(
            &create_dark_theme(),
            &entries,
            Path::new("/brain/projects"),
```

In `src/tree/build.rs`, replace:

```rust
        let entries = vec![file("/brain/projects/plan.md")];

        let items = build_tree(&entries, Path::new("/brain"), Path::new("/brain"), false).items;

```

with:

```rust
        let entries = vec![file("/brain/projects/plan.md")];

        let items = build_tree(
            &create_dark_theme(),
            &entries,
            Path::new("/brain"),
            Path::new("/brain"),
            false,
        )
        .items;

```

In `src/tree/build.rs`, replace:

```rust
        ];

        let items = build_tree(&entries, Path::new("/brain"), Path::new("/brain"), false).items;

```

with:

```rust
        ];

        let items = build_tree(
            &create_dark_theme(),
            &entries,
            Path::new("/brain"),
            Path::new("/brain"),
            false,
        )
        .items;

```

In `src/tree/build.rs`, replace:

```rust
            file("/brain/areas/health/log.md"),
        ];

        let items = build_tree(
            &entries,
            Path::new("/brain/projects"),
            Path::new("/brain"),
```

with:

```rust
            file("/brain/areas/health/log.md"),
        ];

        let items = build_tree(
            &create_dark_theme(),
            &entries,
            Path::new("/brain/projects"),
            Path::new("/brain"),
```

In `src/tree/build.rs`, replace:

```rust
        let line = row_line(
```

with:

```rust
        let line = row_line(
            &create_dark_theme(),
```

In `src/tree/build.rs`, replace:

```rust
        assert_eq!(style.fg, Some(render::ACCENT_CYAN));
```

with:

```rust
        assert_eq!(style.fg, create_dark_theme().style(Role::Accent).fg);
```

In `src/tree/build.rs`, replace:

```rust
        let line = row_line(path, classify(path, false), true);
```

with:

```rust
        let line = row_line(&create_dark_theme(), path, classify(path, false), true);
```

In `src/tree/build.rs`, replace:

```rust
            Some(render::ACCENT_YELLOW),
```

with:

```rust
            create_dark_theme().style(Role::Warning).fg,
```

In `src/tree/build.rs`, replace:

```rust
        let line = parent_row_line();

        assert_eq!(text_of(&line), PARENT_ROW_LABEL);
        assert_eq!(style_of(&line).fg, Some(render::TEXT_VERY_DIM));
```

with:

```rust
        let line = parent_row_line(&create_dark_theme());

        assert_eq!(text_of(&line), PARENT_ROW_LABEL);
        assert_eq!(
            style_of(&line).fg,
            create_dark_theme().style(Role::Faint).fg
        );
```

In `src/tree/build.rs`, replace:

```rust
            file("/brain/projects/.secret.md"),
        ];

        let tree = build_tree(
            &entries,
            Path::new("/brain/projects"),
            Path::new("/brain"),
            true,
```

with:

```rust
            file("/brain/projects/.secret.md"),
        ];

        let tree = build_tree(
            &create_dark_theme(),
            &entries,
            Path::new("/brain/projects"),
            Path::new("/brain"),
            true,
```

In `src/tree/build.rs`, replace:

```rust
            file("/brain/projects/.secret.md"),
        ];

        let tree = build_tree(
            &entries,
            Path::new("/brain/projects"),
            Path::new("/brain"),
            false,
```

with:

```rust
            file("/brain/projects/.secret.md"),
        ];

        let tree = build_tree(
            &create_dark_theme(),
            &entries,
            Path::new("/brain/projects"),
            Path::new("/brain"),
            false,
```

In `src/tree/build.rs`, replace:

```rust
        let hidden = build_tree(
```

with:

```rust
        let hidden = build_tree(
            &create_dark_theme(),
```

In `src/tree/build.rs`, replace:

```rust
        let shown = build_tree(
```

with:

```rust
        let shown = build_tree(
            &create_dark_theme(),
```

In `src/tree/input.rs`, replace:

```rust
        TreeView::explore(
```

with:

```rust
        TreeView::explored(
```

In `src/tree/input.rs`, replace:

```rust
        // here without drawing anything.
        let mut view = TreeView::explore(
```

with:

```rust
        // here without drawing anything.
        let mut view = TreeView::explored(
```

In `src/tree/input.rs`, replace:

```rust
        // Enter inert until an arrow key recovers.
        let mut view = TreeView::explore(
```

with:

```rust
        // Enter inert until an arrow key recovers.
        let mut view = TreeView::explored(
```

In `src/tree/input.rs`, replace:

```rust
        // `l` / `h` open and close, which the open set shows with no render.
        let mut view = TreeView::explore(
```

with:

```rust
        // `l` / `h` open and close, which the open set shows with no render.
        let mut view = TreeView::explored(
```

In `src/tree/input.rs`, replace:

```rust
        ];
        let mut view = TreeView::explore(
```

with:

```rust
        ];
        let mut view = TreeView::explored(
```

In `src/tree/mod.rs`, replace:

```rust

use ratatui::style::Style;
```

with:

```rust

use avandar_tui_kit::widgets::style::Theme;
use ratatui::style::Style;
```

In `src/tree/mod.rs`, replace:

```rust
    show_hidden: bool,
```

with:

```rust
    show_hidden: bool,
    /// What the rows are colored with. Every build reads it.
    theme: Theme,
```

In `src/tree/mod.rs`, replace:

```rust
    pub(crate) fn empty(brain_root: &Path) -> Self {
```

with:

```rust
    pub(crate) fn empty(brain_root: &Path, theme: Theme) -> Self {
```

In `src/tree/mod.rs`, replace:

```rust
            show_hidden: false,
```

with:

```rust
            show_hidden: false,
            theme,
```

In `src/tree/mod.rs`, replace:

```rust
    pub(crate) fn explore(
        entries: &[Entry],
        brain_root: &Path,
        target: &Path,
        show_hidden: bool,
    ) -> Self {
        let root = root::scope_root(entries, brain_root);
        let mut view = Self::empty(brain_root);
        view.show_hidden = show_hidden;
        view.rebuild(entries, &root);
        for opened in build::opened_for(target, &view.root) {
            view.state.open(opened);
        }
        let identifier = build::identifier_path(target, &view.root);
        if !identifier.is_empty() {
            view.state.select(identifier);
        }
        view
```

with:

```rust
    pub(crate) fn explore(&mut self, entries: &[Entry], target: &Path) {
        let root = root::scope_root(entries, &self.brain_root);
        self.reroot(entries, &root);
        for opened in build::opened_for(target, &self.root) {
            self.state.open(opened);
        }
        let identifier = build::identifier_path(target, &self.root);
        if !identifier.is_empty() {
            self.state.select(identifier);
        }
    }

    /// Color the rows with `theme`, keeping the root and the cursor.
    pub(crate) fn set_theme(&mut self, entries: &[Entry], theme: Theme) {
        self.theme = theme;
        let root = self.root.clone();
        self.rebuild(entries, &root);
```

In `src/tree/mod.rs`, replace:

```rust
    pub(crate) fn collapsed(entries: &[Entry], brain_root: &Path, show_hidden: bool) -> Self {
        let mut view = Self::empty(brain_root);
        view.show_hidden = show_hidden;
        view.rebuild(entries, brain_root);
        if let Some(first) = view.items.first() {
            view.state.select(vec![first.identifier().clone()]);
        }
        view
```

with:

```rust
    pub(crate) fn collapse(&mut self, entries: &[Entry]) {
        let brain_root = self.brain_root.clone();
        self.reroot(entries, &brain_root);
        if let Some(first) = self.items.first() {
            self.state.select(vec![first.identifier().clone()]);
        }
```

In `src/tree/mod.rs`, replace:

```rust
        let BuiltTree { items, nodes } =
            build::build_tree(entries, root, &self.brain_root, self.show_hidden);
```

with:

```rust
        let BuiltTree { items, nodes } = build::build_tree(
            &self.theme,
            entries,
            root,
            &self.brain_root,
            self.show_hidden,
        );
```

In `src/tree/mod.rs`, replace:

```rust
            return render::selected_row_background();
        };
        if self.is_parent_row(&path) {
            return render::tree_row_selected_style(FileKind::ParentRow, false);
        }
        self.nodes
            .get(&path)
            .map_or_else(render::selected_row_background, |node| {
                render::tree_row_selected_style(classify(&path, node.is_dir), node.hidden)
            })
```

with:

```rust
            return render::selected_row_background(&self.theme);
        };
        if self.is_parent_row(&path) {
            return render::tree_row_selected_style(&self.theme, FileKind::ParentRow, false);
        }
        self.nodes.get(&path).map_or_else(
            || render::selected_row_background(&self.theme),
            |node| {
                let kind = classify(&path, node.is_dir);
                render::tree_row_selected_style(&self.theme, kind, node.hidden)
            },
        )
    }
}

#[cfg(test)]
impl TreeView {
    /// A tree opened on `target`, the way the shell opens it.
    pub(crate) fn explored(
        entries: &[Entry],
        brain_root: &Path,
        target: &Path,
        show_hidden: bool,
    ) -> Self {
        let mut view = Self::empty(brain_root, render::theme::create_dark_theme());
        view.set_show_hidden(show_hidden);
        view.explore(entries, target);
        view
```

In `src/tree/mod.rs`, replace:

```rust
    use crate::entry::Bucket;
```

with:

```rust
    use crate::entry::Bucket;
    use crate::render::theme::create_dark_theme;
```

In `src/tree/mod.rs`, replace:

```rust
    fn exploring_an_entry_roots_at_the_scope_and_selects_that_entry() {
        let view = TreeView::explore(
```

with:

```rust
    fn exploring_an_entry_roots_at_the_scope_and_selects_that_entry() {
        let view = TreeView::explored(
```

In `src/tree/mod.rs`, replace:

```rust
    fn exploring_opens_the_ancestors_so_the_target_is_visible() {
        let view = TreeView::explore(
```

with:

```rust
    fn exploring_opens_the_ancestors_so_the_target_is_visible() {
        let view = TreeView::explored(
```

In `src/tree/mod.rs`, replace:

```rust
    fn re_rooting_moves_the_root_rebuilds_the_items_and_drops_the_cursor() {
        let mut view = TreeView::explore(
```

with:

```rust
    fn re_rooting_moves_the_root_rebuilds_the_items_and_drops_the_cursor() {
        let mut view = TreeView::explored(
```

In `src/tree/mod.rs`, replace:

```rust
        // that is gone.
        let mut view = TreeView::explore(
```

with:

```rust
        // that is gone.
        let mut view = TreeView::explored(
```

In `src/tree/mod.rs`, replace:

```rust
    fn a_refresh_keeps_a_selection_that_is_still_there() {
        let mut view = TreeView::explore(
```

with:

```rust
    fn a_refresh_keeps_a_selection_that_is_still_there() {
        let mut view = TreeView::explored(
```

In `src/tree/mod.rs`, replace:

```rust
        // under it. Dropping it as "gone" would clear the cursor on a refresh.
        let mut view = TreeView::explore(
```

with:

```rust
        // under it. Dropping it as "gone" would clear the cursor on a refresh.
        let mut view = TreeView::explored(
```

In `src/tree/mod.rs`, replace:

```rust
    fn the_parent_row_is_reported_as_a_re_root_not_an_entry() {
        let view = TreeView::explore(
```

with:

```rust
    fn the_parent_row_is_reported_as_a_re_root_not_an_entry() {
        let view = TreeView::explored(
```

In `src/tree/mod.rs`, replace:

```rust
    fn a_tree_at_the_brain_root_has_no_parent_row_to_confuse_an_entry_with() {
        let mut view = TreeView::explore(
```

with:

```rust
    fn a_tree_at_the_brain_root_has_no_parent_row_to_confuse_an_entry_with() {
        let mut view = TreeView::explored(
```

In `src/tree/mod.rs`, replace:

```rust
    fn an_empty_tree_starts_at_the_brain_root_with_nothing_selected() {
        let view = TreeView::empty(Path::new("/brain"));
```

with:

```rust
    fn an_empty_tree_starts_at_the_brain_root_with_nothing_selected() {
        let view = TreeView::empty(Path::new("/brain"), create_dark_theme());
```

In `src/tree/mod.rs`, replace:

```rust
        let view = TreeView::collapsed(&entries(), Path::new("/brain"), false);
```

with:

```rust
        let mut view = TreeView::empty(Path::new("/brain"), create_dark_theme());
        view.collapse(&entries());
```

In `src/tree/mod.rs`, replace:

```rust
        ];
        let mut view = TreeView::explore(
```

with:

```rust
        ];
        let mut view = TreeView::explored(
```

In `src/tree/mod.rs`, replace:

```rust
    fn a_sibling_jump_with_nothing_selected_leaves_the_cursor_alone() {
        let mut view = TreeView::empty(Path::new("/brain"));
```

with:

```rust
    fn a_sibling_jump_with_nothing_selected_leaves_the_cursor_alone() {
        let mut view = TreeView::empty(Path::new("/brain"), create_dark_theme());
```

In `src/tree/mod.rs`, replace:

```rust
        let visible = TreeView::explore(
```

with:

```rust
        let visible = TreeView::explored(
```

In `src/tree/mod.rs`, replace:

```rust
        let shown = TreeView::explore(
```

with:

```rust
        let shown = TreeView::explored(
```

In `src/tree/mod.rs`, replace:

```rust
        });
        let mut view = TreeView::explore(
```

with:

```rust
        });
        let mut view = TreeView::explored(
```

In `src/tree/mod.rs`, replace:

```rust
        // row already had instead of repainting it.
        let mut view = TreeView::explore(
```

with:

```rust
        // row already had instead of repainting it.
        let mut view = TreeView::explored(
```

In `src/tree/mod.rs`, replace:

```rust
            render::tree_row_selected_style(FileKind::Note, false),
```

with:

```rust
            render::tree_row_selected_style(&create_dark_theme(), FileKind::Note, false),
```

In `src/tree/mod.rs`, replace:

```rust
            render::tree_row_selected_style(FileKind::Directory, false),
```

with:

```rust
            render::tree_row_selected_style(&create_dark_theme(), FileKind::Directory, false),
```

In `src/tree/mod.rs`, replace:

```rust
        // highlight has to recognise it the way every other caller does.
        let mut view = TreeView::explore(
```

with:

```rust
        // highlight has to recognise it the way every other caller does.
        let mut view = TreeView::explored(
```

In `src/tree/mod.rs`, replace:

```rust
            render::tree_row_selected_style(FileKind::ParentRow, false)
```

with:

```rust
            render::tree_row_selected_style(&create_dark_theme(), FileKind::ParentRow, false)
```

In `src/tree/mod.rs`, replace:

```rust
        });
        let view = TreeView::explore(
```

with:

```rust
        });
        let view = TreeView::explored(
```

In `src/tree/mod.rs`, replace:

```rust
            render::tree_row_selected_style(FileKind::Note, true),
```

with:

```rust
            render::tree_row_selected_style(&create_dark_theme(), FileKind::Note, true),
```

In `src/tree/mod.rs`, replace:

```rust
        let view = TreeView::empty(Path::new("/brain"));

        assert_eq!(view.selected_row_style().fg, None);
        assert_eq!(view.selected_row_style(), render::selected_row_background());
```

with:

```rust
        let view = TreeView::empty(Path::new("/brain"), create_dark_theme());

        assert_eq!(view.selected_row_style().fg, None);
        assert_eq!(
            view.selected_row_style(),
            render::selected_row_background(&create_dark_theme())
        );
```

In `src/tree/mod.rs`, replace:

```rust
        // same one `selected_path` reads back from.
        let mut view = TreeView::empty(Path::new("/brain"));
```

with:

```rust
        // same one `selected_path` reads back from.
        let mut view = TreeView::empty(Path::new("/brain"), create_dark_theme());
```

In `src/tree/view.rs`, replace:

```rust
    let header = header_text(view.root(), view.brain_root());
    f.render_widget(
        Paragraph::new(render::tree_header_line(&header, view.items().len())),
```

with:

```rust
    let theme = &view.theme;
    let header = header_text(view.root(), view.brain_root());
    f.render_widget(
        Paragraph::new(render::tree_header_line(theme, &header, view.items().len())),
```

In `src/tree/view.rs`, replace:

```rust
        Paragraph::new(render::separator_line(area.width as usize)),
```

with:

```rust
        Paragraph::new(render::separator_line(theme, area.width as usize)),
```

In `src/tree/view.rs`, replace:

```rust
    f.render_widget(Paragraph::new(render::tree_footer_line()), chunks[3]);
```

with:

```rust
    f.render_widget(Paragraph::new(render::tree_footer_line(theme)), chunks[3]);
```

In `src/tree/view.rs`, replace:

```rust
    use super::*;
    use crate::entry::{Bucket, Entry};
```

with:

```rust
    use avandar_tui_kit::widgets::style::{Oklab, Role};

    use super::*;
    use crate::entry::{Bucket, Entry};
    use crate::render::theme::create_dark_theme;
```

In `src/tree/view.rs`, replace:

```rust
        style::Modifier,
```

with:

```rust
        style::{Color, Modifier},
```

In `src/tree/view.rs`, replace:

```rust
        }
    }
```

with:

```rust
        }
    }

    fn color(role: Role) -> Color {
        create_dark_theme()
            .style(role)
            .fg
            .expect("a color of brain's own")
    }

    fn selected_background() -> Color {
        create_dark_theme()
            .style(Role::Selected)
            .bg
            .expect("a band behind the selected row")
    }
```

In `src/tree/view.rs`, replace:

```rust
        let mut view = TreeView::explore(
```

with:

```rust
        let mut view = TreeView::explored(
```

In `src/tree/view.rs`, replace:

```rust
            entry("/brain/projects/atlas/plan.md", false),
        ];
        let mut view = TreeView::empty(Path::new("/brain"));
        view.rebuild(&entries, Path::new("/brain/projects"));
```

with:

```rust
            entry("/brain/projects/atlas/plan.md", false),
        ];
        let mut view = TreeView::empty(Path::new("/brain"), create_dark_theme());
        view.rebuild(&entries, Path::new("/brain/projects"));
```

In `src/tree/view.rs`, replace:

```rust
            entry("/brain/projects/data.json", false),
        ];
        let mut view = TreeView::empty(Path::new("/brain"));
        view.rebuild(&entries, Path::new("/brain/projects"));
```

with:

```rust
            entry("/brain/projects/data.json", false),
        ];
        let mut view = TreeView::empty(Path::new("/brain"), create_dark_theme());
        view.rebuild(&entries, Path::new("/brain/projects"));
```

In `src/tree/view.rs`, replace:

```rust
            render::ACCENT_CYAN,
            "a directory reads as one by its slash and its hue"
        );
        assert_eq!(cell_of(&buffer, 48, 10, "plan.md").fg, render::TEXT_PRIMARY);
        assert_eq!(
            cell_of(&buffer, 48, 10, "data.json").fg,
            render::ACCENT_YELLOW
```

with:

```rust
            color(Role::Accent),
            "a directory reads as one by its slash and its hue"
        );
        assert_eq!(cell_of(&buffer, 48, 10, "plan.md").fg, color(Role::Value));
        assert_eq!(
            cell_of(&buffer, 48, 10, "data.json").fg,
            color(Role::Warning)
```

In `src/tree/view.rs`, replace:

```rust
            render::TEXT_VERY_DIM,
```

with:

```rust
            color(Role::Faint),
```

In `src/tree/view.rs`, replace:

```rust
        let entries = vec![entry("/brain/projects/.config.json", false)];
        let mut view = TreeView::empty(Path::new("/brain"));
```

with:

```rust
        let entries = vec![entry("/brain/projects/.config.json", false)];
        let mut view = TreeView::empty(Path::new("/brain"), create_dark_theme());
```

In `src/tree/view.rs`, replace:

```rust
            render::ACCENT_YELLOW,
```

with:

```rust
            color(Role::Warning),
```

In `src/tree/view.rs`, replace:

```rust
        render::oklab::to_oklab(cell.fg)
```

with:

```rust
        Oklab::from_color(cell.fg)
```

In `src/tree/view.rs`, replace:

```rust
    fn the_selected_row_is_painted_a_brighter_version_of_its_kind_colour() {
        let entries = pairs();
        let mut view = TreeView::empty(Path::new("/brain"));
        view.rebuild(&entries, Path::new("/brain/projects"));
```

with:

```rust
    fn the_selected_row_is_painted_a_brighter_version_of_its_kind_colour() {
        let entries = pairs();
        let mut view = TreeView::empty(Path::new("/brain"), create_dark_theme());
        view.rebuild(&entries, Path::new("/brain/projects"));
```

In `src/tree/view.rs`, replace:

```rust
            render::TEXT_PRIMARY,
```

with:

```rust
            color(Role::Value),
```

In `src/tree/view.rs`, replace:

```rust
            render::tree_row_selected_style(FileKind::Note, false)
```

with:

```rust
            render::tree_row_selected_style(&create_dark_theme(), FileKind::Note, false)
```

In `src/tree/view.rs`, replace:

```rust
        // colour can.
        let entries = pairs();
        let mut view = TreeView::empty(Path::new("/brain"));
        view.rebuild(&entries, Path::new("/brain/projects"));
```

with:

```rust
        // colour can.
        let entries = pairs();
        let mut view = TreeView::empty(Path::new("/brain"), create_dark_theme());
        view.rebuild(&entries, Path::new("/brain/projects"));
```

In `src/tree/view.rs`, replace:

```rust
        assert_eq!(unselected.fg, render::ACCENT_CYAN);
        assert_ne!(
            selected.fg,
            render::ACCENT_CYAN,
```

with:

```rust
        assert_eq!(unselected.fg, color(Role::Accent));
        assert_ne!(
            selected.fg,
            color(Role::Accent),
```

In `src/tree/view.rs`, replace:

```rust
    fn only_the_selected_row_takes_the_selection_background() {
        let entries = pairs();
        let mut view = TreeView::empty(Path::new("/brain"));
        view.rebuild(&entries, Path::new("/brain/projects"));
```

with:

```rust
    fn only_the_selected_row_takes_the_selection_background() {
        let entries = pairs();
        let mut view = TreeView::empty(Path::new("/brain"), create_dark_theme());
        view.rebuild(&entries, Path::new("/brain/projects"));
```

In `src/tree/view.rs`, replace:

```rust
        assert_eq!(cell_of(&buffer, 48, 10, "atlas/").bg, render::SELECTED_BG);
        assert_ne!(cell_of(&buffer, 48, 10, "beacon/").bg, render::SELECTED_BG);
        assert_ne!(cell_of(&buffer, 48, 10, "plan.md").bg, render::SELECTED_BG);
```

with:

```rust
        assert_eq!(cell_of(&buffer, 48, 10, "atlas/").bg, selected_background());
        assert_ne!(
            cell_of(&buffer, 48, 10, "beacon/").bg,
            selected_background()
        );
        assert_ne!(
            cell_of(&buffer, 48, 10, "plan.md").bg,
            selected_background()
        );
```

In `src/picker/view.rs`, replace:

```rust

use ratatui::{
```

with:

```rust

use avandar_tui_kit::widgets::style::Theme;
use ratatui::{
```

In `src/picker/view.rs`, replace:

```rust
pub fn draw_into(f: &mut Frame, app: &mut App, area: Rect) {
```

with:

```rust
pub fn draw_into(f: &mut Frame, theme: &Theme, app: &mut App, area: Rect) {
```

In `src/picker/view.rs`, replace:

```rust
        Paragraph::new(render::header_line(
```

with:

```rust
        Paragraph::new(render::header_line(
            theme,
```

In `src/picker/view.rs`, replace:

```rust
    f.render_widget(Paragraph::new(render::input_line(&app.query)), chunks[1]);
    f.render_widget(
        Paragraph::new(render::separator_line(area.width as usize)),
```

with:

```rust
    f.render_widget(
        Paragraph::new(render::input_line(theme, &app.query)),
        chunks[1],
    );
    f.render_widget(
        Paragraph::new(render::separator_line(theme, area.width as usize)),
```

In `src/picker/view.rs`, replace:

```rust
    draw_list(f, app, chunks[3]);

    f.render_widget(Paragraph::new(render::footer_line()), chunks[4]);
}

fn draw_list(f: &mut Frame, app: &mut App, area: Rect) {
    if app.matches.is_empty() {
        f.render_widget(
            Paragraph::new(render::empty_line(app.query.is_empty())),
```

with:

```rust
    draw_list(f, theme, app, chunks[3]);

    f.render_widget(Paragraph::new(render::footer_line(theme)), chunks[4]);
}

fn draw_list(f: &mut Frame, theme: &Theme, app: &mut App, area: Rect) {
    if app.matches.is_empty() {
        f.render_widget(
            Paragraph::new(render::empty_line(theme, app.query.is_empty())),
```

In `src/picker/view.rs`, replace:

```rust
                render::section_header_line(bucket.label(), *count)
```

with:

```rust
                render::section_header_line(theme, bucket.label(), *count)
```

In `src/picker/view.rs`, replace:

```rust
                render::entry_line(
```

with:

```rust
                render::entry_line(
                    theme,
```

In `src/confirm.rs`, replace:

```rust

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

with:

```rust

use avandar_tui_kit::widgets::style::{Role, Theme};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

In `src/confirm.rs`, replace:

```rust
    style::{Color, Modifier, Style},
```

with:

```rust
    style::Modifier,
```

In `src/confirm.rs`, replace:

```rust
use crate::render;
```

with:

```rust
use crate::render::theme::filled;
```

In `src/confirm.rs`, replace:

```rust
/// The accent color for a modal kind: green for the constructive PDF action,
/// red for the destructive delete.
const fn accent(kind: ConfirmKind) -> Color {
    match kind {
        ConfirmKind::Pdf => render::ACCENT_GREEN,
        ConfirmKind::Delete => render::ACCENT_RED,
```

with:

```rust
/// The role a modal kind is drawn with: success for the constructive PDF
/// action, error for the destructive delete.
const fn role(kind: ConfirmKind) -> Role {
    match kind {
        ConfirmKind::Pdf => Role::Success,
        ConfirmKind::Delete => Role::Error,
```

In `src/confirm.rs`, replace:

```rust
pub fn draw_modal(f: &mut Frame, c: &Confirm, area: Rect) {
    let accent = accent(c.kind);
```

with:

```rust
pub fn draw_modal(f: &mut Frame, theme: &Theme, c: &Confirm, area: Rect) {
    let accent = theme.style(role(c.kind));
```

In `src/confirm.rs`, replace:

```rust
    let title_style = Style::new().fg(accent).add_modifier(Modifier::BOLD);
```

with:

```rust
    let title_style = accent.add_modifier(Modifier::BOLD);
```

In `src/confirm.rs`, replace:

```rust
        .border_style(Style::new().fg(accent))
```

with:

```rust
        .border_style(accent)
```

In `src/confirm.rs`, replace:

```rust
        Paragraph::new(Line::from(Span::styled(
            question,
            Style::new().fg(render::TEXT_PRIMARY),
        ))),
        chunks[0],
    );
    f.render_widget(Paragraph::new(buttons_line(c.yes, accent)), chunks[2]);
```

with:

```rust
        Paragraph::new(Line::from(Span::styled(question, theme.style(Role::Value)))),
        chunks[0],
    );
    f.render_widget(
        Paragraph::new(buttons_line(theme, c.yes, role(c.kind))),
        chunks[2],
    );
```

In `src/confirm.rs`, replace:

```rust
fn buttons_line(yes: bool, accent: Color) -> Line<'static> {
    let selected = Style::new()
        .fg(render::SELECTED_BG)
        .bg(accent)
        .add_modifier(Modifier::BOLD);
    let idle = Style::new().fg(render::TEXT_DIM);
```

with:

```rust
fn buttons_line(theme: &Theme, yes: bool, role: Role) -> Line<'static> {
    let selected = filled(theme, role);
    let idle = theme.style(Role::Muted);
```

In `src/confirm.rs`, replace:

```rust
    use super::*;
```

with:

```rust
    use super::*;
    use crate::render::theme::create_dark_theme;
```

In `src/confirm.rs`, replace:

```rust
        // Yes highlighted → the "Yes" span carries the accent background.
        let line = buttons_line(true, render::ACCENT_GREEN);
```

with:

```rust
        let theme = create_dark_theme();
        let fill = filled(&theme, Role::Success);
        // Yes highlighted → the "Yes" span is filled with the accent.
        let line = buttons_line(&theme, true, Role::Success);
```

In `src/confirm.rs`, replace:

```rust
        assert_eq!(yes.style.bg, Some(render::ACCENT_GREEN));
        // No highlighted → the "No" span does.
        let line = buttons_line(false, render::ACCENT_GREEN);
```

with:

```rust
        assert_eq!(yes.style, fill);
        // No highlighted → the "No" span does.
        let line = buttons_line(&theme, false, Role::Success);
```

In `src/confirm.rs`, replace:

```rust
        assert_eq!(no.style.bg, Some(render::ACCENT_GREEN));
```

with:

```rust
        assert_eq!(no.style, fill);
```

In `src/confirm.rs`, replace:

```rust
        assert_eq!(accent(ConfirmKind::Pdf), render::ACCENT_GREEN);
        assert_eq!(accent(ConfirmKind::Delete), render::ACCENT_RED);
```

with:

```rust
        assert_eq!(role(ConfirmKind::Pdf), Role::Success);
        assert_eq!(role(ConfirmKind::Delete), Role::Error);
```

- [ ] **Step 6: Draw the shell with it**

In `src/tui/draw/mod.rs`, replace:

```rust

use ratatui::{Frame, layout::Rect};
```

with:

```rust

use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::{Frame, layout::Rect};
```

In `src/tui/draw/mod.rs`, replace:

```rust
pub(crate) fn draw(f: &mut Frame, app: &mut App) {
```

with:

```rust
pub(crate) fn draw(f: &mut Frame, app: &mut App) {
    let theme = &app.shell.theme();
```

In `src/tui/draw/mod.rs`, replace:

```rust
        error::draw_error_in_band(f, message, app.overlay.is_none(), band);
```

with:

```rust
        error::draw_error_in_band(f, theme, message, app.overlay.is_none(), band);
```

In `src/tui/draw/mod.rs`, replace:

```rust
            .style(ratatui::style::Style::default().fg(crate::render::TEXT_DIM)),
```

with:

```rust
            .style(theme.style(Role::Muted)),
```

In `src/tui/draw/mod.rs`, replace:

```rust
        render_update_notice_in_band(f, notice, update);
```

with:

```rust
        render_update_notice_in_band(f, theme, notice, update);
```

In `src/tui/draw/mod.rs`, replace:

```rust
            draw_tasks(f, &mut app.tasks, &context, main_area);
```

with:

```rust
            draw_tasks(f, theme, &mut app.tasks, &context, main_area);
```

In `src/tui/draw/mod.rs`, replace:

```rust
        MainView::Logs => draw_logs(f, app.shell.logs_view_mut(), main_area),
```

with:

```rust
        MainView::Logs => draw_logs(f, theme, app.shell.logs_view_mut(), main_area),
```

In `src/tui/draw/mod.rs`, replace:

```rust
        draw_brain(f, &mut context, brain_rect);
```

with:

```rust
        draw_brain(f, theme, &mut context, brain_rect);
```

In `src/tui/draw/mod.rs`, replace:

```rust
        Some(Overlay::CommandPalette(state)) => draw_palette(f, state, area),
        Some(Overlay::TaskTargetPicker(state)) => draw_task_target_picker(f, state, area),
        Some(Overlay::EntryTargetPicker(state)) => draw_entry_target_picker(f, state, area),
        Some(Overlay::BrainInput(state)) => draw_brain_input(f, state, area),
        Some(Overlay::TaskRemoval(state)) => crate::tui::task_removal::draw(f, state, area),
        Some(Overlay::Share(state)) => crate::tui::share::draw(f, state, area),
        Some(Overlay::CaptureNote(state)) => draw_capture_note(f, state, area),
        Some(Overlay::ManualSessionRename(state)) => draw_manual_session_rename(f, state, area),
        Some(Overlay::SessionClosePicker(state)) => draw_session_close_picker(f, state, area),
        Some(Overlay::SessionRenamePicker(state)) => draw_session_rename_picker(f, state, area),
        Some(Overlay::TaskConfirmation(state)) => draw_confirm(f, state, area),
        Some(Overlay::SearchConfirmation(state)) => {
            crate::confirm::draw_modal(f, state, main_area);
        }
        Some(Overlay::LinkPicker(state)) => draw_link_picker(f, state, area),
        Some(Overlay::AssigneeFilter(state)) => draw_assignee_filter(f, state, area),
        Some(Overlay::Help(state)) => draw_help(f, state, area),
        Some(Overlay::SyncLog(state)) => {
            draw_sync_log(f, state, sync_log.unwrap_or_default(), area);
        }
        Some(Overlay::LogPath(state)) => draw_log_path(f, state, area),
        Some(Overlay::LogSearch(state)) => draw_log_search(f, state, area),
        Some(Overlay::SyncConflicts(review)) => crate::tui::sync_conflicts::draw(f, review, area),
```

with:

```rust
        Some(Overlay::CommandPalette(state)) => draw_palette(f, theme, state, area),
        Some(Overlay::TaskTargetPicker(state)) => draw_task_target_picker(f, theme, state, area),
        Some(Overlay::EntryTargetPicker(state)) => draw_entry_target_picker(f, theme, state, area),
        Some(Overlay::BrainInput(state)) => draw_brain_input(f, theme, state, area),
        Some(Overlay::TaskRemoval(state)) => crate::tui::task_removal::draw(f, theme, state, area),
        Some(Overlay::Share(state)) => crate::tui::share::draw(f, theme, state, area),
        Some(Overlay::CaptureNote(state)) => draw_capture_note(f, theme, state, area),
        Some(Overlay::ManualSessionRename(state)) => {
            draw_manual_session_rename(f, theme, state, area);
        }
        Some(Overlay::SessionClosePicker(state)) => {
            draw_session_close_picker(f, theme, state, area);
        }
        Some(Overlay::SessionRenamePicker(state)) => {
            draw_session_rename_picker(f, theme, state, area);
        }
        Some(Overlay::TaskConfirmation(state)) => draw_confirm(f, theme, state, area),
        Some(Overlay::SearchConfirmation(state)) => {
            crate::confirm::draw_modal(f, theme, state, main_area);
        }
        Some(Overlay::LinkPicker(state)) => draw_link_picker(f, theme, state, area),
        Some(Overlay::AssigneeFilter(state)) => draw_assignee_filter(f, theme, state, area),
        Some(Overlay::Help(state)) => draw_help(f, theme, state, area),
        Some(Overlay::SyncLog(state)) => {
            draw_sync_log(f, theme, state, sync_log.unwrap_or_default(), area);
        }
        Some(Overlay::LogPath(state)) => draw_log_path(f, theme, state, area),
        Some(Overlay::LogSearch(state)) => draw_log_search(f, theme, state, area),
        Some(Overlay::SyncConflicts(review)) => {
            crate::tui::sync_conflicts::draw(f, theme, review, area);
        }
```

In `src/tui/draw/mod.rs`, replace:

```rust
    f: &mut Frame,
```

with:

```rust
    f: &mut Frame,
    theme: &Theme,
```

In `src/tui/draw/mod.rs`, replace:

```rust
    let color = if update.migration_pending {
        ratatui::style::Color::LightYellow
    } else {
        crate::render::TEXT_DIM
```

with:

```rust
    let role = if update.migration_pending {
        Role::Warning
    } else {
        Role::Muted
```

In `src/tui/draw/mod.rs`, replace:

```rust
            .style(ratatui::style::Style::default().fg(color)),
```

with:

```rust
            .style(theme.style(role)),
```

In `src/tui/draw/brain_panel.rs`, replace:

```rust
use avandar_tui_kit::pty::{PaneView, PaneViewState};
```

with:

```rust
use avandar_tui_kit::pty::{PaneView, PaneViewState};
use avandar_tui_kit::widgets::style::{Role, Theme};
```

In `src/tui/draw/brain_panel.rs`, replace:

```rust
    style::{Color, Modifier, Style},
```

with:

```rust
    style::{Modifier, Style},
```

In `src/tui/draw/brain_panel.rs`, replace:

```rust
pub(crate) fn draw_brain(f: &mut Frame, context: &mut BrainPanelContext<'_>, area: Rect) {
```

with:

```rust
pub(crate) fn draw_brain(
    f: &mut Frame,
    theme: &Theme,
    context: &mut BrainPanelContext<'_>,
    area: Rect,
) {
```

In `src/tui/draw/brain_panel.rs`, replace:

```rust
    let border_color = if focused {
        Color::Rgb(125, 207, 255) // cyan accent — matches the rest of the palette
    } else {
        Color::Rgb(78, 92, 122) // very dim
    };
```

with:

```rust
    let border = theme.style(if focused { Role::Accent } else { Role::Faint });
```

In `src/tui/draw/brain_panel.rs`, replace:

```rust
        Span::styled(
            title_status,
            Style::default()
                .fg(border_color)
                .add_modifier(Modifier::BOLD),
        ),
```

with:

```rust
        Span::styled(title_status, border.add_modifier(Modifier::BOLD)),
```

In `src/tui/draw/brain_panel.rs`, replace:

```rust
        .border_style(Style::default().fg(border_color))
```

with:

```rust
        .border_style(border)
```

In `src/tui/draw/brain_panel.rs`, replace:

```rust
            Paragraph::new(vec![tab_bar_line(tab_titles, active_index)]),
```

with:

```rust
            Paragraph::new(vec![tab_bar_line(theme, tab_titles, active_index)]),
```

In `src/tui/draw/brain_panel.rs`, replace:

```rust
                Style::default().fg(Color::Rgb(122, 134, 173)),
```

with:

```rust
                theme.style(Role::Muted),
```

In `src/tui/draw/brain_panel.rs`, replace:

```rust
    let key = Style::default()
        .fg(Color::Rgb(192, 202, 245))
        .add_modifier(Modifier::BOLD);
    let dim = Style::default().fg(Color::Rgb(122, 134, 173));
```

with:

```rust
    let key = theme.style(Role::Value).add_modifier(Modifier::BOLD);
    let dim = theme.style(Role::Muted);
```

In `src/tui/draw/brain_panel.rs`, replace:

```rust
            format!(" {alert}"),
            Style::default()
                .fg(Color::Rgb(255, 199, 119))
                .add_modifier(Modifier::BOLD),
```

with:

```rust
            format!(" {alert}"),
            theme.style(Role::Warning).add_modifier(Modifier::BOLD),
```

In `src/tui/draw/brain_panel.rs`, replace:

```rust
            format!(" {agent} unavailable"),
            Style::default()
                .fg(Color::Rgb(255, 199, 119))
                .add_modifier(Modifier::BOLD),
```

with:

```rust
            format!(" {agent} unavailable"),
            theme.style(Role::Warning).add_modifier(Modifier::BOLD),
```

In `src/tui/draw/brain_panel.rs`, replace:

```rust
fn tab_bar_line(titles: &[String], active_index: usize) -> Line<'static> {
    let active_style = Style::default()
        .fg(Color::Rgb(125, 207, 255))
        .add_modifier(Modifier::BOLD);
    let idle_style = Style::default().fg(Color::Rgb(122, 134, 173));
```

with:

```rust
fn tab_bar_line(theme: &Theme, titles: &[String], active_index: usize) -> Line<'static> {
    let active_style = theme.style(Role::Accent).add_modifier(Modifier::BOLD);
    let idle_style = theme.style(Role::Muted);
```

In `src/tui/draw/error.rs`, replace:

```rust
use ratatui::{
```

with:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::{
```

In `src/tui/draw/error.rs`, replace:

```rust
    style::{Modifier, Style},
```

with:

```rust
    style::Modifier,
```

In `src/tui/draw/error.rs`, replace:

```rust
use crate::render::{ACCENT_RED, TEXT_DIM, TEXT_PRIMARY};

pub(crate) fn error_banner_height(message: &str, area: Rect) -> u16 {
    let paragraph = Paragraph::new(message)
        .style(Style::default().fg(ACCENT_RED).add_modifier(Modifier::BOLD))
```

with:

```rust
pub(crate) fn error_banner_height(message: &str, area: Rect) -> u16 {
    let paragraph = Paragraph::new(message)
```

In `src/tui/draw/error.rs`, replace:

```rust
pub(super) fn draw_error_in_band(f: &mut Frame, message: &str, can_dismiss: bool, banner: Rect) {
    let paragraph = Paragraph::new(message)
        .style(Style::default().fg(ACCENT_RED).add_modifier(Modifier::BOLD))
```

with:

```rust
pub(super) fn draw_error_in_band(
    f: &mut Frame,
    theme: &Theme,
    message: &str,
    can_dismiss: bool,
    banner: Rect,
) {
    let paragraph = Paragraph::new(message)
        .style(theme.style(Role::Error).add_modifier(Modifier::BOLD))
```

In `src/tui/draw/error.rs`, replace:

```rust
                Span::styled(
                    "Esc",
                    Style::default()
                        .fg(TEXT_PRIMARY)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(" dismiss error", Style::default().fg(TEXT_DIM)),
```

with:

```rust
                Span::styled("Esc", theme.style(Role::Value).add_modifier(Modifier::BOLD)),
                Span::styled(" dismiss error", theme.style(Role::Muted)),
```

In `src/tui/draw/layout.rs`, replace:

```rust

use ratatui::{
```

with:

```rust

use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::{
```

In `src/tui/draw/layout.rs`, replace:

```rust
    style::{Color, Modifier, Style},
```

with:

```rust
    style::Modifier,
```

In `src/tui/draw/layout.rs`, replace:

```rust

use crate::tui::modal_state::FlashKind;
```

with:

```rust

use crate::render::theme::lifted_color;
use crate::tui::modal_state::FlashKind;
```

In `src/tui/draw/layout.rs`, replace:

```rust
/// Blend an RGB color 80% toward its current value, 20% toward white.
/// Non-RGB colors (named, indexed, reset) pass through unchanged — we
/// don't want to override a deliberately styled crossed-out / dimmed
/// cell with something it can't represent.
pub(crate) fn brighten_color(c: Color) -> Color {
    // Each channel: (orig * 8 + 255 * 2 + 5) / 10 → 80/20 blend with
    // white, rounded. Max value of the dividend is 255*8 + 510 + 5 =
    // 2555, divided by 10 = 255 — fits in u8 cleanly.
    #[allow(clippy::cast_possible_truncation)]
    fn blend(x: u8) -> u8 {
        ((u16::from(x) * 8 + 255 * 2 + 5) / 10) as u8
    }
    match c {
        Color::Rgb(r, g, b) => Color::Rgb(blend(r), blend(g), blend(b)),
        other => other,
    }
}

/// Walk every cell in `band` and brighten its foreground color. Called
/// after the body Paragraph has written its span colors so we operate
/// on the actual final fg per cell.
pub(crate) fn brighten_band_text(f: &mut Frame, band: Rect) {
```

with:

```rust
/// Move the text in `band` away from the background, cell by cell. Called
/// after the body Paragraph has written its span colors, so that every cell
/// keeps the hue it ended up with.
pub(crate) fn brighten_band_text(f: &mut Frame, theme: &Theme, band: Rect) {
```

In `src/tui/draw/layout.rs`, replace:

```rust
                let brighter = brighten_color(cell.fg);
                cell.set_fg(brighter);
```

with:

```rust
                cell.set_fg(lifted_color(theme, cell.fg));
```

In `src/tui/draw/layout.rs`, replace:

```rust
pub(crate) fn flash_line(flash: &FlashKind) -> Line<'static> {
```

with:

```rust
pub(crate) fn flash_line(theme: &Theme, flash: &FlashKind) -> Line<'static> {
```

In `src/tui/draw/layout.rs`, replace:

```rust
                Style::default()
                    .fg(Color::Rgb(158, 206, 106)) // green
                    .add_modifier(Modifier::BOLD),
```

with:

```rust
                theme.style(Role::Success).add_modifier(Modifier::BOLD),
```

In `src/tui/draw/layout.rs`, replace:

```rust
                Style::default()
                    .fg(Color::Rgb(247, 118, 142)) // pink-red
                    .add_modifier(Modifier::BOLD),
```

with:

```rust
                theme.style(Role::Error).add_modifier(Modifier::BOLD),
```

In `src/tui/draw/tasks_panel.rs`, replace:

```rust

use ratatui::{
```

with:

```rust

use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::{
```

In `src/tui/draw/tasks_panel.rs`, replace:

```rust
    style::{Color, Modifier, Style},
```

with:

```rust
    style::Modifier,
```

In `src/tui/draw/tasks_panel.rs`, replace:

```rust
use crate::tasks::render::{compact_footer_line, search_bar_line, search_footer_line};
use crate::tui::SELECTED_BG;
```

with:

```rust
use crate::render::theme::lifted;
use crate::tasks::render::{compact_footer_line, search_bar_line, search_footer_line};
```

In `src/tui/draw/tasks_panel.rs`, replace:

```rust
    f: &mut Frame,
```

with:

```rust
    f: &mut Frame,
    theme: &Theme,
```

In `src/tui/draw/tasks_panel.rs`, replace:

```rust
            tasks_header_lines(
```

with:

```rust
            tasks_header_lines(
                theme,
```

In `src/tui/draw/tasks_panel.rs`, replace:

```rust
            span.style = span.style.fg(Color::Rgb(78, 92, 122));
```

with:

```rust
            span.style = theme.style(Role::Faint);
```

In `src/tui/draw/tasks_panel.rs`, replace:

```rust
    let border_color = if context.split_pane_open && context.focused {
        // A brightened violet so the focused tasks border pops as much as
        // the brain panel's cyan. The muted brand purple (187,154,247) read
        // too dim here, so we lift it rather than reuse ACCENT_PURPLE.
        Color::Rgb(208, 175, 255)
    } else {
        Color::Rgb(78, 92, 122)
    };
    let body_area = chunks[1];
    let block = Block::default()
        .borders(Borders::TOP)
        .border_style(Style::default().fg(border_color));
```

with:

```rust
    let border = if context.split_pane_open && context.focused {
        // Lifted, so the focused tasks border pops as much as the brain
        // panel's.
        lifted(theme, theme.style(Role::Info))
    } else {
        theme.style(Role::Faint)
    };
    let body_area = chunks[1];
    let block = Block::default().borders(Borders::TOP).border_style(border);
```

In `src/tui/draw/tasks_panel.rs`, replace:

```rust
        f.render_widget(
            Block::default().style(Style::default().bg(SELECTED_BG)),
            band,
        );
```

with:

```rust
        f.render_widget(Block::default().style(theme.style(Role::Selected)), band);
```

In `src/tui/draw/tasks_panel.rs`, replace:

```rust
        brighten_band_text(f, band);
```

with:

```rust
        brighten_band_text(f, theme, band);
```

In `src/tui/draw/tasks_panel.rs`, replace:

```rust
    let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
        .style(Style::default().fg(Color::DarkGray));
```

with:

```rust
    let scrollbar =
        Scrollbar::new(ScrollbarOrientation::VerticalRight).style(theme.style(Role::Faint));
```

In `src/tui/draw/tasks_panel.rs`, replace:

```rust
        let bar = search_bar_line(
```

with:

```rust
        let bar = search_bar_line(
            theme,
```

In `src/tui/draw/tasks_panel.rs`, replace:

```rust
    let footer = status_override_line(
```

with:

```rust
    let footer = status_override_line(
        theme,
```

In `src/tui/draw/tasks_panel.rs`, replace:

```rust
            search_footer_line()
        } else {
            compact_footer_line(chunks[3].width, panel.pending_count())
```

with:

```rust
            search_footer_line(theme)
        } else {
            compact_footer_line(theme, chunks[3].width, panel.pending_count())
```

In `src/tui/draw/tasks_panel.rs`, replace:

```rust
pub(crate) fn tasks_header_lines<'a>(
```

with:

```rust
pub(crate) fn tasks_header_lines<'a>(
    theme: &Theme,
```

In `src/tui/draw/tasks_panel.rs`, replace:

```rust
        header.push(assignee_filter_line(name, user_id.as_str()));
```

with:

```rust
        header.push(assignee_filter_line(theme, name, user_id.as_str()));
```

In `src/tui/draw/tasks_panel.rs`, replace:

```rust
pub(crate) fn assignee_filter_line(name: &str, user_id: &str) -> Line<'static> {
```

with:

```rust
pub(crate) fn assignee_filter_line(theme: &Theme, name: &str, user_id: &str) -> Line<'static> {
```

In `src/tui/draw/tasks_panel.rs`, replace:

```rust
            Style::default()
                .fg(Color::Rgb(125, 207, 255))
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("{name} ({user_id})"),
            Style::default().fg(Color::Rgb(192, 202, 245)),
        ),
```

with:

```rust
            theme.style(Role::Accent).add_modifier(Modifier::BOLD),
        ),
        Span::styled(format!("{name} ({user_id})"), theme.style(Role::Value)),
```

In `src/tui/draw_assignee.rs`, replace:

```rust

use ratatui::{
```

with:

```rust

use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::{
```

In `src/tui/draw_assignee.rs`, replace:

```rust
    style::{Color, Modifier, Style},
```

with:

```rust
    style::Modifier,
```

In `src/tui/draw_assignee.rs`, replace:

```rust
pub(crate) fn draw_assignee_filter(f: &mut Frame, state: &AssigneeFilterState, area: Rect) {
```

with:

```rust
pub(crate) fn draw_assignee_filter(
    f: &mut Frame,
    theme: &Theme,
    state: &AssigneeFilterState,
    area: Rect,
) {
```

In `src/tui/draw_assignee.rs`, replace:

```rust
    let accent = Color::Rgb(125, 207, 255);
```

with:

```rust
    let accent = theme.style(Role::Accent);
```

In `src/tui/draw_assignee.rs`, replace:

```rust
        .border_style(Style::default().fg(accent))
        .title(Line::from(vec![
            Span::raw(" "),
            Span::styled(
                "Filter by assignee",
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            ),
```

with:

```rust
        .border_style(accent)
        .title(Line::from(vec![
            Span::raw(" "),
            Span::styled("Filter by assignee", accent.add_modifier(Modifier::BOLD)),
```

In `src/tui/draw_assignee.rs`, replace:

```rust
            Style::default().fg(Color::Rgb(78, 92, 122)),
```

with:

```rust
            theme.style(Role::Faint),
```

In `src/tui/draw_assignee.rs`, replace:

```rust
    let active = Style::default()
        .fg(Color::Rgb(255, 199, 119))
        .add_modifier(Modifier::BOLD);
    let inactive = Style::default().fg(Color::Rgb(192, 202, 245));
```

with:

```rust
    let active = theme.style(Role::Warning).add_modifier(Modifier::BOLD);
    let inactive = theme.style(Role::Value);
```

In `src/tui/draw_assignee.rs`, replace:

```rust
    let dim = Style::default().fg(Color::Rgb(122, 134, 173));
    let key = Style::default()
        .fg(Color::Rgb(192, 202, 245))
        .add_modifier(Modifier::BOLD);
```

with:

```rust
    let dim = theme.style(Role::Muted);
    let key = theme.style(Role::Value).add_modifier(Modifier::BOLD);
```

In `src/tui/draw_help.rs`, replace:

```rust

use ratatui::{
```

with:

```rust

use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::{
```

In `src/tui/draw_help.rs`, replace:

```rust
    style::{Color, Modifier, Style},
```

with:

```rust
    style::Modifier,
```

In `src/tui/draw_help.rs`, replace:

```rust
const ACCENT: Color = Color::Rgb(187, 154, 247);
const KEY: Color = Color::Rgb(255, 199, 119);
const HEADING: Color = Color::Rgb(125, 207, 255);
const TEXT: Color = Color::Rgb(192, 202, 245);
const DIM: Color = Color::Rgb(122, 134, 173);

/// Build the full body of help lines, grouped by [`Group::ORDER`]. The key
/// column is left-padded to a fixed width so the descriptions align.
pub(crate) fn help_lines() -> Vec<Line<'static>> {
```

with:

```rust
/// Build the full body of help lines, grouped by [`Group::ORDER`]. The key
/// column is left-padded to a fixed width so the descriptions align.
pub(crate) fn help_lines(theme: &Theme) -> Vec<Line<'static>> {
```

In `src/tui/draw_help.rs`, replace:

```rust
            Style::default().fg(HEADING).add_modifier(Modifier::BOLD),
```

with:

```rust
            theme.style(Role::Accent).add_modifier(Modifier::BOLD),
```

In `src/tui/draw_help.rs`, replace:

```rust
                    Style::default().fg(KEY).add_modifier(Modifier::BOLD),
                ),
                Span::styled("  ", Style::default().fg(DIM)),
                Span::styled(s.desc, Style::default().fg(TEXT)),
```

with:

```rust
                    theme.style(Role::Warning).add_modifier(Modifier::BOLD),
                ),
                Span::styled("  ", theme.style(Role::Muted)),
                Span::styled(s.desc, theme.style(Role::Value)),
```

In `src/tui/draw_help.rs`, replace:

```rust
pub(crate) fn draw_help(f: &mut Frame, state: &HelpState, area: Rect) {
    let lines = help_lines();
```

with:

```rust
pub(crate) fn draw_help(f: &mut Frame, theme: &Theme, state: &HelpState, area: Rect) {
    let lines = help_lines(theme);
```

In `src/tui/draw_help.rs`, replace:

```rust
        .border_style(Style::default().fg(ACCENT))
        .title(Line::from(vec![
            Span::raw(" "),
            Span::styled(
                "Keyboard shortcuts",
                Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
            ),
```

with:

```rust
        .border_style(theme.style(Role::Info))
        .title(Line::from(vec![
            Span::raw(" "),
            Span::styled("Keyboard shortcuts", theme.style(Role::Heading)),
```

In `src/tui/draw_help.rs`, replace:

```rust
    let key = Style::default().fg(TEXT).add_modifier(Modifier::BOLD);
    let dim = Style::default().fg(DIM);
```

with:

```rust
    let key = theme.style(Role::Value).add_modifier(Modifier::BOLD);
    let dim = theme.style(Role::Muted);
```

In `src/tui/draw_help.rs`, replace:

```rust
    use super::*;
```

with:

```rust
    use super::*;
    use crate::render::theme::create_theme;
```

In `src/tui/draw_help.rs`, replace:

```rust
        let lines = help_lines();
```

with:

```rust
        let lines = help_lines(&create_theme(None, false));
```

In `src/tui/draw_palette.rs`, replace:

```rust

use ratatui::{
```

with:

```rust

use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::{
```

In `src/tui/draw_palette.rs`, replace:

```rust
    style::{Color, Modifier, Style},
```

with:

```rust
    style::Modifier,
```

In `src/tui/draw_palette.rs`, delete:

```rust

const ACCENT: Color = Color::Rgb(187, 154, 247);
const TEXT: Color = Color::Rgb(192, 202, 245);
const DIM: Color = Color::Rgb(122, 134, 173);
const SEPARATOR: Color = Color::Rgb(78, 92, 122);
const ACTIVE: Color = Color::Rgb(255, 199, 119);
```

In `src/tui/draw_palette.rs`, replace:

```rust
pub(crate) fn draw_palette(f: &mut Frame, state: &CommandPaletteState, area: Rect) {
```

with:

```rust
pub(crate) fn draw_palette(f: &mut Frame, theme: &Theme, state: &CommandPaletteState, area: Rect) {
```

In `src/tui/draw_palette.rs`, replace:

```rust
        .flatten();
    draw_palette_view(
        f,
        &PaletteView {
            title: state.title(),
```

with:

```rust
        .flatten();
    draw_palette_view(
        f,
        theme,
        &PaletteView {
            title: state.title(),
```

In `src/tui/draw_palette.rs`, replace:

```rust
pub(crate) fn draw_task_target_picker(f: &mut Frame, state: &TaskTargetPicker, area: Rect) {
```

with:

```rust
pub(crate) fn draw_task_target_picker(
    f: &mut Frame,
    theme: &Theme,
    state: &TaskTargetPicker,
    area: Rect,
) {
```

In `src/tui/draw_palette.rs`, replace:

```rust
    let entries = state.numbered_entries();
    draw_palette_view(
        f,
        &PaletteView {
            title: state.title(),
```

with:

```rust
    let entries = state.numbered_entries();
    draw_palette_view(
        f,
        theme,
        &PaletteView {
            title: state.title(),
```

In `src/tui/draw_palette.rs`, replace:

```rust
pub(crate) fn draw_entry_target_picker(f: &mut Frame, state: &mut EntryTargetPicker, area: Rect) {
```

with:

```rust
pub(crate) fn draw_entry_target_picker(
    f: &mut Frame,
    theme: &Theme,
    state: &mut EntryTargetPicker,
    area: Rect,
) {
```

In `src/tui/draw_palette.rs`, replace:

```rust
    let block = bordered(state.title());
    let inner = block.inner(modal);
    f.render_widget(block, modal);
    crate::picker::draw_into(f, state.picker_mut(), inner);
}

pub(crate) fn draw_palette_view(f: &mut Frame, view: &PaletteView, area: Rect) {
```

with:

```rust
    let block = bordered(theme, state.title());
    let inner = block.inner(modal);
    f.render_widget(block, modal);
    crate::picker::draw_into(f, theme, state.picker_mut(), inner);
}

pub(crate) fn draw_palette_view(f: &mut Frame, theme: &Theme, view: &PaletteView, area: Rect) {
```

In `src/tui/draw_palette.rs`, replace:

```rust
    let block = bordered(view.title);
```

with:

```rust
    let block = bordered(theme, view.title);
```

In `src/tui/draw_palette.rs`, replace:

```rust
                    Style::default().fg(DIM),
```

with:

```rust
                    theme.style(Role::Muted),
```

In `src/tui/draw_palette.rs`, replace:

```rust
    draw_filter(f, view.query, chunks[index]);
```

with:

```rust
    draw_filter(f, theme, view.query, chunks[index]);
```

In `src/tui/draw_palette.rs`, replace:

```rust
            Style::default().fg(SEPARATOR),
```

with:

```rust
            theme.style(Role::Faint),
```

In `src/tui/draw_palette.rs`, replace:

```rust
    render_palette_list(f, view.entries, view.selected, list);
```

with:

```rust
    render_palette_list(f, theme, view.entries, view.selected, list);
```

In `src/tui/draw_palette.rs`, replace:

```rust
        Paragraph::new(palette_footer(position.as_deref())),
```

with:

```rust
        Paragraph::new(palette_footer(theme, position.as_deref())),
```

In `src/tui/draw_palette.rs`, replace:

```rust
fn bordered(title: &str) -> Block<'static> {
```

with:

```rust
fn bordered(theme: &Theme, title: &str) -> Block<'static> {
```

In `src/tui/draw_palette.rs`, replace:

```rust
        .border_style(Style::default().fg(ACCENT))
        .title(Line::from(vec![
            Span::raw(" "),
            Span::styled(
                title.to_owned(),
                Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
            ),
```

with:

```rust
        .border_style(theme.style(Role::Info))
        .title(Line::from(vec![
            Span::raw(" "),
            Span::styled(title.to_owned(), theme.style(Role::Heading)),
```

In `src/tui/draw_palette.rs`, replace:

```rust
fn draw_filter(f: &mut Frame, query: &str, area: Rect) {
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                " > ",
                Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
            ),
            Span::styled(query.to_owned(), Style::default().fg(TEXT)),
```

with:

```rust
fn draw_filter(f: &mut Frame, theme: &Theme, query: &str, area: Rect) {
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(" > ", theme.style(Role::Heading)),
            Span::styled(query.to_owned(), theme.style(Role::Value)),
```

In `src/tui/draw_palette.rs`, replace:

```rust
pub(crate) fn palette_footer(position: Option<&str>) -> Line<'static> {
    let key_style = Style::default().fg(TEXT).add_modifier(Modifier::BOLD);
    let dim = Style::default().fg(DIM);
```

with:

```rust
pub(crate) fn palette_footer(theme: &Theme, position: Option<&str>) -> Line<'static> {
    let key_style = theme.style(Role::Value).add_modifier(Modifier::BOLD);
    let dim = theme.style(Role::Muted);
```

In `src/tui/draw_palette.rs`, replace:

```rust
    f: &mut Frame,
    entries: &[(String, Option<&'static str>)],
```

with:

```rust
    f: &mut Frame,
    theme: &Theme,
    entries: &[(String, Option<&'static str>)],
```

In `src/tui/draw_palette.rs`, replace:

```rust
                Style::default().fg(DIM),
```

with:

```rust
                theme.style(Role::Muted),
```

In `src/tui/draw_palette.rs`, replace:

```rust
    let active = Style::default().fg(ACTIVE).add_modifier(Modifier::BOLD);
    let inactive = Style::default().fg(TEXT);
    // The shortcut hint stays dim regardless of selection — it's metadata,
    // not part of the focused-row emphasis.
    let hint = Style::default().fg(DIM);
```

with:

```rust
    let active = theme.style(Role::Warning).add_modifier(Modifier::BOLD);
    let inactive = theme.style(Role::Value);
    // The shortcut hint stays dim regardless of selection — it's metadata,
    // not part of the focused-row emphasis.
    let hint = theme.style(Role::Muted);
```

In `src/tui/draw_palette.rs`, replace:

```rust
    use super::*;
```

with:

```rust
    use super::*;
    use crate::render::theme::create_theme;
```

In `src/tui/draw_palette.rs`, replace:

```rust
        let rendered: String = palette_footer(Some("999/999"))
```

with:

```rust
        let rendered: String = palette_footer(&create_theme(None, false), Some("999/999"))
```

In `src/tui/draw_sync_log.rs`, replace:

```rust
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
```

with:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::Frame;
use ratatui::layout::Rect;
```

In `src/tui/draw_sync_log.rs`, delete:

```rust

/// Matches the help modal's accent and dim tones.
const ACCENT: ratatui::style::Color = ratatui::style::Color::Rgb(187, 154, 247);
const DIM: ratatui::style::Color = ratatui::style::Color::Rgb(122, 134, 173);
```

In `src/tui/draw_sync_log.rs`, replace:

```rust
pub(crate) fn draw_sync_log(f: &mut Frame, state: &SyncLogState, body: Vec<String>, area: Rect) {
```

with:

```rust
pub(crate) fn draw_sync_log(
    f: &mut Frame,
    theme: &Theme,
    state: &SyncLogState,
    body: Vec<String>,
    area: Rect,
) {
```

In `src/tui/draw_sync_log.rs`, replace:

```rust
        .border_style(Style::default().fg(ACCENT))
        .title(Line::from(vec![
            Span::raw(" "),
            Span::styled(
                "Sync status",
                Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
            ),
```

with:

```rust
        .border_style(theme.style(Role::Info))
        .title(Line::from(vec![
            Span::raw(" "),
            Span::styled("Sync status", theme.style(Role::Heading)),
```

In `src/tui/draw_sync_log.rs`, replace:

```rust
            Style::default().fg(DIM),
```

with:

```rust
            theme.style(Role::Muted),
```

In `src/tui/logs_view.rs`, replace:

```rust

use ratatui::{
```

with:

```rust

use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::{
```

In `src/tui/logs_view.rs`, delete:

```rust
    style::{Color, Style},
```

In `src/tui/logs_view.rs`, replace:

```rust
pub(crate) fn draw_logs(f: &mut Frame, logs: Option<&mut LogsView>, area: Rect) {
```

with:

```rust
pub(crate) fn draw_logs(f: &mut Frame, theme: &Theme, logs: Option<&mut LogsView>, area: Rect) {
```

In `src/tui/logs_view.rs`, replace:

```rust
        .border_style(Style::default().fg(Color::Rgb(78, 92, 122)))
```

with:

```rust
        .border_style(theme.style(Role::Faint))
```

In `src/tui/logs_view.rs`, replace:

```rust
            .draw(|frame| super::draw_logs(frame, Some(&mut logs), frame.area()))
```

with:

```rust
            .draw(|frame| {
                super::draw_logs(
                    frame,
                    &crate::render::theme::create_dark_theme(),
                    Some(&mut logs),
                    frame.area(),
                );
            })
```

In `src/tui/modal_state.rs`, replace:

```rust
use ratatui::style::Color;
```

with:

```rust
use avandar_tui_kit::widgets::style::Role;
```

In `src/tui/modal_state.rs`, replace:

```rust
    /// Accent color for the modal chrome.
    pub(crate) const fn accent(self) -> Color {
        match self {
            // Green — the same accent used for success flashes.
            Self::Success => Color::Rgb(158, 206, 106),
            // Pink-red — destructive.
            Self::Danger => Color::Rgb(247, 118, 142),
```

with:

```rust
    /// The role the modal's frame, title and chosen button are drawn with.
    pub(crate) const fn role(self) -> Role {
        match self {
            Self::Success => Role::Success,
            Self::Danger => Role::Error,
```

In `src/tui/status_warning.rs`, replace:

```rust
use ratatui::{
    style::{Color, Modifier, Style},
```

with:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::{
    style::Modifier,
```

In `src/tui/status_warning.rs`, replace:

```rust
pub(crate) fn persistent_warning_line(message: &str) -> Line<'static> {
```

with:

```rust
pub(crate) fn persistent_warning_line(theme: &Theme, message: &str) -> Line<'static> {
```

In `src/tui/status_warning.rs`, replace:

```rust
            Style::default()
                .fg(Color::Rgb(255, 199, 119))
                .add_modifier(Modifier::BOLD),
```

with:

```rust
            theme.style(Role::Warning).add_modifier(Modifier::BOLD),
```

In `src/tui/status_warning.rs`, replace:

```rust
pub(crate) fn sync_status_line(message: &str) -> Line<'static> {
```

with:

```rust
pub(crate) fn sync_status_line(theme: &Theme, message: &str) -> Line<'static> {
```

In `src/tui/status_warning.rs`, replace:

```rust
            Style::default()
                .fg(Color::Rgb(130, 218, 255))
                .add_modifier(Modifier::BOLD),
```

with:

```rust
            theme.style(Role::Accent).add_modifier(Modifier::BOLD),
```

In `src/tui/status_warning.rs`, replace:

```rust
pub(crate) fn status_override_line(
```

with:

```rust
pub(crate) fn status_override_line(
    theme: &Theme,
```

In `src/tui/status_warning.rs`, replace:

```rust
        .map(flash_line)
        .or_else(|| sync_status.map(sync_status_line))
        .or_else(|| persistent_warning.map(persistent_warning_line))
```

with:

```rust
        .map(|flash| flash_line(theme, flash))
        .or_else(|| sync_status.map(|message| sync_status_line(theme, message)))
        .or_else(|| persistent_warning.map(|message| persistent_warning_line(theme, message)))
```

In `src/tui/status_warning.rs`, replace:

```rust
    use ratatui::style::Color;
```

with:

```rust
    use avandar_tui_kit::widgets::style::Role;
```

In `src/tui/status_warning.rs`, replace:

```rust
    use crate::config::Config;
```

with:

```rust
    use crate::config::Config;
    use crate::render::theme::create_dark_theme;
```

In `src/tui/status_warning.rs`, replace:

```rust
        let line = persistent_warning_line("phone warning");

        assert_eq!(line.to_string(), " phone warning");
        assert_eq!(line.spans[1].style.fg, Some(Color::Rgb(255, 199, 119)));
```

with:

```rust
        let line = persistent_warning_line(&create_dark_theme(), "phone warning");

        assert_eq!(line.to_string(), " phone warning");
        assert_eq!(
            line.spans[1].style.fg,
            create_dark_theme().style(Role::Warning).fg
        );
```

In `src/tui/status_warning.rs`, replace:

```rust
            status_override_line(Some(&flash), None, Some("phone warning"))
                .unwrap()
                .to_string(),
```

with:

```rust
            status_override_line(
                &create_dark_theme(),
                Some(&flash),
                None,
                Some("phone warning")
            )
            .unwrap()
            .to_string(),
```

In `src/tui/status_warning.rs`, replace:

```rust
            status_override_line(None, None, Some("phone warning"))
```

with:

```rust
            status_override_line(&create_dark_theme(), None, None, Some("phone warning"))
```

In `src/tui/status_warning.rs`, replace:

```rust
            status_override_line(None, Some("syncing brain (pull)…"), Some("phone warning"))
                .unwrap()
                .to_string(),
```

with:

```rust
            status_override_line(
                &create_dark_theme(),
                None,
                Some("syncing brain (pull)…"),
                Some("phone warning")
            )
            .unwrap()
            .to_string(),
```

In `src/tui/share/draw.rs`, replace:

```rust
use crate::render::{ACCENT_CYAN, ACCENT_RED, TEXT_DIM, TEXT_PRIMARY};
use crate::tui::draw::layout::centered_rect;
```

with:

```rust
use crate::tui::draw::layout::centered_rect;
use avandar_tui_kit::widgets::style::{Role, Theme};
```

In `src/tui/share/draw.rs`, delete:

```rust
    style::Style,
```

In `src/tui/share/draw.rs`, replace:

```rust
pub(crate) fn draw(frame: &mut Frame, state: &ShareState, area: Rect) {
    let modal = centered_rect(94.min(area.width), 18.min(area.height), area);
    frame.render_widget(Clear, modal);
    let accent = Style::default().fg(ACCENT_CYAN);
```

with:

```rust
pub(crate) fn draw(frame: &mut Frame, theme: &Theme, state: &ShareState, area: Rect) {
    let modal = centered_rect(94.min(area.width), 18.min(area.height), area);
    frame.render_widget(Clear, modal);
    let accent = theme.style(Role::Accent);
```

In `src/tui/share/draw.rs`, replace:

```rust
                input(state),
                dim("Relative paths start at the current working directory."),
```

with:

```rust
                input(theme, state),
                dim(
                    theme,
                    "Relative paths start at the current working directory.",
                ),
```

In `src/tui/share/draw.rs`, replace:

```rust
                input(state),
                dim("Blank defaults to 7 days. Examples: 1h, 12 hours, 3 days."),
                dim("Backblaze allows 1 second through 7 days."),
                dim("Directories become a ZIP inside the selected directory."),
```

with:

```rust
                input(theme, state),
                dim(
                    theme,
                    "Blank defaults to 7 days. Examples: 1h, 12 hours, 3 days.",
                ),
                dim(theme, "Backblaze allows 1 second through 7 days."),
                dim(
                    theme,
                    "Directories become a ZIP inside the selected directory.",
                ),
```

In `src/tui/share/draw.rs`, replace:

```rust
                dim("The link will be copied when ready."),
```

with:

```rust
                dim(theme, "The link will be copied when ready."),
```

In `src/tui/share/draw.rs`, replace:

```rust
                dim("Anyone with this link can download until it expires."),
```

with:

```rust
                dim(
                    theme,
                    "Anyone with this link can download until it expires.",
                ),
```

In `src/tui/share/draw.rs`, replace:

```rust
            .style(Style::default().fg(TEXT_PRIMARY))
```

with:

```rust
            .style(theme.style(Role::Value))
```

In `src/tui/share/draw.rs`, replace:

```rust
                .style(Style::default().fg(ACCENT_RED))
```

with:

```rust
                .style(theme.style(Role::Error))
```

In `src/tui/share/draw.rs`, replace:

```rust
        Paragraph::new(footer).style(Style::default().fg(TEXT_DIM)),
```

with:

```rust
        Paragraph::new(footer).style(theme.style(Role::Muted)),
```

In `src/tui/share/draw.rs`, replace:

```rust
fn dim(text: &str) -> Line<'_> {
    Line::styled(text, Style::default().fg(TEXT_DIM))
}
fn input(state: &ShareState) -> Line<'_> {
    Line::from(vec![
        Span::styled("> ", Style::default().fg(ACCENT_CYAN)),
        Span::raw(&state.buffer),
        Span::styled("▏", Style::default().fg(ACCENT_CYAN)),
```

with:

```rust
fn dim<'a>(theme: &Theme, text: &'a str) -> Line<'a> {
    Line::styled(text, theme.style(Role::Muted))
}
fn input<'a>(theme: &Theme, state: &'a ShareState) -> Line<'a> {
    Line::from(vec![
        Span::styled("> ", theme.style(Role::Accent)),
        Span::raw(&state.buffer),
        Span::styled("▏", theme.style(Role::Accent)),
```

In `src/tui/sync_conflicts/draw.rs`, replace:

```rust
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
```

with:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Modifier;
```

In `src/tui/sync_conflicts/draw.rs`, replace:

```rust
const ACCENT: ratatui::style::Color = ratatui::style::Color::Rgb(187, 154, 247);
const DIM: ratatui::style::Color = ratatui::style::Color::Rgb(122, 134, 173);
const SELECTED_BG: ratatui::style::Color = ratatui::style::Color::Rgb(50, 56, 78);

pub(crate) fn draw(f: &mut Frame, review: &ConflictReview, area: Rect) {
```

with:

```rust
pub(crate) fn draw(f: &mut Frame, theme: &Theme, review: &ConflictReview, area: Rect) {
```

In `src/tui/sync_conflicts/draw.rs`, replace:

```rust
        .border_style(Style::default().fg(ACCENT))
        .title(Line::from(vec![
            Span::raw(" "),
            Span::styled(
                "Sync conflicts",
                Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
            ),
```

with:

```rust
        .border_style(theme.style(Role::Info))
        .title(Line::from(vec![
            Span::raw(" "),
            Span::styled("Sync conflicts", theme.style(Role::Heading)),
```

In `src/tui/sync_conflicts/draw.rs`, replace:

```rust
            Style::default().fg(DIM),
```

with:

```rust
            theme.style(Role::Muted),
```

In `src/tui/sync_conflicts/draw.rs`, replace:

```rust
                    Style::default()
                        .bg(SELECTED_BG)
                        .add_modifier(Modifier::BOLD),
```

with:

```rust
                    theme.style(Role::Selected).add_modifier(Modifier::BOLD),
```

In `src/tui/task_removal/render.rs`, replace:

```rust
use crate::render::{SELECTED_BG, TEXT_DIM, TEXT_PRIMARY};
```

with:

```rust
use crate::render::theme::filled;
use avandar_tui_kit::widgets::style::{Role, Theme};
```

In `src/tui/task_removal/render.rs`, replace:

```rust
    style::{Modifier, Style},
```

with:

```rust
    style::Modifier,
```

In `src/tui/task_removal/render.rs`, replace:

```rust
pub(crate) fn draw(frame: &mut Frame, state: &mut RemovalState, area: Rect) {
```

with:

```rust
pub(crate) fn draw(frame: &mut Frame, theme: &Theme, state: &mut RemovalState, area: Rect) {
```

In `src/tui/task_removal/render.rs`, replace:

```rust
    let accent = crate::tui::modal_state::ConfirmIntent::Danger.accent();
```

with:

```rust
    let role = crate::tui::modal_state::ConfirmIntent::Danger.role();
    let accent = theme.style(role);
```

In `src/tui/task_removal/render.rs`, replace:

```rust
        .border_style(Style::default().fg(accent))
        .title(Line::styled(
            " Delete task ",
            Style::default().fg(accent).add_modifier(Modifier::BOLD),
```

with:

```rust
        .border_style(accent)
        .title(Line::styled(
            " Delete task ",
            accent.add_modifier(Modifier::BOLD),
```

In `src/tui/task_removal/render.rs`, replace:

```rust
            .style(Style::default().fg(TEXT_PRIMARY))
```

with:

```rust
            .style(theme.style(Role::Value))
```

In `src/tui/task_removal/render.rs`, replace:

```rust
            .style(Style::default().fg(TEXT_DIM))
            .highlight_style(
                Style::default()
                    .fg(SELECTED_BG)
                    .bg(accent)
                    .add_modifier(Modifier::BOLD),
            )
```

with:

```rust
            .style(theme.style(Role::Muted))
            .highlight_style(filled(theme, role))
```

In `src/tui/task_removal/render.rs`, replace:

```rust
        Paragraph::new(footer).style(Style::default().fg(TEXT_DIM)),
```

with:

```rust
        Paragraph::new(footer).style(theme.style(Role::Muted)),
```

- [ ] **Step 7: Draw the modals and the log browser with it**

In `src/tui/draw_modals.rs`, replace:

```rust

use ratatui::{
```

with:

```rust

use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::{
```

In `src/tui/draw_modals.rs`, replace:

```rust
    style::{Color, Modifier, Style},
```

with:

```rust
    style::Modifier,
```

In `src/tui/draw_modals.rs`, replace:

```rust

use crate::tui::draw::layout::centered_rect;
```

with:

```rust

use crate::render::theme::filled;
use crate::tui::draw::layout::centered_rect;
```

In `src/tui/draw_modals.rs`, replace:

```rust
pub(crate) fn draw_confirm(f: &mut Frame, state: &ConfirmState, area: Rect) {
```

with:

```rust
pub(crate) fn draw_confirm(f: &mut Frame, theme: &Theme, state: &ConfirmState, area: Rect) {
```

In `src/tui/draw_modals.rs`, replace:

```rust
    // Accent follows the confirmation's intent: green for constructive
    // actions (mark-complete, generate agenda, triage), red for destructive
    // ones (remove). Distinct from the cyan brain-input and purple palette.
    let accent = state.intent.accent();
```

with:

```rust
    // The frame follows the confirmation's intent: success for constructive
    // actions (mark-complete, generate agenda, triage), error for destructive
    // ones (remove).
    let role = state.intent.role();
    let accent = theme.style(role);
```

In `src/tui/draw_modals.rs`, replace:

```rust
        .border_style(Style::default().fg(accent))
        .title(Line::from(vec![
            Span::raw(" "),
            Span::styled(
                state.title.clone(),
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            ),
```

with:

```rust
        .border_style(accent)
        .title(Line::from(vec![
            Span::raw(" "),
            Span::styled(state.title.clone(), accent.add_modifier(Modifier::BOLD)),
```

In `src/tui/draw_modals.rs`, replace:

```rust
        Style::default().fg(Color::Rgb(192, 202, 245)),
```

with:

```rust
        theme.style(Role::Value),
```

In `src/tui/draw_modals.rs`, replace:

```rust
        Style::default().fg(Color::Rgb(122, 134, 173)),
```

with:

```rust
        theme.style(Role::Muted),
```

In `src/tui/draw_modals.rs`, replace:

```rust
            Style::default()
                .fg(Color::Rgb(36, 40, 59))
                .bg(accent)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::Rgb(122, 134, 173))
```

with:

```rust
            filled(theme, role)
        } else {
            theme.style(Role::Muted)
```

In `src/tui/draw_modals.rs`, replace:

```rust

    let key_style = Style::default()
        .fg(Color::Rgb(192, 202, 245))
        .add_modifier(Modifier::BOLD);
    let dim = Style::default().fg(Color::Rgb(122, 134, 173));
    let mut footer_spans = vec![
```

with:

```rust

    let key_style = theme.style(Role::Value).add_modifier(Modifier::BOLD);
    let dim = theme.style(Role::Muted);
    let mut footer_spans = vec![
```

In `src/tui/draw_modals.rs`, replace:

```rust
pub(crate) fn draw_link_picker(f: &mut Frame, state: &LinkPickerState, area: Rect) {
```

with:

```rust
pub(crate) fn draw_link_picker(f: &mut Frame, theme: &Theme, state: &LinkPickerState, area: Rect) {
```

In `src/tui/draw_modals.rs`, replace:

```rust
    // Cyan accent — opening a link is a benign navigation action, distinct
    // from the destructive pink confirm and the purple command palette.
    let accent = Color::Rgb(125, 207, 255);
```

with:

```rust
    let accent = theme.style(Role::Accent);
```

In `src/tui/draw_modals.rs`, replace:

```rust
        .border_style(Style::default().fg(accent))
        .title(Line::from(vec![
            Span::raw(" "),
            Span::styled(
                state.title(),
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            ),
```

with:

```rust
        .border_style(accent)
        .title(Line::from(vec![
            Span::raw(" "),
            Span::styled(state.title(), accent.add_modifier(Modifier::BOLD)),
```

In `src/tui/draw_modals.rs`, replace:

```rust
            Span::styled(
                "Which link do you want to open?",
                Style::default().fg(Color::Rgb(192, 202, 245)),
            ),
```

with:

```rust
            Span::styled("Which link do you want to open?", theme.style(Role::Value)),
```

In `src/tui/draw_modals.rs`, replace:

```rust
            Style::default().fg(Color::Rgb(78, 92, 122)),
```

with:

```rust
            theme.style(Role::Faint),
```

In `src/tui/draw_modals.rs`, replace:

```rust
    let active = Style::default()
        .fg(Color::Rgb(255, 199, 119))
        .add_modifier(Modifier::BOLD);
    let inactive = Style::default().fg(Color::Rgb(192, 202, 245));
    let dim = Style::default().fg(Color::Rgb(122, 134, 173));
```

with:

```rust
    let active = theme.style(Role::Warning).add_modifier(Modifier::BOLD);
    let inactive = theme.style(Role::Value);
    let dim = theme.style(Role::Muted);
```

In `src/tui/draw_modals.rs`, replace:

```rust

    let key_style = Style::default()
        .fg(Color::Rgb(192, 202, 245))
        .add_modifier(Modifier::BOLD);
    let footer = Paragraph::new(Line::from(vec![
```

with:

```rust

    let key_style = theme.style(Role::Value).add_modifier(Modifier::BOLD);
    let footer = Paragraph::new(Line::from(vec![
```

In `src/tui/draw_modals.rs`, replace:

```rust
pub(crate) fn draw_brain_input(f: &mut Frame, state: &BrainInputState, area: Rect) {
    let accent = Color::Rgb(125, 207, 255);
```

with:

```rust
pub(crate) fn draw_brain_input(f: &mut Frame, theme: &Theme, state: &BrainInputState, area: Rect) {
    let accent = theme.style(Role::Accent);
```

In `src/tui/draw_modals.rs`, replace:

```rust
        .border_style(Style::default().fg(accent))
        .title(Line::from(vec![
            Span::raw(" "),
            Span::styled(
                title,
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            ),
```

with:

```rust
        .border_style(accent)
        .title(Line::from(vec![
            Span::raw(" "),
            Span::styled(title, accent.add_modifier(Modifier::BOLD)),
```

In `src/tui/draw_modals.rs`, replace:

```rust
                Span::styled(label_text, Style::default().fg(Color::Rgb(122, 134, 173))),
```

with:

```rust
                Span::styled(label_text, theme.style(Role::Muted)),
```

In `src/tui/draw_modals.rs`, replace:

```rust
    let prompt_style = Style::default().fg(accent).add_modifier(Modifier::BOLD);
    let text_style = Style::default().fg(Color::Rgb(192, 202, 245));
```

with:

```rust
    let prompt_style = theme.style(Role::Prompt);
    let text_style = theme.style(Role::Value);
```

In `src/tui/draw_modals.rs`, replace:

```rust

    let key_style = Style::default()
        .fg(Color::Rgb(192, 202, 245))
        .add_modifier(Modifier::BOLD);
    let dim = Style::default().fg(Color::Rgb(122, 134, 173));
    let footer = Line::from(vec![
```

with:

```rust

    let key_style = theme.style(Role::Value).add_modifier(Modifier::BOLD);
    let dim = theme.style(Role::Muted);
    let footer = Line::from(vec![
```

In `src/tui/draw_modals/capture_note.rs`, replace:

```rust

use ratatui::{
```

with:

```rust

use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::{
```

In `src/tui/draw_modals/capture_note.rs`, replace:

```rust
    style::{Modifier, Style},
```

with:

```rust
    style::Modifier,
```

In `src/tui/draw_modals/capture_note.rs`, delete:

```rust
use crate::render::{ACCENT_CYAN, ACCENT_RED, TEXT_DIM, TEXT_PRIMARY};
```

In `src/tui/draw_modals/capture_note.rs`, replace:

```rust
pub(crate) fn draw_capture_note(f: &mut Frame, state: &CaptureNoteState, area: Rect) {
```

with:

```rust
pub(crate) fn draw_capture_note(
    f: &mut Frame,
    theme: &Theme,
    state: &CaptureNoteState,
    area: Rect,
) {
```

In `src/tui/draw_modals/capture_note.rs`, replace:

```rust
    let accent = Style::default().fg(ACCENT_CYAN);
```

with:

```rust
    let accent = theme.style(Role::Accent);
```

In `src/tui/draw_modals/capture_note.rs`, replace:

```rust
        Paragraph::new(" What do you want to call it?").style(Style::default().fg(TEXT_PRIMARY)),
```

with:

```rust
        Paragraph::new(" What do you want to call it?").style(theme.style(Role::Value)),
```

In `src/tui/draw_modals/capture_note.rs`, replace:

```rust
            .style(Style::default().fg(TEXT_PRIMARY))
```

with:

```rust
            .style(theme.style(Role::Value))
```

In `src/tui/draw_modals/capture_note.rs`, replace:

```rust
            .style(Style::default().fg(TEXT_DIM))
```

with:

```rust
            .style(theme.style(Role::Muted))
```

In `src/tui/draw_modals/capture_note.rs`, replace:

```rust
            Paragraph::new(format!(" {error}")).style(Style::default().fg(ACCENT_RED)),
```

with:

```rust
            Paragraph::new(format!(" {error}")).style(theme.style(Role::Error)),
```

In `src/tui/draw_modals/capture_note.rs`, replace:

```rust
    let key = Style::default()
        .fg(TEXT_PRIMARY)
        .add_modifier(Modifier::BOLD);
    let dim = Style::default().fg(TEXT_DIM);
```

with:

```rust
    let key = theme.style(Role::Value).add_modifier(Modifier::BOLD);
    let dim = theme.style(Role::Muted);
```

In `src/tui/draw_modals/log_path.rs`, replace:

```rust

use ratatui::{
```

with:

```rust

use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::{
```

In `src/tui/draw_modals/log_path.rs`, delete:

```rust
use crate::render::{ACCENT_CYAN, ACCENT_GREEN, ACCENT_RED, ACCENT_YELLOW, TEXT_DIM, TEXT_PRIMARY};
```

In `src/tui/draw_modals/log_path.rs`, replace:

```rust
fn body_rows(state: &LogPathModalState, today: NaiveDate) -> Vec<Row> {
    let status_style = match state.copy_status() {
        LogCopyStatus::Copied { .. } => Style::default().fg(ACCENT_GREEN),
        LogCopyStatus::Failed { .. } => Style::default().fg(ACCENT_RED),
```

with:

```rust
fn body_rows(theme: &Theme, state: &LogPathModalState, today: NaiveDate) -> Vec<Row> {
    let status_style = match state.copy_status() {
        LogCopyStatus::Copied { .. } => theme.style(Role::Success),
        LogCopyStatus::Failed { .. } => theme.style(Role::Error),
```

In `src/tui/draw_modals/log_path.rs`, replace:

```rust
            style: Style::default().fg(TEXT_PRIMARY),
```

with:

```rust
            style: theme.style(Role::Value),
```

In `src/tui/draw_modals/log_path.rs`, replace:

```rust
            text: " No log file is available for this Brain run yet.".to_owned(),
            style: Style::default().fg(TEXT_DIM),
```

with:

```rust
            text: " No log file is available for this Brain run yet.".to_owned(),
            style: theme.style(Role::Muted),
```

In `src/tui/draw_modals/log_path.rs`, replace:

```rust
            text: format!(" {}", meta_line(file, today)),
            style: Style::default().fg(TEXT_DIM),
```

with:

```rust
            text: format!(" {}", meta_line(file, today)),
            style: theme.style(Role::Muted),
```

In `src/tui/draw_modals/log_path.rs`, replace:

```rust
            style: Style::default()
                .fg(TEXT_PRIMARY)
                .add_modifier(Modifier::BOLD),
```

with:

```rust
            style: theme.style(Role::Value).add_modifier(Modifier::BOLD),
```

In `src/tui/draw_modals/log_path.rs`, replace:

```rust
            Style::default()
                .fg(ACCENT_YELLOW)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(TEXT_PRIMARY)
```

with:

```rust
            theme.style(Role::Warning).add_modifier(Modifier::BOLD)
        } else {
            theme.style(Role::Value)
```

In `src/tui/draw_modals/log_path.rs`, replace:

```rust
                Style::default().fg(TEXT_PRIMARY)
            } else {
                Style::default().fg(TEXT_DIM)
```

with:

```rust
                theme.style(Role::Value)
            } else {
                theme.style(Role::Muted)
```

In `src/tui/draw_modals/log_path.rs`, replace:

```rust
pub(crate) fn draw_log_path(f: &mut Frame, state: &LogPathModalState, area: Rect) {
    let today = chrono::Local::now().date_naive();
    let rows = body_rows(state, today);
```

with:

```rust
pub(crate) fn draw_log_path(f: &mut Frame, theme: &Theme, state: &LogPathModalState, area: Rect) {
    let today = chrono::Local::now().date_naive();
    let rows = body_rows(theme, state, today);
```

In `src/tui/draw_modals/log_path.rs`, replace:

```rust
    let accent = Style::default().fg(ACCENT_CYAN);
```

with:

```rust
    let accent = theme.style(Role::Accent);
```

In `src/tui/draw_modals/log_path.rs`, replace:

```rust
        Paragraph::new(FOOTER).style(Style::default().fg(TEXT_DIM)),
```

with:

```rust
        Paragraph::new(FOOTER).style(theme.style(Role::Muted)),
```

In `src/tui/draw_modals/log_search.rs`, replace:

```rust

use ratatui::{
```

with:

```rust

use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::{
```

In `src/tui/draw_modals/log_search.rs`, replace:

```rust
    style::{Modifier, Style},
```

with:

```rust
    style::Modifier,
```

In `src/tui/draw_modals/log_search.rs`, delete:

```rust
use crate::render::{ACCENT_CYAN, ACCENT_YELLOW, TEXT_DIM, TEXT_PRIMARY, TEXT_VERY_DIM};
```

In `src/tui/draw_modals/log_search.rs`, replace:

```rust
pub(crate) fn draw_log_search(f: &mut Frame, state: &LogSearchState, area: Rect) {
```

with:

```rust
pub(crate) fn draw_log_search(f: &mut Frame, theme: &Theme, state: &LogSearchState, area: Rect) {
```

In `src/tui/draw_modals/log_search.rs`, replace:

```rust
    let accent = Style::default().fg(ACCENT_CYAN);
```

with:

```rust
    let accent = theme.style(Role::Accent);
```

In `src/tui/draw_modals/log_search.rs`, replace:

```rust
        Span::styled(state.query().to_owned(), Style::default().fg(TEXT_PRIMARY)),
```

with:

```rust
        Span::styled(state.query().to_owned(), theme.style(Role::Value)),
```

In `src/tui/draw_modals/log_search.rs`, replace:

```rust
            .style(Style::default().fg(TEXT_VERY_DIM)),
```

with:

```rust
            .style(theme.style(Role::Faint)),
```

In `src/tui/draw_modals/log_search.rs`, replace:

```rust
    let active_style = Style::default()
        .fg(ACCENT_YELLOW)
        .add_modifier(Modifier::BOLD);
    let inactive_style = Style::default().fg(TEXT_PRIMARY);
```

with:

```rust
    let active_style = theme.style(Role::Warning).add_modifier(Modifier::BOLD);
    let inactive_style = theme.style(Role::Value);
```

In `src/tui/draw_modals/log_search.rs`, replace:

```rust
            Style::default().fg(TEXT_DIM),
```

with:

```rust
            theme.style(Role::Muted),
```

In `src/tui/draw_modals/log_search.rs`, replace:

```rust
        Paragraph::new(preview).style(Style::default().fg(TEXT_DIM)),
```

with:

```rust
        Paragraph::new(preview).style(theme.style(Role::Muted)),
```

In `src/tui/draw_modals/log_search.rs`, replace:

```rust
            Paragraph::new(format!(" {feedback}")).style(Style::default().fg(TEXT_PRIMARY)),
```

with:

```rust
            Paragraph::new(format!(" {feedback}")).style(theme.style(Role::Value)),
```

In `src/tui/draw_modals/log_search.rs`, replace:

```rust
        Paragraph::new(FOOTER).style(Style::default().fg(TEXT_DIM)),
```

with:

```rust
        Paragraph::new(FOOTER).style(theme.style(Role::Muted)),
```

In `src/tui/draw_modals/manual_session_rename.rs`, replace:

```rust
use ratatui::{
```

with:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::{
```

In `src/tui/draw_modals/manual_session_rename.rs`, replace:

```rust
    style::{Modifier, Style},
```

with:

```rust
    style::Modifier,
```

In `src/tui/draw_modals/manual_session_rename.rs`, delete:

```rust
use crate::render::{ACCENT_CYAN, ACCENT_RED, TEXT_DIM, TEXT_PRIMARY};
```

In `src/tui/draw_modals/manual_session_rename.rs`, replace:

```rust
    f: &mut Frame,
```

with:

```rust
    f: &mut Frame,
    theme: &Theme,
```

In `src/tui/draw_modals/manual_session_rename.rs`, replace:

```rust
    let accent = Style::default().fg(ACCENT_CYAN);
```

with:

```rust
    let accent = theme.style(Role::Accent);
```

In `src/tui/draw_modals/manual_session_rename.rs`, replace:

```rust
        Paragraph::new(" Enter a new name for this session")
            .style(Style::default().fg(TEXT_PRIMARY)),
```

with:

```rust
        Paragraph::new(" Enter a new name for this session").style(theme.style(Role::Value)),
```

In `src/tui/draw_modals/manual_session_rename.rs`, replace:

```rust
            .style(Style::default().fg(TEXT_PRIMARY))
```

with:

```rust
            .style(theme.style(Role::Value))
```

In `src/tui/draw_modals/manual_session_rename.rs`, replace:

```rust
            Paragraph::new(format!(" {error}")).style(Style::default().fg(ACCENT_RED)),
```

with:

```rust
            Paragraph::new(format!(" {error}")).style(theme.style(Role::Error)),
```

In `src/tui/draw_modals/manual_session_rename.rs`, replace:

```rust
    let key = Style::default()
        .fg(TEXT_PRIMARY)
        .add_modifier(Modifier::BOLD);
    let dim = Style::default().fg(TEXT_DIM);
```

with:

```rust
    let key = theme.style(Role::Value).add_modifier(Modifier::BOLD);
    let dim = theme.style(Role::Muted);
```

In `src/tui/draw_modals/session_close.rs`, replace:

```rust
use ratatui::{
```

with:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::{
```

In `src/tui/draw_modals/session_close.rs`, delete:

```rust
use crate::render::{
    ACCENT_CYAN, ACCENT_YELLOW, SELECTED_BG, TEXT_DIM, TEXT_PRIMARY, TEXT_VERY_DIM,
};
```

In `src/tui/draw_modals/session_close.rs`, replace:

```rust
    frame: &mut Frame,
```

with:

```rust
    frame: &mut Frame,
    theme: &Theme,
```

In `src/tui/draw_modals/session_close.rs`, replace:

```rust
    let accent = Style::new().fg(ACCENT_CYAN);
```

with:

```rust
    let accent = theme.style(Role::Accent);
```

In `src/tui/draw_modals/session_close.rs`, replace:

```rust
        Paragraph::new(" Select a session to close").style(Style::new().fg(TEXT_DIM)),
```

with:

```rust
        Paragraph::new(" Select a session to close").style(theme.style(Role::Muted)),
```

In `src/tui/draw_modals/session_close.rs`, replace:

```rust
        Paragraph::new("─".repeat(usize::from(inner.width))).style(Style::new().fg(TEXT_VERY_DIM)),
```

with:

```rust
        Paragraph::new("─".repeat(usize::from(inner.width))).style(theme.style(Role::Faint)),
```

In `src/tui/draw_modals/session_close.rs`, replace:

```rust
                    style.bg(SELECTED_BG)
```

with:

```rust
                    theme.selected_over(style)
```

In `src/tui/draw_modals/session_close.rs`, replace:

```rust
            let marker_style = selected_style(Style::new().fg(ACCENT_CYAN));
            let title_style = selected_style(Style::new().fg(TEXT_PRIMARY));
```

with:

```rust
            let marker_style = selected_style(theme.style(Role::Accent));
            let title_style = selected_style(theme.style(Role::Value));
```

In `src/tui/draw_modals/session_close.rs`, replace:

```rust
                    selected_style(Style::new().fg(ACCENT_YELLOW)),
```

with:

```rust
                    selected_style(theme.style(Role::Warning)),
```

In `src/tui/draw_modals/session_close.rs`, replace:

```rust
            Span::styled(
                " ↑↓",
                Style::new().fg(TEXT_PRIMARY).add_modifier(Modifier::BOLD),
            ),
            Span::styled(" navigate  ", Style::new().fg(TEXT_DIM)),
            Span::styled(
                "Enter",
                Style::new().fg(TEXT_PRIMARY).add_modifier(Modifier::BOLD),
            ),
            Span::styled(" close  ", Style::new().fg(TEXT_DIM)),
            Span::styled(
                "Esc",
                Style::new().fg(TEXT_PRIMARY).add_modifier(Modifier::BOLD),
            ),
            Span::styled(" cancel", Style::new().fg(TEXT_DIM)),
```

with:

```rust
            Span::styled(" ↑↓", theme.style(Role::Value).add_modifier(Modifier::BOLD)),
            Span::styled(" navigate  ", theme.style(Role::Muted)),
            Span::styled(
                "Enter",
                theme.style(Role::Value).add_modifier(Modifier::BOLD),
            ),
            Span::styled(" close  ", theme.style(Role::Muted)),
            Span::styled("Esc", theme.style(Role::Value).add_modifier(Modifier::BOLD)),
            Span::styled(" cancel", theme.style(Role::Muted)),
```

In `src/tui/draw_modals/session_rename.rs`, replace:

```rust
use ratatui::{
```

with:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme};
use ratatui::{
```

In `src/tui/draw_modals/session_rename.rs`, delete:

```rust
use crate::render::{
    ACCENT_CYAN, ACCENT_YELLOW, SELECTED_BG, TEXT_DIM, TEXT_PRIMARY, TEXT_VERY_DIM,
};
```

In `src/tui/draw_modals/session_rename.rs`, replace:

```rust
    frame: &mut Frame,
```

with:

```rust
    frame: &mut Frame,
    theme: &Theme,
```

In `src/tui/draw_modals/session_rename.rs`, replace:

```rust
    let accent = Style::new().fg(ACCENT_CYAN);
```

with:

```rust
    let accent = theme.style(Role::Accent);
```

In `src/tui/draw_modals/session_rename.rs`, replace:

```rust
        Paragraph::new(" Select a session to rename").style(Style::new().fg(TEXT_DIM)),
```

with:

```rust
        Paragraph::new(" Select a session to rename").style(theme.style(Role::Muted)),
```

In `src/tui/draw_modals/session_rename.rs`, replace:

```rust
        Paragraph::new("─".repeat(usize::from(inner.width))).style(Style::new().fg(TEXT_VERY_DIM)),
```

with:

```rust
        Paragraph::new("─".repeat(usize::from(inner.width))).style(theme.style(Role::Faint)),
```

In `src/tui/draw_modals/session_rename.rs`, replace:

```rust
                    style.bg(SELECTED_BG)
```

with:

```rust
                    theme.selected_over(style)
```

In `src/tui/draw_modals/session_rename.rs`, replace:

```rust
            let marker_style = selected_style(Style::new().fg(ACCENT_CYAN));
            let title_style = if row.renameable {
                selected_style(Style::new().fg(TEXT_PRIMARY))
            } else {
                selected_style(
                    Style::new()
                        .fg(TEXT_DIM)
                        .add_modifier(Modifier::CROSSED_OUT),
                )
```

with:

```rust
            let marker_style = selected_style(theme.style(Role::Accent));
            let title_style = if row.renameable {
                selected_style(theme.style(Role::Value))
            } else {
                selected_style(theme.style(Role::Muted).add_modifier(Modifier::CROSSED_OUT))
```

In `src/tui/draw_modals/session_rename.rs`, replace:

```rust
                    selected_style(Style::new().fg(ACCENT_YELLOW)),
```

with:

```rust
                    selected_style(theme.style(Role::Warning)),
```

In `src/tui/draw_modals/session_rename.rs`, replace:

```rust
            Span::styled(
                " ↑↓",
                Style::new().fg(TEXT_PRIMARY).add_modifier(Modifier::BOLD),
            ),
            Span::styled(" navigate  ", Style::new().fg(TEXT_DIM)),
            Span::styled(
                "Enter",
                Style::new().fg(TEXT_PRIMARY).add_modifier(Modifier::BOLD),
            ),
            Span::styled(" rename  ", Style::new().fg(TEXT_DIM)),
            Span::styled(
                "Esc",
                Style::new().fg(TEXT_PRIMARY).add_modifier(Modifier::BOLD),
            ),
            Span::styled(" cancel", Style::new().fg(TEXT_DIM)),
```

with:

```rust
            Span::styled(" ↑↓", theme.style(Role::Value).add_modifier(Modifier::BOLD)),
            Span::styled(" navigate  ", theme.style(Role::Muted)),
            Span::styled(
                "Enter",
                theme.style(Role::Value).add_modifier(Modifier::BOLD),
            ),
            Span::styled(" rename  ", theme.style(Role::Muted)),
            Span::styled("Esc", theme.style(Role::Value).add_modifier(Modifier::BOLD)),
            Span::styled(" cancel", theme.style(Role::Muted)),
```

In `src/command/logs/interactive/mod.rs`, replace:

```rust
use ratatui::style::{Color, Modifier, Style};
```

with:

```rust
use ratatui::style::Modifier;
```

In `src/command/logs/interactive/mod.rs`, replace:

```rust
use crate::full_screen::{FullScreen, ScreenTerminal};
```

with:

```rust
use crate::full_screen::FullScreen;
```

In `src/command/logs/interactive/mod.rs`, replace:

```rust
    run_loop(&mut screen.terminal, &mut state)
}

fn run_loop(terminal: &mut ScreenTerminal, state: &mut PickerState) -> Result<()> {
    loop {
        terminal
            .draw(|frame| draw(frame, state))
```

with:

```rust
    run_loop(&mut screen, &mut state)
}

fn run_loop(screen: &mut FullScreen, state: &mut PickerState) -> Result<()> {
    loop {
        let theme = screen.theme;
        screen
            .terminal
            .draw(|frame| draw(frame, &theme, state))
```

In `src/command/logs/interactive/render.rs`, replace:

```rust
//! Rendering for the interactive log browser.
```

with:

```rust
//! Rendering for the interactive log browser.

use avandar_tui_kit::widgets::style::{Role, Theme};
```

In `src/command/logs/interactive/render.rs`, replace:

```rust
    Block, Borders, Color, Constraint, Layout, Line, List, ListItem, ListState, Modifier,
    Paragraph, PickerState, Span, Style, Wrap, format_size, format_time_range,
};

pub(super) fn draw(frame: &mut ratatui::Frame<'_>, state: &PickerState) {
```

with:

```rust
    Block, Borders, Constraint, Layout, Line, List, ListItem, ListState, Modifier, Paragraph,
    PickerState, Span, Wrap, format_size, format_time_range,
};

pub(super) fn draw(frame: &mut ratatui::Frame<'_>, theme: &Theme, state: &PickerState) {
```

In `src/command/logs/interactive/render.rs`, replace:

```rust
            Span::styled("/", Style::default().fg(Color::LightCyan)),
```

with:

```rust
            Span::styled("/", theme.style(Role::Accent)),
```

In `src/command/logs/interactive/render.rs`, replace:

```rust
                Style::default().fg(Color::LightGreen),
```

with:

```rust
                theme.style(Role::Success),
```

In `src/command/logs/interactive/render.rs`, replace:

```rust
            .highlight_style(
                Style::default()
                    .fg(Color::LightGreen)
                    .add_modifier(Modifier::BOLD),
            )
```

with:

```rust
            .highlight_style(theme.style(Role::Success).add_modifier(Modifier::BOLD))
```

- [ ] **Step 8: Follow the new signatures in the tests**

In `src/tui/app_brain/tests/manual_session/rename.rs`, replace:

```rust
use crate::tui::action::GlobalAction;
```

with:

```rust
use crate::tui::action::GlobalAction;
use avandar_tui_kit::widgets::style::Role;
```

In `src/tui/app_brain/tests/manual_session/rename.rs`, replace:

```rust
    assert_eq!(buffer[(note_x, note_y)].fg, crate::render::ACCENT_YELLOW);
```

with:

```rust
    let warning = app.shell.theme().style(Role::Warning);
    assert_eq!(Some(buffer[(note_x, note_y)].fg), warning.fg);
```

In `src/tui/task_removal/render_tests.rs`, replace:

```rust
use super::{RemovalScreen, RemovalState, lines};
```

with:

```rust
use avandar_tui_kit::widgets::style::Role;

use super::{RemovalScreen, RemovalState, lines};
use crate::render::theme::{create_dark_theme, filled};
```

In `src/tui/task_removal/render_tests.rs`, replace:

```rust
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| super::draw(frame, &mut state, frame.area()))
        .unwrap();
```

with:

```rust
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| super::draw(frame, &create_dark_theme(), &mut state, frame.area()))
        .unwrap();
```

In `src/tui/task_removal/render_tests.rs`, replace:

```rust
                && cell.fg == crate::tui::modal_state::ConfirmIntent::Danger.accent())
```

with:

```rust
                && Some(cell.fg) == create_dark_theme().style(Role::Error).fg)
```

In `src/tui/task_removal/render_tests.rs`, replace:

```rust
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(44, 16)).unwrap();
    terminal
        .draw(|frame| super::draw(frame, &mut state, frame.area()))
        .unwrap();
```

with:

```rust
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(44, 16)).unwrap();
    terminal
        .draw(|frame| super::draw(frame, &create_dark_theme(), &mut state, frame.area()))
        .unwrap();
```

In `src/tui/task_removal/render_tests.rs`, replace:

```rust
    assert!(
        buffer
            .content
            .iter()
            .any(|c| c.bg == crate::render::ACCENT_RED)
    );
```

with:

```rust
    assert!(buffer.content.iter().any(|cell| {
        cell.style()
            .patch(filled(&create_dark_theme(), Role::Error))
            == cell.style()
    }));
```

In `src/tui/tests/assignment.rs`, replace:

```rust
use crate::tasks::task::{AssignmentUiMode, AssignmentUser};
```

with:

```rust
use crate::render::theme::create_dark_theme;
use crate::tasks::task::{AssignmentUiMode, AssignmentUser};
```

In `src/tui/tests/assignment.rs`, replace:

```rust
    crate::tasks::render::header_lines(
```

with:

```rust
    crate::tasks::render::header_lines(
        &create_dark_theme(),
```

In `src/tui/tests/assignment.rs`, replace:

```rust
    tasks_header_lines(
```

with:

```rust
    tasks_header_lines(
        &create_dark_theme(),
```

In `src/tui/tests/assignment.rs`, replace:

```rust
    let line = assignee_filter_line("Wife", "wife");
```

with:

```rust
    let line = assignee_filter_line(&create_dark_theme(), "Wife", "wife");
```

In `src/tui/tests/log_modals.rs`, replace:

```rust
use crate::logging::{ProcessRole, SessionLogFile};
```

with:

```rust
use crate::logging::{ProcessRole, SessionLogFile};
use crate::render::theme::create_dark_theme;
```

In `src/tui/tests/log_modals.rs`, replace:

```rust
    let screen = screen_text(140, 16, |frame| {
        draw_log_path(frame, &state, frame.area());
```

with:

```rust
    let screen = screen_text(140, 16, |frame| {
        draw_log_path(frame, &create_dark_theme(), &state, frame.area());
```

In `src/tui/tests/log_modals.rs`, replace:

```rust
        draw_log_path(frame, &failed, frame.area());
```

with:

```rust
        draw_log_path(frame, &create_dark_theme(), &failed, frame.area());
```

In `src/tui/tests/log_modals.rs`, replace:

```rust
    let screen = screen_text(120, 18, |frame| {
        draw_log_path(frame, &state, frame.area());
```

with:

```rust
    let screen = screen_text(120, 18, |frame| {
        draw_log_path(frame, &create_dark_theme(), &state, frame.area());
```

In `src/tui/tests/log_modals.rs`, replace:

```rust
        draw_log_search(frame, &state, frame.area());
```

with:

```rust
        draw_log_search(frame, &create_dark_theme(), &state, frame.area());
```

In `src/tui/tests/log_modals.rs`, replace:

```rust
        draw_logs(frame, Some(&mut logs), frame.area());
```

with:

```rust
        draw_logs(frame, &create_dark_theme(), Some(&mut logs), frame.area());
```

In `src/tui/tests/state_misc.rs`, replace:

```rust
//! constructors / choices / intents, mouse hit-testing, and the submit countdown.
```

with:

```rust
//! constructors / choices / intents, mouse hit-testing, and the submit countdown.

use avandar_tui_kit::widgets::style::Role;
```

In `src/tui/tests/state_misc.rs`, delete:

```rust
use ratatui::style::Color;
```

In `src/tui/tests/state_misc.rs`, replace:

```rust
fn intent_accents_differ_success_green_danger_red() {
    // The two intents must map to distinct accents (green vs red).
    assert_ne!(
        ConfirmIntent::Success.accent(),
        ConfirmIntent::Danger.accent()
    );
    // Sanity: green channel dominates for Success, red for Danger.
    assert_eq!(ConfirmIntent::Success.accent(), Color::Rgb(158, 206, 106));
    assert_eq!(ConfirmIntent::Danger.accent(), Color::Rgb(247, 118, 142));
```

with:

```rust
fn a_constructive_confirm_looks_like_success_and_a_destructive_one_like_an_error() {
    assert_eq!(ConfirmIntent::Success.role(), Role::Success);
    assert_eq!(ConfirmIntent::Danger.role(), Role::Error);
```

- [ ] **Step 9: Watch them pass**

```sh
cargo test --profile fast-test --lib -- colors render:: tree:: confirm:: draw_ tui::tests status_warning state::tasks
cargo test --profile fast-test --test color_boundary --test tui_state_aggregates_architecture
```

Expected: PASS. The first run has 370 tests or more, the second 1 and 5.

- [ ] **Step 10: Bring the docs along**

In `docs/README.md`, replace:

```markdown
    oklab.rs     — sRGB ↔ Oklab; the tree cursor's lightness lift
```

with:

```markdown
    theme.rs     : how every full-screen view looks, as roles
```

In `docs/architecture.md`, replace:

```markdown
empty state, footer) plus the Tokyo-Night palette constants. No state,
```

with:

```markdown
empty state, footer). Each takes the theme first. No state,
```

In `docs/architecture.md`, replace:

```markdown
`Style` directly: `tree_row_style(kind, hidden)` is the only place a hue
appears, and `tree_row_selected_style(kind, hidden)` derives the cursor's row
from it.

`oklab.rs` is Björn Ottosson's sRGB ↔ Oklab conversion (one matrix pair, two
transfer functions, no dependency) plus the single operation the cursor needs:
`lighten(color, amount)` raises a colour's perceptual lightness, leaving the
chroma axes alone so the hue survives. Non-`Color::Rgb` variants come back
untouched, so it is total without guessing at a terminal's own palette. See
`docs/decisions.md` for why the cursor brightens rather than only bolds.
```

with:

```markdown
`Style` directly: `tree_row_style(theme, kind, hidden)` is the only place a
kind of file gets its role, and `tree_row_selected_style(theme, kind, hidden)`
derives the cursor's row from it.

`theme.rs` makes the look of every full-screen view. `create_theme` is the one
place that builds the toolkit's `Theme`: brain's own colors on a dark
background, the toolkit's on a light one or where the terminal does not say, and
no color at all under `NO_COLOR`. A view names a role (`Role::Muted`,
`Role::Accent`) and never a color. The colors only a task has are the exception.
They live in `tasks/render/style.rs` and are the same on every background:
priority, status and how close a due date is. `tests/color_boundary.rs` keeps
the list of files that may name a color. `lifted` is the one operation the
cursor needs: it moves a row's color away from the background. See
`docs/decisions.md` for why.
```

In `docs/architecture.md`, replace:

```markdown
- `avandar-tui-kit` (`term`, `pty`, `agent`, `resume-evidence`): borrows the terminal and gives it
  back, also after a crash, runs each agent in a pane, and knows how each agent is
  started and typed to and which of its sessions can be resumed. It is built on
  ratatui and
```

with:

```markdown
- `avandar-tui-kit` (`term`, `pty`, `agent`, `resume-evidence`, `widgets`): borrows the
  terminal and gives it back, also after a crash, runs each agent in a pane, knows how
  each agent is started and typed to and which of its sessions can be resumed, and holds
  the parts of the screen that are not about brain: roles, widths and wrapping. It is
  built on ratatui and
```

In `docs/data-model.md`, replace:

```markdown
  that kind plus the hidden flag into a styled `Line` through the one palette
```

with:

```markdown
  that kind plus the hidden flag into a styled `Line` through the one
```

In `docs/data-model.md`, replace:

```markdown
  `render::tree_row_selected_style(kind, hidden)` — the row's own colour
  lifted 12.5% in Oklab by `render::oklab::lighten` — which `view::draw_into`
  hands to `Tree::highlight_style` each frame. One style reaches only the
```

with:

```markdown
  `render::tree_row_selected_style(theme, kind, hidden)`, the row's own colour
  moved away from the background by `render::theme::lifted`. `view::draw_into`
  hands it to `Tree::highlight_style` each frame. One style reaches only the
```

In `docs/decisions.md`, replace:

```markdown
**Oklab, not an sRGB multiply.** `render::oklab` lifts the row's colour by 12.5%
of its Oklab lightness (Björn Ottosson's conversion, implemented directly —
this is one matrix pair and two transfer functions, not a dependency). Oklab is
perceptually uniform, so `amount` means the same amount of brightening on a
near-black row as on a near-white one; the same multiply on sRGB bytes lands
between 1.10 and 1.13 of the perceived lightness across this palette, and by a
different factor for every colour. Only `L` is touched, so the hue survives.
```

with:

```markdown
**Oklab, not an sRGB multiply.** `render::theme::lifted` moves the row's colour by
0.125 of Oklab lightness with the toolkit's `shift_lightness`: up on a dark
background, down on a light one. Oklab is perceptually uniform, so the step means
the same on a near-black row as on a near-white one; the same multiply on sRGB
bytes lands between 1.10 and 1.13 of the perceived lightness across this palette,
and by a different factor for every colour. Only `L` is touched, so the hue survives.
```

In `docs/decisions.md`, replace:

```markdown
  12.5% lift clamps (`ACCENT_CYAN`'s blue is 255 before it starts). Clamping per
```

with:

```markdown
  12.5% lift clamps (the accent's blue is 255 before it starts). Clamping per
```

- [ ] **Step 11: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add -A Cargo.toml Cargo.lock src tests docs
git commit -m "refactor: draw every view with roles (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 2: The terminal says what its background is

**Files:** Create `src/full_screen/tests.rs`. Change
`src/full_screen/child_terminal.rs`, `src/tui/app_brain/tests/colors.rs`,
`src/agent/pane/tests.rs`, `src/full_screen.rs`,
`src/render/theme.rs`, `src/tui/runtime/mod.rs`, `src/tui/runtime/terminal.rs`,
`src/tui/event_loop/run.rs`, `src/personalization/checklist/run.rs`,
`src/command/logs/interactive/mod.rs`, a comment in `src/agent/pane.rs`, 4 files
in `docs/`.

- [ ] **Step 1: Write the failing tests**

A scripted terminal answers at once, late or never, on a clock of its own, so
no test waits. The one about `NO_COLOR` opens a terminal of its own. The tests of
the frames and of the agent's pane pin what stays: the filter, the highlight and
the two colors an agent is told.

In `src/full_screen.rs`, replace:

```rust
pub(crate) mod child_terminal;
```

with:

```rust
pub(crate) mod child_terminal;
#[cfg(test)]
mod tests;
```

Create `src/full_screen/tests.rs`:

```rust
use std::cell::Cell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::{Duration, Instant};
use std::{io, iter};

use avandar_tui_kit::term::guard::TerminalSettings;
use avandar_tui_kit::term::input::{EventSource, InputReader, InputSettings};
use avandar_tui_kit::widgets::style::{Palette, Theme};
use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};

use super::child_terminal::{ChildTerminal, run_test_with_variables};
use super::{FullScreen, ask_for_theme, take_late_theme};

/// A terminal whose input comes after a silence, on a clock of its own, so that
/// no test waits.
struct ScriptedTerminal {
    clock: Rc<Cell<Instant>>,
    speaks_at: Instant,
    input: VecDeque<Event>,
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

fn key(character: char, modifiers: KeyModifiers) -> Event {
    Event::Key(KeyEvent::new(KeyCode::Char(character), modifiers))
}

/// The answer that names `color`, for example `ffff/ffff/ffff`.
fn answer(color: &str) -> Vec<Event> {
    let words = format!("11;rgb:{color}");
    let words = words.chars().map(|c| key(c, KeyModifiers::NONE));
    iter::once(key(']', KeyModifiers::ALT))
        .chain(words)
        .chain([key('g', KeyModifiers::CONTROL)])
        .collect()
}

fn reader(silence: Duration, input: Vec<Event>) -> InputReader<ScriptedTerminal> {
    reader_on(&Rc::new(Cell::new(Instant::now())), silence, input)
}

fn reader_on(
    clock: &Rc<Cell<Instant>>,
    silence: Duration,
    input: Vec<Event>,
) -> InputReader<ScriptedTerminal> {
    let terminal = ScriptedTerminal {
        clock: Rc::clone(clock),
        speaks_at: clock.get() + silence,
        input: input.into(),
    };
    InputReader::with_source(terminal, InputSettings::default())
}

#[test]
fn the_colors_follow_the_background_the_terminal_names() {
    for (color, expected) in [
        ("ffff/ffff/ffff", Palette::Light),
        ("1a1a/1b1b/2626", Palette::Dark),
    ] {
        let mut asked = Vec::new();
        let mut input = reader(Duration::ZERO, answer(color));
        let theme = ask_for_theme(&mut input, &mut asked, false).unwrap();
        assert_eq!(asked, b"\x1b]11;?\x07");
        assert_eq!(theme.palette(), expected, "{color}");
    }
}

#[test]
fn a_late_answer_gives_the_same_colors_as_one_in_time() {
    let mut in_time = reader(Duration::ZERO, answer("1a1a/1b1b/2626"));
    let expected = ask_for_theme(&mut in_time, &mut Vec::new(), false).unwrap();

    let mut late = reader(Duration::from_secs(1), answer("1a1a/1b1b/2626"));
    let theme = ask_for_theme(&mut late, &mut Vec::new(), false).unwrap();
    assert_eq!(theme.palette(), Palette::Unknown);
    let answered = (0..60).find_map(|_| {
        let event = late.next_event(Duration::from_millis(50)).unwrap();
        assert!(event.is_none(), "the answer is not a key: {event:?}");
        take_late_theme(&mut late)
    });
    assert_eq!(answered, Some(expected));
}

#[test]
fn keys_typed_while_the_terminal_is_asked_are_kept() {
    let typed = ['j', 'k'].map(|character| key(character, KeyModifiers::NONE));
    let events = [
        vec![typed[0].clone()],
        answer("ffff/ffff/ffff"),
        vec![typed[1].clone()],
    ];
    let mut input = reader(Duration::ZERO, events.concat());
    ask_for_theme(&mut input, &mut Vec::new(), false).unwrap();
    for expected in &typed {
        let event = input.next_event(Duration::from_millis(50)).unwrap();
        assert_eq!(event.as_ref(), Some(expected));
    }
}

#[test]
fn with_color_off_the_terminal_is_not_asked() {
    let mut asked = Vec::new();
    let mut input = reader(Duration::ZERO, answer("ffff/ffff/ffff"));
    let theme = ask_for_theme(&mut input, &mut asked, true).unwrap();
    assert_eq!(asked, b"");
    assert_eq!(theme.palette(), Palette::NoColor);
}

#[test]
fn a_silent_terminal_is_waited_for_a_fifth_of_a_second_and_no_longer() {
    let started = Instant::now();
    let clock = Rc::new(Cell::new(started));
    let mut silent = reader_on(&clock, Duration::ZERO, Vec::new());
    let theme = ask_for_theme(&mut silent, &mut Vec::new(), false).unwrap();
    assert_eq!(theme.palette(), Palette::Unknown);
    assert!(clock.get() - started <= Duration::from_millis(200));
}

#[test]
fn a_late_answer_is_used_once_and_keeps_the_keys_around_it() {
    let typed = ['j', 'k'].map(|character| key(character, KeyModifiers::NONE));
    let events = [
        vec![typed[0].clone()],
        answer("ffff/ffff/ffff"),
        vec![typed[1].clone()],
    ];
    let mut late = reader(Duration::from_secs(1), events.concat());
    ask_for_theme(&mut late, &mut Vec::new(), false).unwrap();

    let mut keys = Vec::new();
    let mut themes = Vec::new();
    for _ in 0..60 {
        keys.extend(late.next_event(Duration::from_millis(50)).unwrap());
        themes.extend(take_late_theme(&mut late));
    }
    assert_eq!(keys, typed);
    let palettes: Vec<_> = themes.iter().map(Theme::palette).collect();
    assert_eq!(palettes, [Palette::Light]);
}

const CHILD: &str = "BRAIN_FULL_SCREEN_CHILD";

/// An empty `NO_COLOR` is as good as none, and `0` turns color off as any other
/// text does.
#[test]
fn only_a_text_in_no_color_keeps_the_terminal_from_being_asked() {
    if std::env::var_os(CHILD).is_some() {
        let screen = FullScreen::open(&TerminalSettings::full_screen()).unwrap();
        assert!(screen.is_some());
        return;
    }
    let test = "full_screen::tests::only_a_text_in_no_color_keeps_the_terminal_from_being_asked";
    for (value, is_asked) in [("", true), ("0", false), ("1", false)] {
        let run = run_test_with_variables(
            test,
            &[(CHILD, "1"), ("NO_COLOR", value)],
            &ChildTerminal::WithKeys(b""),
        );
        assert!(run.is_success, "{value:?}: {}", run.output);
        assert_eq!(run.output.contains("\x1b]11;?"), is_asked, "{value:?}");
    }
}
```

In `src/full_screen/child_terminal.rs`, replace:

```rust
) -> ChildRun {
```

with:

```rust
) -> ChildRun {
    run_test_with_variables(test, &[(marker, "1")], terminal)
}

/// The same, with more to set than the marker.
pub(crate) fn run_test_with_variables(
    test: &str,
    variables: &[(&str, &str)],
    terminal: &ChildTerminal,
) -> ChildRun {
```

In `src/full_screen/child_terminal.rs`, replace:

```rust
    command.env(marker, "1");
```

with:

```rust
    for (name, value) in variables {
        command.env(name, value);
    }
```

In `src/tui/app_brain/tests/colors.rs`, replace:

```rust
#[test]
fn the_priority_color_is_brains_own_on_every_background() {
```

with:

```rust
#[test]
fn a_new_theme_keeps_the_filter_and_the_highlight() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    let tasks = ["T1", "T2", "T3"].map(|id| crate::tasks::task::test_task(id, "not_started"));
    app.tasks.replace_rows(tasks.to_vec(), Vec::new());
    app.tasks.select_last();
    let highlighted = app.tasks.selected_identity();

    app.set_theme(create_theme(Some(Color::Rgb(0xff, 0xff, 0xff)), false));
    assert_eq!(app.tasks.selected_identity(), highlighted);

    app.search_refresh();
    app.execute_global_action(GlobalAction::ShowBrainSearch);
    app.shell
        .handle_search_input(KeyCode::Char('p'), false, false);
    app.set_theme(create_dark_theme());
    cell_of(&frame(&mut app), "plan.md");
    assert_eq!(app.shell.search_query(), "p");
}

#[test]
fn the_priority_color_is_brains_own_on_every_background() {
```

In `src/agent/pane/tests.rs`, replace:

```rust

/// A job of an interactive shell has a process group of its own, which a
```

with:

```rust

/// The two colors belong together, so an agent hears brain's own pair, also when
/// brain itself runs on a light terminal.
#[test]
fn an_agent_is_told_white_on_black() {
    let ask = "stty raw -echo min 0 time 50; printf '\\033]10;?\\007\\033]11;?\\007'";
    let answers = "\u{1b}]10;rgb:ffff/ffff/ffff\u{1b}\\\u{1b}]11;rgb:0000/0000/0000\u{1b}\\";
    let read = format!(
        "dd bs=1 count={} 2>/dev/null | tr -d '\\033'",
        answers.len()
    );
    let pane = start(&format!("{ask}; {read}; echo '|end'"));

    wait_for_text(&pane, "|end");
    let text = pane.snapshot();
    assert!(
        text.contains("]10;rgb:ffff/ffff/ffff\\]11;rgb:0000/0000/0000\\|end"),
        "{text}"
    );
}

/// A job of an interactive shell has a process group of its own, which a
```

- [ ] **Step 2: Watch them fail**

```sh
cargo test --profile fast-test --lib full_screen
```

Expected: FAIL to compile, with `unresolved imports` of `super::ask_for_theme`
and `super::take_late_theme`.

- [ ] **Step 3: Ask, and take a late answer**

The toolkit's reader holds the keys that came while brain waited for the answer,
so every event goes through `next_event` from here on.

In `src/full_screen.rs`, replace:

```rust
use anyhow::{Context as _, Result};
use avandar_tui_kit::term::error::TermError;
use avandar_tui_kit::term::guard::{TerminalGuard, TerminalSettings};
```

with:

```rust
use std::io::Write;
use std::time::Duration;

use anyhow::{Context as _, Result};
use avandar_tui_kit::term::colors::BackgroundSettings;
use avandar_tui_kit::term::environment::is_color_disabled;
use avandar_tui_kit::term::error::TermError;
use avandar_tui_kit::term::guard::{TerminalGuard, TerminalSettings};
use avandar_tui_kit::term::input::{EventSource, InputReader};
```

In `src/full_screen.rs`, replace:

```rust
use ratatui::{Terminal, backend::CrosstermBackend};

use crate::render::theme::create_dark_theme;
```

with:

```rust
use crossterm::event::Event;
use ratatui::style::Color;
use ratatui::{Terminal, backend::CrosstermBackend};

use crate::render::theme::create_theme;
```

In `src/full_screen.rs`, replace:

```rust
mod tests;
```

with:

```rust
mod tests;

/// How long a screen that changes only with a key waits before it draws again,
/// so that a late background does not wait for a key.
pub(crate) const REDRAW_EVERY: Duration = Duration::from_millis(250);
```

In `src/full_screen.rs`, replace:

```rust
    /// How this screen looks.
    pub(crate) theme: Theme,
```

with:

```rust
    /// How this screen looks. [`next_event`](Self::next_event) changes it when
    /// the terminal answers late.
    pub(crate) theme: Theme,
    /// Every key goes through it: it holds what was typed while the terminal
    /// was asked for its background.
    input: InputReader,
```

In `src/full_screen.rs`, replace:

```rust
        let output = TerminalOutput::open(ScreenChoice::ControllingTerminal)
            .context("open the terminal for drawing")?;
```

with:

```rust
        let mut output = TerminalOutput::open(ScreenChoice::ControllingTerminal)
            .context("open the terminal for drawing")?;
        let mut input = InputReader::new();
        let is_color_disabled = is_color_disabled(std::env::var_os("NO_COLOR").as_deref());
        let theme = ask_for_theme(&mut input, &mut output, is_color_disabled)
            .context("ask the terminal for its background")?;
```

In `src/full_screen.rs`, replace:

```rust
            theme: create_dark_theme(),
        }))
    }
}
```

with:

```rust
            theme,
            input,
        }))
    }

    /// The next event within `wait`, or `None`. A background that the terminal
    /// names only now becomes the theme on the way.
    pub(crate) fn next_event(&mut self, wait: Duration) -> Result<Option<Event>> {
        let event = self.input.next_event(wait)?;
        if let Some(theme) = take_late_theme(&mut self.input) {
            self.theme = theme;
        }
        Ok(event)
    }
}

/// Asks the terminal for its background, and gives the theme that fits it. It
/// waits a moment for the answer and goes on without one. With color off it
/// asks nothing.
fn ask_for_theme<S: EventSource>(
    input: &mut InputReader<S>,
    writer: &mut impl Write,
    is_color_disabled: bool,
) -> Result<Theme, TermError> {
    if is_color_disabled {
        return Ok(create_theme(None, true));
    }
    let background = input.request_background(writer, &BackgroundSettings::default())?;
    Ok(create_theme(background.map(Color::from), false))
}

/// The theme for a background the terminal named after the wait, once.
fn take_late_theme<S: EventSource>(input: &mut InputReader<S>) -> Option<Theme> {
    let background = input.take_late_background()?;
    Some(create_theme(Some(Color::from(background)), false))
}
```

In `src/render/theme.rs`, replace:

```rust
/// The look on a dark background.
#[must_use]
```

with:

```rust
/// The dark look, for tests that compare colors.
#[cfg(test)]
```

In `src/tui/runtime/terminal.rs`, replace:

```rust
use std::io::{self, Write};
```

with:

```rust
use std::io::{self, Write};
use std::time::Duration;
```

In `src/tui/runtime/terminal.rs`, replace:

```rust
use crossterm::event::{DisableMouseCapture, EnableMouseCapture};
```

with:

```rust
use crossterm::event::{DisableMouseCapture, EnableMouseCapture, Event};
```

In `src/tui/runtime/terminal.rs`, replace:

```rust
    /// The look for this terminal.
```

with:

```rust
    /// The next event within `wait`, or `None`.
    pub(crate) fn next_event(&mut self, wait: Duration) -> Result<Option<Event>> {
        self.screen_mut().next_event(wait)
    }

    /// The look for this terminal's background. It changes once at most, when
    /// the terminal answers late.
```

In `src/tui/runtime/mod.rs`, replace:

```rust
use anyhow::Result;
```

with:

```rust
use std::time::Duration;

use anyhow::Result;
use crossterm::event::Event;
```

In `src/tui/runtime/mod.rs`, replace:

```rust

    pub(super) const fn app_mut(&mut self) -> &mut App {
```

with:

```rust

    /// The next event within `wait`, or `None`. A background that the terminal
    /// names late recolors the app on the way.
    pub(super) fn next_event(&mut self, wait: Duration) -> Result<Option<Event>> {
        let event = self.terminal.next_event(wait)?;
        let theme = self.terminal.theme();
        if theme != self.app.shell.theme() {
            self.app.set_theme(theme);
        }
        Ok(event)
    }

    pub(super) const fn app_mut(&mut self) -> &mut App {
```

In `src/tui/event_loop/run.rs`, replace:

```rust
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseEvent};
```

with:

```rust
use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseEvent};
```

In `src/tui/event_loop/run.rs`, replace:

```rust
        if !event::poll(poll_interval)? {
            continue;
        }
        let event = event::read()?;
```

with:

```rust
        let Some(event) = runtime.next_event(poll_interval)? else {
            continue;
        };
```

In `src/personalization/checklist/run.rs`, replace:

```rust
use crossterm::event::{self, Event, KeyEventKind};
```

with:

```rust
use crossterm::event::{Event, KeyEventKind};
```

In `src/personalization/checklist/run.rs`, replace:

```rust
use crate::full_screen::{FullScreen, ScreenTerminal};
```

with:

```rust
use crate::full_screen::{FullScreen, REDRAW_EVERY};
```

In `src/personalization/checklist/run.rs`, replace:

```rust
    run_loop(&mut screen.terminal, &mut cl)
}

fn run_loop(terminal: &mut ScreenTerminal, cl: &mut Checklist) -> Result<Option<Vec<String>>> {
    loop {
        terminal.draw(|f| draw(f, cl))?;
        if let Event::Key(key) = event::read()? {
```

with:

```rust
    run_loop(&mut screen, &mut cl)
}

fn run_loop(screen: &mut FullScreen, cl: &mut Checklist) -> Result<Option<Vec<String>>> {
    loop {
        screen.terminal.draw(|f| draw(f, cl))?;
        if let Some(Event::Key(key)) = screen.next_event(REDRAW_EVERY)? {
```

In `src/command/logs/interactive/mod.rs`, replace:

```rust
use crate::full_screen::FullScreen;
```

with:

```rust
use crate::full_screen::{FullScreen, REDRAW_EVERY};
```

In `src/command/logs/interactive/mod.rs`, replace:

```rust
        let Event::Key(key) = crossterm::event::read().context("read a log browser key")? else {
```

with:

```rust
        let event = screen
            .next_event(REDRAW_EVERY)
            .context("read a log browser key")?;
        let Some(Event::Key(key)) = event else {
```

- [ ] **Step 4: Watch them pass**

```sh
cargo test --profile fast-test --lib -- full_screen colors render::theme agent::pane
rg -n 'event::(poll|read)\(' src
```

Expected: PASS, and `rg` finds nothing: no key goes around the reader.

- [ ] **Step 5: Bring the docs along**

In `src/agent/pane.rs`, replace:

```rust
/// An agent asks its terminal for its two colors and waits for the answer.
/// brain does not know the real ones, so it says white on black.
```

with:

```rust
/// An agent asks its terminal for its two colors and waits for the answer. It is
/// told white on black, whatever brain's own terminal has.
```

In `docs/architecture.md`, replace:

```markdown
`brain config set` and the `brain logs` browser all borrow it through here.
```

with:

```markdown
`brain config set` and the `brain logs` browser all borrow it through here.
Opening also asks the terminal for its background, waits up to 200 ms, and makes
the theme that fits the answer. Every event comes through `next_event`, because
the toolkit's reader holds what was typed while brain waited. An answer that
comes later than that recolors what is on the screen. Without one, brain uses
the terminal's own colors. `NO_COLOR` asks nothing.
```

In `docs/architecture.md`, replace:

```markdown
- A program that asks for its colors is told white on black. brain does not know
  the real ones, and an agent without an answer waits for one.
```

with:

```markdown
- A program that asks for its colors is told white on black, whatever brain's own
  terminal has. An agent without an answer waits for one.
```

In `docs/decisions.md`, replace:

```markdown

## Why launch bundle cleanup and grants pin `(dev, ino, uid)` via descriptor-confined `openat` (`0.122.56`)
```

with:

```markdown

## Why the full-screen views follow the terminal's background

brain's colors were made for a dark terminal and were drawn on every terminal. On
a light one the text was pale on white. brain now asks the terminal for its
background and draws roles instead of colors.

- **A dark terminal looks as it did.** The theme puts brain's own colors on the
  roles there. Three neighbors became one: the gold of a data file, of a chosen
  log and of a key in the help is the gold of a warning.
- **A light terminal, and one that does not answer, get the toolkit's colors.**
  For the second kind those are the terminal's own, so they read on whatever is
  there.
- **Priority, status and due date keep brain's colors everywhere.** They are a
  scale someone has learned, and no role says "the second of five".
- **`NO_COLOR` covers the full-screen views too.** What was told by color alone is
  also told by bold, reverse or a mark.
- **Printed lines keep the colors for a dark terminal.** A command that prints a
  line does not wait for a terminal's answer first.

The wait is at most 200 ms, once, before the first frame.

## Why launch bundle cleanup and grants pin `(dev, ino, uid)` via descriptor-confined `openat` (`0.122.56`)
```

In `docs/features.md`, replace:

```markdown
- **The cursor brightens the row, it does not repaint it.** The selected row
  takes the selection background, bold weight, and a **brighter version of its
  own colour** — 12.5% more perceptual lightness, computed in Oklab so the hue
  does not drift — so moving the cursor never costs you what the colour was
  telling you. Brightening rather than bolding is what makes the cursor visible
  on a **directory**, whose base style is already bold. A hidden row stays
  dimmed while highlighted: it is still hidden, and the lift is measured from
  its own dimmed colour, so it brightens relative to itself.
```

with:

```markdown
- **The cursor strengthens the row, it does not repaint it.** The selected row
  takes the selection background, bold weight, and a **stronger version of its
  own colour**, lighter on a dark background and darker on a light one, so moving
  the cursor never costs you what the colour was telling you. Shifting the colour
  rather than bolding is what makes the cursor visible on a **directory**, whose
  base style is already bold. A hidden row stays
  dimmed while highlighted: it is still hidden, and the lift is measured from
  its own dimmed colour, so it still stands out from itself.
```

In `docs/testing.md`, replace:

```markdown
  is undone is the toolkit's to test. None opens the terminal the tests run in.
```

with:

```markdown
  is undone is the toolkit's to test. None opens the terminal the tests run in.
- **Colors.** `full_screen::tests` answers the question for the background from a
  scripted terminal, at once, late and never, on a clock of its own.
  `app_brain/tests/colors.rs` draws whole frames: a new theme reaches the lines
  the state keeps, a task's priority keeps its color on every background, and with
  color off no cell has one. `tests/color_boundary.rs` lists the files that may
  name a color.
```

- [ ] **Step 6: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.)(\d+)\.\d+/$1 . ($2 + 1) . ".0"/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add -A Cargo.toml Cargo.lock src docs
git commit -m "feat: follow the terminal's background (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 3: Text is measured in cells

**Files:** Create `src/tui/app_brain/tests/width.rs`. Change `src/confirm.rs`,
`src/tasks/render/style.rs`, `src/tasks/render/chrome.rs`,
`src/tui/draw_palette.rs`, `src/tui/draw_help.rs`, `src/tui/draw_modals.rs`,
`src/tui/draw_modals/log_path.rs`, `src/tui/draw_modals/log_search.rs`,
`src/tui/draw_modals/wrap.rs`, `src/tui/draw_modals/wrap_tests.rs`,
`src/tui/draw/tasks_panel.rs`, `src/tui/palette/command/labels.rs`,
`src/tui/state/tasks.rs`, `src/tui/sync_engine/view.rs`, 5 test files, 3 files
in `docs/`.

- [ ] **Step 1: Write the failing tests**

One for each place that counted characters: the message box, both cursors, the
palette, the confirm dialog, the path of a log, a cut title, a cut name and a cut
error. Two tests of how a name is shortened go away: the toolkit has them.

Create `src/tui/app_brain/tests/width.rs`:

```rust
//! What a whole frame makes of text that is not one cell per character.

use super::colors::{app, cell_of, frame};

#[test]
fn a_joined_emoji_is_drawn_as_its_first_person_and_stored_whole() {
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    let mut task = crate::tasks::task::test_task("T1", "not_started");
    task.name = format!("Call {family} today");
    app.tasks.replace_rows(vec![task], Vec::new());

    let screen = frame(&mut app);
    assert_eq!(cell_of(&screen, "\u{1F468}").symbol(), "\u{1F468}");
    let choices = app.tasks.target_choices(false);
    assert!(choices.iter().any(|choice| choice.label.contains(family)));
}

#[test]
fn the_task_search_cursor_stands_after_the_last_cell_of_a_wide_query() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    app.tasks.enter_search();
    "日本"
        .chars()
        .for_each(|character| app.tasks.append_query(character));

    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(60, 24)).unwrap();
    terminal
        .draw(|frame| crate::tui::draw::draw(frame, &mut app))
        .unwrap();
    // The " / " prompt, then four cells of the query.
    assert_eq!(terminal.get_cursor_position().unwrap().x, 3 + 4);
}
```

In `src/tui/app_brain/tests/mod.rs`, replace:

```rust
mod triage_overlay;
```

with:

```rust
mod triage_overlay;
mod width;
```

In `src/tui/app_brain/tests/colors.rs`, replace:

```rust
fn app(temporary: &tempfile::TempDir) -> App {
```

with:

```rust
pub(super) fn app(temporary: &tempfile::TempDir) -> App {
```

In `src/tui/app_brain/tests/colors.rs`, replace:

```rust
fn frame(app: &mut App) -> Buffer {
```

with:

```rust
pub(super) fn frame(app: &mut App) -> Buffer {
```

In `src/tui/app_brain/tests/colors.rs`, replace:

```rust
fn cell_of(buffer: &Buffer, text: &str) -> Cell {
```

with:

```rust
pub(super) fn cell_of(buffer: &Buffer, text: &str) -> Cell {
```

In `src/tui/tests/input_wrap.rs`, replace:

```rust
use crate::tui::draw_modals::wrap_input;
```

with:

```rust
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::layout::Position;

use crate::render::theme::create_dark_theme;
use crate::tui::draw_modals::{draw_brain_input, wrap_input};
use crate::tui::modal_state::BrainInputState;
```

In `src/tui/tests/input_wrap.rs`, replace:

```rust
    // "hello world" at width 8 breaks after "hello " (the space stays
    // on the first row), not mid-word.
    assert_eq!(
        wrap_input("hello world", 8),
        vec!["hello ".to_owned(), "world".to_owned()]
```

with:

```rust
    // "hello world" at width 8 breaks at the space, not mid-word. The space
    // belongs to neither row.
    assert_eq!(
        wrap_input("hello world", 8),
        vec!["hello".to_owned(), "world".to_owned()]
```

In `src/tui/tests/input_wrap.rs`, replace:

```rust
fn wrap_input_preserves_every_character() {
    let text = "the quick brown fox jumps over the lazy dog";
    let joined: String = wrap_input(text, 11).concat();
    assert_eq!(joined, text);
}
```

with:

```rust
fn wrap_input_keeps_every_word() {
    let text = "the quick brown fox jumps over the lazy dog";
    assert_eq!(wrap_input(text, 11).join(" "), text);
}

#[test]
fn wrap_input_keeps_a_space_typed_at_the_end() {
    assert_eq!(wrap_input("hello ", 10), vec!["hello ".to_owned()]);
}

#[test]
fn wrap_input_counts_cells_and_not_characters() {
    // Each of these takes two cells, so three of them fill a row of six.
    assert_eq!(
        wrap_input("日本語日本語", 6),
        vec!["日本語".to_owned(), "日本語".to_owned()]
    );
}

#[test]
fn the_message_cursor_stands_after_the_last_cell_of_wide_text() {
    let state = BrainInputState {
        buffer: "日本語".to_owned(),
        about_task: None,
        task_label: None,
    };
    let mut terminal = Terminal::new(TestBackend::new(70, 9)).unwrap();
    terminal
        .draw(|frame| draw_brain_input(frame, &create_dark_theme(), &state, frame.area()))
        .unwrap();
    // The border, the " > " prompt, then six cells of text.
    let cursor = terminal.get_cursor_position().unwrap();
    assert_eq!(cursor, Position::new(1 + 3 + 6, 4));
}
```

In `src/tui/tests/log_modals.rs`, replace:

```rust
#[test]
fn the_new_overlays_route_to_their_own_modal_inputs() {
```

with:

```rust
#[test]
fn the_log_search_cursor_stands_after_the_last_cell_of_a_wide_query() {
    let mut state = LogSearchState::new(Vec::new());
    "日本"
        .chars()
        .for_each(|character| state.push_char(character));
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 20)).unwrap();
    terminal
        .draw(|frame| draw_log_search(frame, &create_dark_theme(), &state, frame.area()))
        .unwrap();
    // The modal's margin and border, the " > " prompt, then four cells.
    let cursor = terminal.get_cursor_position().unwrap();
    assert_eq!(cursor.x, 2 + 1 + 3 + 4);
}

#[test]
fn a_log_path_in_wide_letters_is_shown_whole() {
    let path = format!("/logs/{}.log", "日本語".repeat(8));
    let state = LogPathModalState::new(
        vec![session_file(&path, ProcessRole::Tui, true)],
        LogCopyStatus::Copied {
            detail: "pbcopy".to_owned(),
        },
    );
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(140, 16)).unwrap();
    terminal
        .draw(|frame| draw_log_path(frame, &create_dark_theme(), &state, frame.area()))
        .unwrap();
    // A wide letter leaves the cell after it empty in the buffer.
    let buffer = terminal.backend().buffer();
    let rows = buffer.content.chunks(usize::from(buffer.area.width));
    let is_whole = rows
        .map(|row| {
            row.iter()
                .map(ratatui::buffer::Cell::symbol)
                .collect::<String>()
        })
        .any(|row| row.replace(' ', "").contains(&path));
    assert!(is_whole, "the path is on one row");
}

#[test]
fn the_new_overlays_route_to_their_own_modal_inputs() {
```

In `src/tui/draw_palette.rs`, replace:

```rust
    #[test]
    fn the_footer_min_leaves_room_for_the_hints_and_the_position() {
```

with:

```rust
    #[test]
    fn a_row_in_wide_letters_is_as_wide_as_its_cells() {
        let rows = vec![("日本語".repeat(12), Some("^D"))];
        let width = palette_width(&rows, 200);
        assert_eq!(width, GUTTER + 72 + HINT_FRAME + 2 + CHROME);
    }

    #[test]
    fn the_footer_min_leaves_room_for_the_hints_and_the_position() {
```

In `src/confirm.rs`, replace:

```rust
    #[test]
    fn modal_filename_is_just_the_file_name() {
```

with:

```rust
    #[test]
    fn the_box_is_wide_enough_for_a_name_in_wide_letters() {
        let name = format!("{}.md", "日本語".repeat(4));
        let state = Confirm::pdf(Path::new("/notes").join(&name));
        let backend = ratatui::backend::TestBackend::new(100, 9);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| draw_modal(frame, &create_dark_theme(), &state, frame.area()))
            .unwrap();
        // A wide letter leaves the cell after it empty in the buffer.
        let cells = &terminal.backend().buffer().content;
        let screen: String = cells.iter().map(ratatui::buffer::Cell::symbol).collect();
        let whole = question(ConfirmKind::Pdf, &name).replace(' ', "");
        assert!(screen.replace(' ', "").contains(&whole), "{screen}");
    }

    #[test]
    fn modal_filename_is_just_the_file_name() {
```

In `src/tasks/render/style.rs`, replace:

```rust
    fn truncate_handles_multibyte_chars_without_panicking() {
        // 5 emojis is 5 chars (chrono::chars), 20 bytes. max=3 → 2 + ellipsis.
        let out = truncate("🔥🔥🔥🔥🔥", 3);
        assert_eq!(out.chars().count(), 3);
        assert!(out.ends_with('…'));
```

with:

```rust
    fn truncate_counts_the_cells_a_wide_character_takes() {
        // Five flames take ten cells: two of them and the ellipsis take five.
        assert_eq!(truncate("🔥🔥🔥🔥🔥", 5), "🔥🔥…");
        assert_eq!(truncate("🔥🔥🔥🔥🔥", 4), "🔥…");
```

In `src/tui/palette/command/labels.rs`, replace:

```rust
mod tests {
```

with:

```rust
mod tests {
    use avandar_tui_kit::widgets::style::cell_width;

```

In `src/tui/palette/command/labels.rs`, replace:

```rust
        assert!(label.starts_with("Open file 'really-long"), "got: {label}");
        assert!(label.contains("..."), "got: {label}");
```

with:

```rust
        assert!(label.starts_with("Open file 'really-long"), "got: {label}");
        assert!(label.contains("…"), "got: {label}");
```

In `src/tui/palette/command/labels.rs`, replace:

```rust
            .trim_start_matches("Open file '")
            .trim_end_matches('\'');
        assert_eq!(shown.chars().count(), LABEL_MAX_FILENAME);
    }
```

with:

```rust
            .trim_start_matches("Open file '")
            .trim_end_matches('\'');
        assert_eq!(cell_width(shown), LABEL_MAX_FILENAME);
    }
```

In `src/tui/palette/command/labels.rs`, replace:

```rust
        assert!(shown.starts_with("resources/..."), "got: {shown}");
        assert!(shown.ends_with("path"), "got: {shown}");
        assert_eq!(shown.chars().count(), LABEL_MAX_DIR);
```

with:

```rust
        assert!(shown.starts_with("resources/…/"), "got: {shown}");
        assert!(shown.ends_with("path"), "got: {shown}");
        assert!(cell_width(&shown) <= LABEL_MAX_DIR, "got: {shown}");
```

In `src/tui/palette/command/labels.rs`, replace:

```rust
            .to_owned();
        assert_eq!(shown.chars().count(), LABEL_MAX_DIR);
```

with:

```rust
            .to_owned();
        assert!(cell_width(&shown) <= LABEL_MAX_DIR, "got: {shown}");
```

In `src/tui/palette/command/labels.rs`, replace:

```rust
        );
        assert!(label.contains("..."), "got: {label}");
```

with:

```rust
        );
        assert!(label.contains("…"), "got: {label}");
```

In `src/tui/palette/command/labels.rs`, replace:

```rust
            .trim_start_matches("Create PDF for '")
            .trim_end_matches('\'');
        assert_eq!(shown.chars().count(), LABEL_MAX_FILENAME);
    }
```

with:

```rust
            .trim_start_matches("Create PDF for '")
            .trim_end_matches('\'');
        assert_eq!(cell_width(shown), LABEL_MAX_FILENAME);
    }
```

In `src/tui/palette/command/labels.rs`, replace:

```rust
    fn truncation_keeps_head_ellipsis_and_two_tail_chars() {
        // Deterministic shape: 19-char head + "..." + "md" = 24.
        assert_eq!(
            truncate_label_filename("abcdefghijklmnopqrstuvwxyz.md", 24),
            "abcdefghijklmnopqrs...md"
        );
    }

    #[test]
    fn truncation_always_keeps_the_full_extension() {
        // A 3-char extension survives whole — `mp4`, never `p4`.
        let label = truncate_label_filename("a-really-long-clip-name-here.mp4", 24);
        assert!(label.ends_with("...mp4"), "got: {label}");
        assert_eq!(label.chars().count(), 24);

        // A longer extension (`webp`) is still shown in full.
        let webp = truncate_label_filename("some-long-screenshot-name.webp", 24);
        assert!(webp.ends_with("...webp"), "got: {webp}");

        // No extension → the previous two-char tail behavior.
        let bare = truncate_label_filename("a-really-long-name-without-ext", 24);
        assert!(bare.contains("..."), "got: {bare}");
        assert_eq!(bare.chars().count(), 24);
```

with:

```rust
    fn a_name_in_wide_letters_takes_no_more_cells_than_another() {
        let label = delete_label(&format!("{}.md", "日本語".repeat(6)));
        let shown = label.trim_start_matches("Delete '").trim_end_matches('\'');
        assert!(cell_width(shown) <= LABEL_MAX_FILENAME, "got: {shown}");
        assert!(shown.ends_with("….md"), "got: {shown}");
```

In `src/tui/palette/command/labels.rs`, replace:

```rust
            .to_owned();
        assert_eq!(shown.chars().count(), LABEL_MAX_FILENAME);
```

with:

```rust
            .to_owned();
        assert_eq!(cell_width(&shown), LABEL_MAX_FILENAME);
```

In `src/tui/palette/command/labels.rs`, replace:

```rust
                label.chars().count() <= LABEL_MAX_ROW,
                "{label} is {} chars, over the {LABEL_MAX_ROW}-char row budget",
                label.chars().count()
```

with:

```rust
                cell_width(&label) <= LABEL_MAX_ROW,
                "{label} is {} cells, over the {LABEL_MAX_ROW}-cell row budget",
                cell_width(&label)
```

In `src/tui/palette/command/labels.rs`, replace:

```rust
        assert!(shown.contains("..."), "got: {shown}");
        // Same cap as the Create PDF row (LABEL_MAX_FILENAME).
        assert_eq!(shown.chars().count(), LABEL_MAX_FILENAME);
```

with:

```rust
        assert!(shown.contains("…"), "got: {shown}");
        // Same cap as the Create PDF row (LABEL_MAX_FILENAME).
        assert_eq!(cell_width(&shown), LABEL_MAX_FILENAME);
```

In `src/tui/sync_engine/view/tests.rs`, replace:

```rust
    assert_eq!(shown, format!("⚠ sync retrying: {}…", "x".repeat(60)));
```

with:

```rust
    assert_eq!(shown, format!("⚠ sync retrying: {}…", "x".repeat(59)));
```

- [ ] **Step 2: Watch them fail**

```sh
cargo test --profile fast-test --lib -- width wide wrap_input log_ confirm:: palette tasks::render sync_engine::view
```

Expected: FAIL, 17 tests. The message cursor stands in column 7 instead of 10,
`wrap_input` keeps six wide letters in one row of six cells, and the family is
drawn as three people.

- [ ] **Step 3: Count cells**

In `src/tui/draw_modals.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme};
```

with:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme, cell_width};
```

Keep `mod wrap` and its `wrap_input` re-export. Change the separate
module from the upgrade. Preserve the cases in `wrap_tests.rs` that
exercise the last column and the first glyph on the next line. Use
the toolkit's portable output for comparison, including the sign when
its variation selector is omitted. Keep the stored input intact.

Replace all of `src/tui/draw_modals/wrap.rs` with:

```rust
//! The rows of a text input, measured in terminal cells.

use avandar_tui_kit::widgets::style::{text_to_portable, wrap_ranges};

/// Soft-wrap `text` into display rows no wider than `width` cells, honoring
/// explicit `\n` as hard line breaks and preferring to break between
/// words. The space at a break belongs to neither row, and a word longer
/// than `width` is split. The cursor (always at the end of the buffer in
/// this modal) is the end of the last row. Always returns at least one
/// (possibly empty) row.
pub(crate) fn wrap_input(text: &str, width: usize) -> Vec<String> {
    let width = u16::try_from(width.max(1)).unwrap_or(u16::MAX);
    text.split('\n')
        .flat_map(|line| {
            wrap_ranges(line, width)
                .into_iter()
                .map(|range| text_to_portable(&line[range]).into_owned())
        })
        .collect()
}
```

Run `cargo test --profile fast-test --lib -- wrap_tests:: wrap_input`.
Require the trailing letter, lam-alef, selector and combining-mark
cases to pass along with the cell counts. If a rendering case loses
a letter, stop and resolve the discrepancy before adopting the helper.

In `src/tui/draw_modals.rs`, replace:

```rust
    let last_len = rows.last().map_or(0, |r| r.chars().count());
```

with:

```rust
    let last_width = rows.last().map_or(0, |row| cell_width(row));
```

In `src/tui/draw_modals.rs`, replace:

```rust
        .saturating_add(u16::try_from(last_len).unwrap_or(u16::MAX))
```

with:

```rust
        .saturating_add(u16::try_from(last_width).unwrap_or(u16::MAX))
```

In `src/tui/draw_modals/log_path.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme};
```

with:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme, cell_width, wrap_line};
```

In `src/tui/draw_modals/log_path.rs`, replace:

```rust
    widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap},
```

with:

```rust
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
```

In `src/tui/draw_modals/log_path.rs`, replace:

```rust
/// Width that shows a line of `longest_line_width` on one line, clamped to
```

with:

```rust
/// Width that shows a line of `longest_line_width` cells on one line, clamped to
```

In `src/tui/draw_modals/log_path.rs`, delete:

```rust
fn wrapped_row_count(rows: &[Row], inner_width: u16) -> usize {
    let width = usize::from(inner_width).max(1);
    rows.iter()
        .map(|row| {
            let length = row.text.chars().count();
            length.div_ceil(width).max(1)
        })
        .sum()
}

```

In `src/tui/draw_modals/log_path.rs`, replace:

```rust
        .map(|row| row.text.chars().count())
        .chain(std::iter::once(FOOTER.chars().count()))
```

with:

```rust
        .map(|row| cell_width(&row.text))
        .chain(std::iter::once(cell_width(FOOTER)))
```

In `src/tui/draw_modals/log_path.rs`, replace:

```rust
    let body_height = wrapped_row_count(&rows, inner_width);
    // Two borders, the body, and the footer line.
    let modal_height = u16::try_from(body_height.saturating_add(3))
```

with:

```rust
    let lines: Vec<Line> = rows
        .into_iter()
        .map(|row| Line::from(Span::styled(row.text, row.style)))
        .flat_map(|line| wrap_line(&line, inner_width))
        .collect();
    // Two borders, the body, and the footer line.
    let modal_height = u16::try_from(lines.len().saturating_add(3))
```

In `src/tui/draw_modals/log_path.rs`, replace:

```rust
    let lines: Vec<Line> = rows
        .into_iter()
        .map(|row| Line::from(Span::styled(row.text, row.style)))
        .collect();
    f.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .scroll((scroll, 0)),
        chunks[0],
    );
```

with:

```rust
    f.render_widget(Paragraph::new(lines).scroll((scroll, 0)), chunks[0]);
```

In `src/tui/draw_modals/log_search.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme};
```

with:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme, cell_width};
```

In `src/tui/draw_modals/log_search.rs`, replace:

```rust
        let cursor = u16::try_from(state.query().chars().count())
```

with:

```rust
        let cursor = u16::try_from(cell_width(state.query()))
```

In `src/tui/draw_palette.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme};
```

with:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme, cell_width};
```

In `src/tui/draw_palette.rs`, replace:

```rust
    u16::try_from(value.chars().count()).unwrap_or(u16::MAX)
```

with:

```rust
    u16::try_from(cell_width(value)).unwrap_or(u16::MAX)
```

In `src/tui/draw_help.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme};
```

with:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme, cell_width};
```

In `src/tui/draw_help.rs`, replace:

```rust
        .map(|s| s.keys.chars().count())
```

with:

```rust
        .map(|s| cell_width(s.keys))
```

In `src/tui/draw_help.rs`, replace:

```rust
            let pad = key_w.saturating_sub(s.keys.chars().count());
```

with:

```rust
            let pad = key_w.saturating_sub(cell_width(s.keys));
```

In `src/tui/draw/tasks_panel.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme};
```

with:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme, cell_width};
```

In `src/tui/draw/tasks_panel.rs`, replace:

```rust
            let q_len = u16::try_from(panel.query().chars().count()).unwrap_or(u16::MAX);
```

with:

```rust
            let query_width = u16::try_from(cell_width(panel.query())).unwrap_or(u16::MAX);
```

In `src/tui/draw/tasks_panel.rs`, replace:

```rust
                .saturating_add(q_len)
```

with:

```rust
                .saturating_add(query_width)
```

In `src/tui/palette/command/labels.rs`, replace:

```rust
/// The most characters of a *filename* we show in a contextual palette row
```

with:

```rust
use avandar_tui_kit::widgets::style::{elide_directory, elide_file_name};

/// The most cells of a *filename* we show in a contextual palette row
```

In `src/tui/palette/command/labels.rs`, replace:

```rust
/// The most characters of a *directory path* we show in the `Open dir '…'` row
/// before middle-eliding. A touch wider than a filename because a path packs in
/// more meaning per char (category + trailing segments); the shorter `Open dir`
```

with:

```rust
/// The most cells of a *directory path* we show in the `Open dir '…'` row
/// before middle-eliding. A touch wider than a filename because a path packs in
/// more meaning per cell (category + trailing segments); the shorter `Open dir`
```

In `src/tui/palette/command/labels.rs`, delete:

```rust
/// Shorten a filename to fit a palette row: a head, an ellipsis, and a tail
/// that is always the **full extension** (e.g. `…mp4`, never `…p4`), so the
/// file type stays legible. Names without a usable extension keep the last two
/// chars, e.g. `really-long-note-name-here.md` → `really-long-note-h...md`.
fn truncate_label_filename(name: &str, max: usize) -> String {
    const ELLIPSIS: &str = "...";
    const DEFAULT_TAIL: usize = 2;
    let count = name.chars().count();
    if count <= max {
        return name.to_owned();
    }
    // Keep the whole extension as the tail, as long as a non-empty head still
    // fits after it; otherwise fall back to the last two chars.
    let tail_len = file_extension(name)
        .map(|ext| ext.chars().count())
        .filter(|&ext| ext + ELLIPSIS.len() < max)
        .unwrap_or(DEFAULT_TAIL)
        .max(DEFAULT_TAIL);
    let head_len = max.saturating_sub(ELLIPSIS.len() + tail_len);
    let head: String = name.chars().take(head_len).collect();
    let tail: String = name.chars().skip(count - tail_len).collect();
    format!("{head}{ELLIPSIS}{tail}")
}

/// The file extension (the chars after the last `.`), or `None` for a name with
/// no dot, a leading-dot dotfile (`.bashrc`), or a trailing dot (`name.`).
fn file_extension(name: &str) -> Option<&str> {
    name.rfind('.')
        .filter(|&dot| dot > 0)
        .map(|dot| &name[dot + 1..])
        .filter(|ext| !ext.is_empty())
}

/// Shorten a bucket-relative directory path to fit a palette row. Unlike a
/// filename (elided head + tail), a path keeps its leading **category**
/// segment (`projects`/`areas`/`resources`/`archive`) and drops the *middle*,
/// so the tail — the parts nearest the entry — stays readable, e.g.
/// `resources/a/b/c/final/parts` → `resources/.../final/parts`.
///
/// When over `max`, the head is `<category>/...` and the tail is as many of
/// the path's trailing chars as fit (pure char-count, so a cut can land
/// mid-segment). A single-segment path that overflows falls back to the
/// filename-style head+tail elision.
fn truncate_label_dir(rel: &str, max: usize) -> String {
    const MID: &str = "/...";
    if rel.chars().count() <= max {
        return rel.to_owned();
    }
    let Some(slash) = rel.find('/') else {
        return truncate_label_filename(rel, max);
    };
    let category = &rel[..slash];
    // `rest` leads with '/', so `<category>` + `/...` + `<rest tail>` reads as
    // `category/.../tail` when the tail happens to start at a separator.
    let rest = &rel[slash..];
    let prefix = category.chars().count() + MID.chars().count();
    let budget = max.saturating_sub(prefix);
    let rest_count = rest.chars().count();
    let tail: String = rest
        .chars()
        .skip(rest_count.saturating_sub(budget))
        .collect();
    format!("{category}{MID}{tail}")
}

```

In `src/tui/palette/command/labels.rs`, replace:

```rust
        "Create PDF for '{}'",
        truncate_label_filename(filename, LABEL_MAX_FILENAME)
```

with:

```rust
        "Create PDF for '{}'",
        elide_file_name(filename, LABEL_MAX_FILENAME)
```

In `src/tui/palette/command/labels.rs`, replace:

```rust
        "Open file '{}'",
        truncate_label_filename(filename, LABEL_MAX_FILENAME)
```

with:

```rust
        "Open file '{}'",
        elide_file_name(filename, LABEL_MAX_FILENAME)
```

In `src/tui/palette/command/labels.rs`, replace:

```rust
    format!("Open dir '{}'", truncate_label_dir(rel_dir, LABEL_MAX_DIR))
```

with:

```rust
    format!("Open dir '{}'", elide_directory(rel_dir, LABEL_MAX_DIR))
```

In `src/tui/palette/command/labels.rs`, replace:

```rust
        truncate_label_filename(name, LABEL_MAX_FILENAME)
```

with:

```rust
        elide_file_name(name, LABEL_MAX_FILENAME)
```

In `src/tui/palette/command/labels.rs`, replace:

```rust
        "Reveal '{}' in Finder",
        truncate_label_dir(rel_dir, LABEL_MAX_DIR)
```

with:

```rust
        "Reveal '{}' in Finder",
        elide_directory(rel_dir, LABEL_MAX_DIR)
```

In `src/tui/palette/command/labels.rs`, replace:

```rust
        "Copy path to '{}'",
        truncate_label_filename(filename, LABEL_MAX_FILENAME)
```

with:

```rust
        "Copy path to '{}'",
        elide_file_name(filename, LABEL_MAX_FILENAME)
```

In `src/tui/palette/command/labels.rs`, replace:

```rust
    format!(
        "Copy path to '{}'",
        truncate_label_dir(rel_dir, LABEL_MAX_DIR)
    )
```

with:

```rust
    format!("Copy path to '{}'", elide_directory(rel_dir, LABEL_MAX_DIR))
```

In `src/tui/palette/command/labels.rs`, replace:

```rust
    format!(
        "Delete '{}'",
        truncate_label_filename(filename, LABEL_MAX_FILENAME)
    )
```

with:

```rust
    format!("Delete '{}'", elide_file_name(filename, LABEL_MAX_FILENAME))
```

In `src/tui/palette/command/labels.rs`, replace:

```rust
    format!(
        "Share '{}'",
        truncate_label_filename(filename, LABEL_MAX_FILENAME)
    )
```

with:

```rust
    format!("Share '{}'", elide_file_name(filename, LABEL_MAX_FILENAME))
```

In `src/tui/palette/command/labels.rs`, replace:

```rust
        "Protect '{}' from sync",
        truncate_label_filename(filename, LABEL_MAX_FILENAME)
```

with:

```rust
        "Protect '{}' from sync",
        elide_file_name(filename, LABEL_MAX_FILENAME)
```

In `src/tui/palette/command/labels.rs`, replace:

```rust
        "Stop protecting '{}'",
        truncate_label_filename(filename, LABEL_MAX_FILENAME)
```

with:

```rust
        "Stop protecting '{}'",
        elide_file_name(filename, LABEL_MAX_FILENAME)
```

In `src/tui/state/tasks.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::Theme;
```

with:

```rust
use avandar_tui_kit::widgets::style::{Theme, line_to_portable};
```

In `src/tui/state/tasks.rs`, replace:

```rust
        self.body_lines = lines;
```

with:

```rust
        self.body_lines = lines.iter().map(line_to_portable).collect();
```

In `src/tui/sync_engine/view.rs`, replace:

```rust
use std::time::Duration;

```

with:

```rust
use std::borrow::Cow;
use std::time::Duration;

use avandar_tui_kit::widgets::style::truncate_to_width;
```

In `src/tui/sync_engine/view.rs`, replace:

```rust
/// How many characters of a backoff error the footer shows.
```

with:

```rust
/// How many cells of a backoff error the footer shows.
```

In `src/tui/sync_engine/view.rs`, replace:

```rust
/// The first line of `error`, cut to [`ERROR_SHOWN`] characters.
fn short_error(error: &str) -> String {
    let line = error.lines().next().unwrap_or_default().trim();
    if line.chars().count() > ERROR_SHOWN {
        let shown: String = line.chars().take(ERROR_SHOWN).collect();
        format!("{shown}…")
    } else {
        line.to_owned()
    }
```

with:

```rust
/// The first line of `error`, cut to [`ERROR_SHOWN`] cells.
fn short_error(error: &str) -> Cow<'_, str> {
    let line = error.lines().next().unwrap_or_default().trim();
    truncate_to_width(line, ERROR_SHOWN)
```

In `src/confirm.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme};
```

with:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme, cell_width, text_to_portable};
```

In `src/confirm.rs`, replace:

```rust

    // Grow to fit the question, clamped to the available area.
    let width = u16::try_from(question.chars().count() + 4)
```

with:

```rust
    let question = text_to_portable(&question);

    // Grow to fit the question, clamped to the available area.
    let width = u16::try_from(cell_width(&question) + 4)
```

In `src/tasks/render/chrome.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme};
```

with:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme, cell_width};
```

In `src/tasks/render/chrome.rs`, replace:

```rust
    let tail_w = tail.chars().count() + 1; // + leading space
```

with:

```rust
    let tail_w = cell_width(tail) + 1; // + leading space
```

In `src/tasks/render/chrome.rs`, replace:

```rust
        used += chip.chars().count();
```

with:

```rust
        used += cell_width(&chip);
```

In `src/tasks/render/chrome.rs`, replace:

```rust
        let chunk_w = s.keys.chars().count() + 1 + s.label.chars().count() + 3;
```

with:

```rust
        let chunk_w = cell_width(s.keys) + 1 + cell_width(s.label) + 3;
```

In `src/tasks/render/style.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme};
```

with:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme, truncate_to_width};
```

In `src/tasks/render/style.rs`, replace:

```rust
#[must_use]
pub fn truncate(s: &str, max: usize) -> String {
    let flat: String = s.chars().map(|c| if c == '\n' { ' ' } else { c }).collect();
    if flat.chars().count() <= max {
        return flat;
    }
    let mut out: String = flat.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
```

with:

```rust
/// `text` on one row, cut to `width` cells.
#[must_use]
pub fn truncate(text: &str, width: usize) -> String {
    truncate_to_width(&text.replace('\n', " "), width).into_owned()
```

- [ ] **Step 4: Watch them pass**

```sh
cargo test --profile fast-test --lib -- width wide wrap_input log_ confirm:: palette tasks::render sync_engine::view
rg -n 'chars\(\)\.count\(\)' src/tui src/tasks/render src/confirm.rs
```

Expected: PASS. `rg` finds tests only.

- [ ] **Step 5: Bring the docs along**

In `docs/decisions.md`, replace:

```markdown

## Why launch bundle cleanup and grants pin `(dev, ino, uid)` via descriptor-confined `openat` (`0.122.56`)
```

with:

```markdown

## Why text is measured in cells

brain counted characters where it needed columns, so a name in Japanese was cut in
the middle of a box, and the cursor stood inside wide text. Every width, cut and
wrap now comes from the toolkit, which counts the cells ratatui gives a text.

Terminals do not agree on every sequence. A family emoji is one picture in some
and three in others, and the rest of the row moves with it. A view therefore
draws such a sequence in a plainer form: a family as its first person. What is
stored, edited and copied stays whole.

A row of a message breaks at a space, and that space is in neither row. It is
still in the message.

## Why launch bundle cleanup and grants pin `(dev, ino, uid)` via descriptor-confined `openat` (`0.122.56`)
```

In `docs/features.md`, replace:

```markdown
(`Create PDF for 'really-long-na...md'`), while a directory keeps its bucket
category and drops the middle (`resources/.../final/parts`).
```

with:

```markdown
(`Create PDF for 'really-long-note-nam….md'`), while a directory keeps its bucket
category and drops the middle (`resources/…/final/parts`).
```

In `docs/testing.md`, replace:

```markdown
  is undone is the toolkit's to test. None opens the terminal the tests run in.
```

with:

```markdown
  is undone is the toolkit's to test. None opens the terminal the tests run in.
- **Text that is not one cell per character.** `app_brain/tests/width.rs` draws
  whole frames with a joined emoji and with a wide query, and the tests of each
  modal check its size and its cursor with wide letters. How many cells a text
  takes is the toolkit's to know and to test.
```

In `docs/testing.md`, replace:

```markdown
  `truncate_label_filename` / `LABEL_MAX_FILENAME` elision that keeps one long
  name from stretching the modal.
```

with:

```markdown
  `LABEL_MAX_FILENAME` elision that keeps one long name from stretching the
  modal.
```

- [ ] **Step 6: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add -A Cargo.toml Cargo.lock src docs
git commit -m "fix: measure text in cells (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 4: What brain prints uses the same roles

**Files:** Create `tests/printed_colors.rs`. Change `src/theme.rs`,
`tests/color_boundary.rs`, `docs/rules/terminal-output.md`, `docs/testing.md`.

On a terminal the codes stay as they are, and the tests pin them first. One thing
changes: an empty `NO_COLOR` counts as none, as in the full-screen views.

- [ ] **Step 1: Pin the codes**

In `src/theme.rs`, replace:

```rust
        assert_eq!(t.success("ok"), "\x1b[92mok\x1b[0m");
        assert_eq!(t.error("no"), "\x1b[91mno\x1b[0m");
        assert_eq!(t.accent("key"), "\x1b[96mkey\x1b[0m");
        assert_eq!(t.heading("Title"), "\x1b[1;95mTitle\x1b[0m");
```

with:

```rust
        for (shown, code) in [
            (t.heading("x"), "1;95"),
            (t.accent("x"), "96"),
            (t.value("x"), "97"),
            (t.muted("x"), "90"),
            (t.success("x"), "92"),
            (t.warning("x"), "93"),
            (t.error("x"), "91"),
            (t.info("x"), "94"),
            (t.prompt("x"), "1;96"),
        ] {
            assert_eq!(shown, format!("\x1b[{code}mx\x1b[0m"));
        }
```

In `tests/color_boundary.rs`, replace:

```rust
/// has, and what an agent is told its terminal looks like.
const COLOR_FILES: [&str; 3] = [
```

with:

```rust
/// has, what an agent is told its terminal looks like, and the escape codes of
/// what brain prints.
const COLOR_FILES: [&str; 4] = [
```

In `tests/color_boundary.rs`, replace:

```rust
    "src/tasks/render/style.rs",
```

with:

```rust
    "src/tasks/render/style.rs",
    "src/theme.rs",
```

Create `tests/printed_colors.rs`:

```rust
//! What a command prints is colored for a dark terminal. It asks the terminal
//! nothing and leaves what is typed ahead to the shell.

use std::io::Read as _;
use std::io::Write as _;

use portable_pty::{CommandBuilder, PtySize, native_pty_system};

/// What stands on the terminal after `brain server status` and the line that
/// was typed while it ran. `redirection` is for the shell.
fn print_on_a_terminal(no_color: Option<&str>, redirection: &str) -> String {
    let home = tempfile::tempdir().expect("a home");
    let pair = native_pty_system()
        .openpty(PtySize::default())
        .expect("open a pseudo-terminal");
    let mut writer = pair.master.take_writer().expect("type");
    writer.write_all(b"typed ahead\n").expect("type a line");

    let mut command = CommandBuilder::new("/bin/sh");
    let script =
        format!("\"$BRAIN\" server status {redirection}; read -r line; echo \"left: $line\"");
    command.args(["-c", script.as_str()]);
    command.env("BRAIN", env!("CARGO_BIN_EXE_brain"));
    command.env("HOME", home.path());
    command.env("XDG_CONFIG_HOME", home.path().join("config"));
    command.env_remove("NO_COLOR");
    if let Some(value) = no_color {
        command.env("NO_COLOR", value);
    }
    let mut child = pair.slave.spawn_command(command).expect("start a shell");
    drop(pair.slave);

    let mut output = Vec::new();
    let mut reader = pair.master.try_clone_reader().expect("read the terminal");
    let mut chunk = [0_u8; 4096];
    while let Ok(count @ 1..) = reader.read(&mut chunk) {
        output.extend_from_slice(&chunk[..count]);
    }
    assert!(child.wait().expect("the shell ends").success());
    String::from_utf8_lossy(&output).into_owned()
}

#[test]
fn a_printed_line_asks_nothing_and_leaves_what_is_typed_ahead() {
    let output = print_on_a_terminal(None, "");
    assert!(
        output.contains("\x1b[90mbrain server is not running\x1b[0m"),
        "{output:?}"
    );
    assert!(!output.contains("\x1b]"), "{output:?}");
    assert!(output.contains("left: typed ahead"), "{output:?}");
}

#[test]
fn without_a_terminal_for_errors_a_printed_line_is_plain() {
    let output = print_on_a_terminal(None, "2>/dev/null");
    assert!(
        output.contains("\nbrain server is not running\r"),
        "{output:?}"
    );
    assert!(!output.contains('\x1b'), "{output:?}");
}

#[test]
fn only_a_text_in_no_color_makes_a_printed_line_plain() {
    assert!(print_on_a_terminal(Some(""), "").contains("\x1b[90m"));
    assert!(!print_on_a_terminal(Some("0"), "").contains('\x1b'));
}
```

- [ ] **Step 2: See which one fails**

```sh
cargo test --profile fast-test --lib theme::tests
cargo test --profile fast-test --no-fail-fast --test color_boundary --test printed_colors
```

Expected: the first PASS, for these are today's codes. The second FAIL, one of
each: the list of `color_boundary` has `src/theme.rs` only on the right, and
`only_a_text_in_no_color_makes_a_printed_line_plain` finds a plain line for an
empty `NO_COLOR`.

- [ ] **Step 3: Take the look from the toolkit**

In `src/theme.rs`, replace:

```rust
//! `accent`, `value`, `muted`, `success`, `warning`, `error`, `info`, `prompt`)
//! each map to an ANSI SGR code. Colors are chosen for **dark terminals** (the
//! assumed default — see AGENTS.md "Aesthetics"): bright, high-contrast variants,
//! never a dark foreground on a dark background. The [`Theme`] struct makes adding
//! a light (or other) theme a matter of swapping the code table; [`Theme::active`]
//! picks the theme today (always dark: terminals don't reliably expose a
//! light/dark token) and bakes in whether color is emitted at all.
```

with:

```rust
//! `accent`, `value`, `muted`, `success`, `warning`, `error`, `info`, `prompt`).
//! Each is a role of the toolkit's theme, so a printed line and a full screen
//! mean the same by it. A command that prints does not ask the terminal for its
//! background, so these are always the colors for **dark terminals**: bright,
//! high-contrast variants, never a dark foreground on a dark background.
```

In `src/theme.rs`, replace:

```rust
/// A palette: one ANSI SGR **body** per semantic role (e.g. `"96"` = bright
/// cyan), plus whether color is emitted. [`Theme::paint`] wraps a body with the
/// CSI prefix and reset.
```

with:

```rust
use avandar_tui_kit::term::environment::is_color_disabled;
use avandar_tui_kit::widgets::style::{self, Palette, Role};
use ratatui::style::{Color, Modifier, Style};

/// The look of what brain prints, and whether color is emitted at all.
```

In `src/theme.rs`, delete:

```rust
    heading_code: &'static str,
    accent_code: &'static str,
    value_code: &'static str,
    muted_code: &'static str,
    success_code: &'static str,
    warning_code: &'static str,
    error_code: &'static str,
    info_code: &'static str,
    prompt_code: &'static str,
```

In `src/theme.rs`, replace:

```rust
        Self {
            color,
            heading_code: "1;95", // bold bright magenta
            accent_code: "96",    // bright cyan: keys, commands, labels
            value_code: "97",     // bright white: values / emphasis
            muted_code: "90",     // gray: hints, secondary text
            success_code: "92",   // bright green
            warning_code: "93",   // bright yellow
            error_code: "91",     // bright red
            info_code: "94",      // bright blue (plain "34" is too dark on dark)
            prompt_code: "1;96",  // bold bright cyan: interactive prompts
        }
    }

    /// The active theme with color auto-detected. Dark for now; a future light
    /// theme would be chosen here.
```

with:

```rust
        Self { color }
    }

    /// The active theme with color auto-detected.
```

In `src/theme.rs`, replace:

```rust
    fn paint(self, code: &str, s: &str) -> String {
        if self.color && !code.is_empty() {
```

with:

```rust
    fn paint(self, role: Role, s: &str) -> String {
        if self.color {
            let code = style_to_sgr(style::Theme::from_palette(Palette::Dark).style(role));
```

In `src/theme.rs`, replace:

```rust
        self.paint(self.heading_code, s)
```

with:

```rust
        self.paint(Role::Heading, s)
```

In `src/theme.rs`, replace:

```rust
        self.paint(self.accent_code, s)
```

with:

```rust
        self.paint(Role::Accent, s)
```

In `src/theme.rs`, replace:

```rust
        self.paint(self.value_code, s)
```

with:

```rust
        self.paint(Role::Value, s)
```

In `src/theme.rs`, replace:

```rust
        self.paint(self.muted_code, s)
```

with:

```rust
        self.paint(Role::Muted, s)
```

In `src/theme.rs`, replace:

```rust
        self.paint(self.success_code, s)
```

with:

```rust
        self.paint(Role::Success, s)
```

In `src/theme.rs`, replace:

```rust
        self.paint(self.warning_code, s)
```

with:

```rust
        self.paint(Role::Warning, s)
```

In `src/theme.rs`, replace:

```rust
        self.paint(self.error_code, s)
```

with:

```rust
        self.paint(Role::Error, s)
```

In `src/theme.rs`, replace:

```rust
        self.paint(self.info_code, s)
```

with:

```rust
        self.paint(Role::Info, s)
```

In `src/theme.rs`, replace:

```rust
        self.paint(self.prompt_code, s)
```

with:

```rust
        self.paint(Role::Prompt, s)
    }
}

/// The SGR parameters of a role's style: bold, then the color. On a dark
/// terminal a role has one of the eight bright colors.
fn style_to_sgr(style: Style) -> String {
    let color = match style.fg {
        Some(Color::DarkGray) => "90",
        Some(Color::LightRed) => "91",
        Some(Color::LightGreen) => "92",
        Some(Color::LightYellow) => "93",
        Some(Color::LightBlue) => "94",
        Some(Color::LightMagenta) => "95",
        Some(Color::LightCyan) => "96",
        Some(Color::White) => "97",
        _ => "39",
    };
    if style.add_modifier.contains(Modifier::BOLD) {
        format!("1;{color}")
    } else {
        color.to_owned()
```

In `src/theme.rs`, replace:

```rust
    std::io::stderr().is_terminal() && std::env::var_os("NO_COLOR").is_none()
```

with:

```rust
    std::io::stderr().is_terminal() && !is_color_disabled(std::env::var_os("NO_COLOR").as_deref())
```

- [ ] **Step 4: Watch both pass**

Run the two commands of Step 2 again. Expected: PASS.

- [ ] **Step 5: Bring the rule along**

In `docs/rules/terminal-output.md`, replace:

```markdown
Keep ANSI codes and theme selection inside `Theme`. Assume dark terminals
and use bright, high-contrast colors. The contrast test guards against
dark foregrounds such as plain blue `34`. Choose future palettes in
`Theme::active()`.

Color turns off when stderr is not a TTY or `NO_COLOR` is set. Use
`Theme::dark(false)` in tests that assert plain text.
```

with:

```markdown
Keep printed colors in `Theme`. Commands that print use the shared dark
palette without querying the terminal. The contrast test guards against dark
foregrounds such as plain blue `34`. Disable color when stderr is redirected
or `NO_COLOR` is nonempty. Use `Theme::dark(false)` to test plain text.

Full-screen views use the roles that [the renderer](../../src/render/theme.rs)
selects for the terminal background. [The color boundary test](../../tests/color_boundary.rs)
lists the files that may choose colors directly.
```

In `docs/testing.md`, replace:

```markdown
  name a color.
```

with:

```markdown
  name a color.
  `tests/printed_colors.rs` runs the binary on a terminal of its own: a printed
  line asks nothing and leaves what was typed ahead to the shell.
```

- [ ] **Step 6: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add Cargo.toml Cargo.lock src/theme.rs tests docs
git commit -m "refactor: print with the shared roles (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 5: Finish

**Files:** none.

- [ ] **Step 1: Check what is left**

```sh
rg -n 'oklab|SELECTED_BG|ACCENT_(PURPLE|CYAN|YELLOW|GREEN|RED)|TEXT_(PRIMARY|DIM|VERY_DIM)|truncate_label' src tests
cargo tree -d --depth 0 -e normal | grep -E '^(ratatui|crossterm) '
```

Expected: nothing from both. `docs/` still names the old file in dated change logs,
which stay.

- [ ] **Step 2: Run the repository's checks, once**

```sh
cargo clippy --release --all-targets -- -D warnings
cargo test --profile fast-test
python3 -B -m unittest discover -s tests/fixtures/m1
```

Expected: all succeed. Fix what they report, then run them again.

- [ ] **Step 3: Run the live matrices**

They drive the whole shell with real agent programs against local model servers
in throwaway homes, with no signed-in session. Read "The milestone gate" in
brain's `docs/testing.md` first. `$SUPPORTED` is a directory outside the
repository that holds a `claude` (2.1.345 or later) and a `codex` (0.178.0 or
later) program, and `$RESULTS` one for the reports.

```sh
cargo build --release --locked --bin brain --example m2_screen
cargo build --profile fast-test --locked --bin brain --features test-leases --target-dir target/test-leases
python3 -B scripts/check_m1_trust.py --matrix all --brain target/release/brain \
  --lease-brain target/test-leases/fast-test/brain \
  --supported-dir "$SUPPORTED" --results "$RESULTS/toolkit-style-m1.jsonl"
python3 -B scripts/check_m2_sessions.py --matrix all --brain target/release/brain \
  --lease-brain target/test-leases/fast-test/brain \
  --supported-dir "$SUPPORTED" --results "$RESULTS/toolkit-style-m2.jsonl"
```

Expected: every case `PASS`. For one flaky case, `--cases <name>` runs it alone.

- [ ] **Step 4: Needs a person: look at it once**

This holds nothing back. Someone whose agents are signed in opens brain in iTerm2
and once more inside tmux, with `target/release/brain -w <workspace>`, and

- opens it on a light profile: tasks, search, tree, help and the palette are easy
  to read, and priorities have the colors they know;
- opens it on a dark profile: it looks as it did;
- types a message with wide letters: the cursor stands after them.

- [ ] **Step 5: Push**

```sh
git push -u origin HEAD
git log --oneline origin/main..HEAD
```

Expected: four commits, each with its version. The repository has no CI
workflow, so Steps 2 and 3 are the checks.

Landing means every view of brain names roles and counts cells with the toolkit,
and `m13-brain-layout` can put the toolkit's frames, splits and tabs under it.
