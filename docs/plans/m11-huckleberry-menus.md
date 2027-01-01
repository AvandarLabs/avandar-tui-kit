# `m11-huckleberry-menus` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** huckleberry-cli's menus are data for the toolkit's `MenuState`, which
holds the open ones and draws them, and those that follow the command line come
from its definition.

**Architecture:** `src/interactive/catalog.rs` gives one `MenuSet` with the
app's ids and actions. `src/tui/state.rs` holds a `MenuState` over it, hands it
the shell's motions, and turns a chosen action into an `Intent`.

**Tech Stack:** Rust edition 2024, ratatui 0.30, clap 4, and `avandar-tui-kit`
with features `charts`, `clap`, `document`, `tasks`, `term`, `tokio` and
`widgets`, from one commit.

**Repository:** `jpsyx/huckleberry-cli`, from the branch `feat/toolkit`. Every
path is relative to that repository.

**Specs:** [roadmap, M11](../specs/roadmap.md#m11-widgets-pick-and-tree),
[menus](../specs/avandar-tui-widgets.md#menus),
[menus from a command definition](../specs/avandar-tui-widgets.md#menus-from-a-command-definition)
and [the adoption](../specs/avandar-tui-widgets.md#huckleberry-cli).

---

## Before you start

| Needs | Command | Expected |
| --- | --- | --- |
| `m10-huckleberry-frame`, on `feat/toolkit` | `git fetch origin && git show origin/feat/toolkit:src/theme/border.rs \| grep -c "Panel::new"` | `1` or more |
| `m11-pick`, on the toolkit's `main` | `curl -fsSL https://raw.githubusercontent.com/AvandarLabs/avandar-tui-kit/main/crates/avandar-tui-widgets/src/pick/mod.rs \| grep -E "clap_leaf_paths\|MenuState"` | Two lines or more |
| The app passes at its base | `git switch -c feat/toolkit-menus origin/feat/toolkit && cargo test --locked` | 1,499 tests pass |
| The build from before the change | `cargo build && mkdir -p "$BEFORE" && cp target/debug/huckleberry-cli "$BEFORE/"`, after `export BEFORE="$(mktemp -d)"` | The copy is there, outside this repository |

If this is the first update to include ATK-56 or ATK-63, review each
changed curve before any app edits.
After saving `BEFORE` and before Task 1, run the
[chart pin check](README.md#checking-a-new-chart-pin). Keep `TOOLKIT_REV`
and the new `BEFORE` for the rest of this plan. Finish must still report
`0 different` against the build with only the pin changed.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `widgets::pick` has the items under [Consumes](#consumes) | `cargo doc -p avandar-tui-widgets --all-features --no-deps` in the toolkit, then the page of `pick` | Import from the module that holds it. A missing item is a toolkit change: stop and say so. |
| `App::apply` in `src/tui/state.rs` takes a motion and the rows that fit | `grep -n "pub fn apply" src/tui/state.rs` | Without the second argument, leave out the step that takes it from the tests. |
| `panel_block` in `src/tui/draw/mod.rs` takes the app and a width | `grep -n -A1 "fn panel_block" src/tui/draw/mod.rs` | It comes with `m10-huckleberry-frame`: use what is there. |

## Interfaces

### Consumes

```rust
// avandar_tui_kit::widgets::pick
pub struct Menu<I, A> { pub id: I, pub name: String, pub rows: Vec<MenuRow<I, A>> }
pub struct MenuRow<I, A> { pub label: String, pub destination: MenuDestination<I, A>, pub note: Option<String> }
pub enum MenuDestination<I, A> { Submenu(I), Action(A) }
pub enum MenuOutcome<I, A> { Ignored, Consumed, Opened(I), Closed(I), Chosen(A) }

impl<I, A> MenuRow<I, A> {
    pub fn submenu(label: impl Into<String>, id: I) -> Self;
    pub fn action(label: impl Into<String>, action: A) -> Self;
}

impl<I: Clone + Eq, A: Clone> MenuSet<I, A> {
    pub const fn new(home: Menu<I, A>) -> Self;
    pub fn with_menu(self, menu: Menu<I, A>) -> Self;
    pub fn menu(&self, id: &I) -> Option<&Menu<I, A>>;
    pub fn missing_submenus(&self) -> Vec<I>;
}

impl<I: Clone + Eq, A: Clone> MenuState<I, A> {
    pub fn new(menus: MenuSet<I, A>) -> Self;
    pub fn open_menu(&self) -> &Menu<I, A>;
    pub fn breadcrumb(&self) -> Vec<&str>;
    pub fn close(&mut self) -> bool;
    pub fn go_home(&mut self);
    pub const fn highlighted_row(&self) -> Option<usize>;
    pub fn apply(&mut self, motion: Motion) -> MenuOutcome<I, A>;
    pub fn record_size(&mut self, size: Size);
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
}

pub fn clap_subcommands<'a>(command: &'a Command, path: &[&str]) -> Result<Vec<ClapSubcommand<'a>>, WidgetsError>;
pub fn clap_leaf_paths(command: &Command) -> Vec<Vec<String>>;

// avandar_tui_kit::widgets::command
pub enum Motion { Up(u16), Down(u16), Start, End, Open, Back, Numbered(u16), /* and more */ }
```

### Produces

```rust
// src/interactive/catalog.rs
pub enum MenuAction { Command(CommandPath), Back, Help, Version }
pub fn menus() -> MenuSet<MenuId, MenuAction>;

// src/theme/list.rs
impl Theme {
    pub fn with_values(self, lines: Vec<Line<'static>>) -> Vec<Line<'static>>;
}

// src/tui/state.rs
pub struct App { pub menus: MenuState<MenuId, MenuAction>, /* the rest as it was */ }
impl App {
    pub fn rows(&self) -> &[MenuRow<MenuId, MenuAction>];
    pub fn apply(&mut self, motion: Motion) -> Intent;
}

// src/tui/input.rs
pub fn route_with_draft(app: &mut App, job: Option<&mut Job>, suspended: &mut Option<Forms>, input: Input, now: f64) -> Intent;
pub fn route(app: &mut App, job: Option<&mut Job>, input: Input, now: f64) -> Intent;
```

`catalog::{MenuId, title, metadata, command_paths, CommandPath}` and
`App::{menu, title, breadcrumb, cursor}` keep their signatures. Gone:
`catalog::{MenuTarget, MenuEntry, entries}`, `state::Row`, `App::top` and
`draw::viewport`. `Shell::draw` and `draw_with` return nothing.

## Files

No file is deleted: what goes leaves files that stay.

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `Cargo.toml`, `Cargo.lock` | change | The feature `clap`, and the toolkit's current commit |
| `src/interactive/catalog.rs` | change | Every menu as data, and the commands they reach |
| `src/theme/list.rs`, `src/theme.rs` | create, change | The look of a label in a list of the toolkit |
| `src/tui/state.rs` | change | The open menus, and what a chosen action asks for |
| `src/tui/draw/menu.rs`, `src/tui/draw/mod.rs` | change | The menu in its panel |
| `src/tui/input.rs`, `src/tui/shell.rs`, `src/tui/mod.rs` | change | No row count on its way to the state |
| `src/tui/job.rs`, `tests/interactive_catalog.rs`, `tests/tui_shell.rs`, `tests/version_modal.rs`, `tests/pump_cli.rs`, `tests/form_lifecycle.rs`, `tests/support/prompt_driver.rs` | change | Their tests |
| `docs/architecture.md`, `docs/tui.md`, `docs/decisions.md` | change | Whose the menus are |

What this slice covers of [the inventory](../inventory/huckleberry-cli.md):

| Entry | Where it goes |
| --- | --- |
| Menu stack with drill-down and breadcrumb | `MenuState` |
| Menu tree bound to clap | `MenuSet`, `clap_subcommands` and `clap_leaf_paths`. The menus and their labels stay here. |
| Menu renderer | `MenuState::to_lines` |
| Help browser and pager | Its menu of commands stays a prompt until `m11-huckleberry-select` |

## Rules for this slice

- **Menus only.** Prompts and listings keep their own rows.
- **The order, the labels and the Back row stay.** Back is an action of the
  app's. Home has none, and `Back` at Home does nothing.
- **A test compares the menus with clap's definition**: every command is
  reached from a menu but `now` and `summary`, which the shell always shows.
- **A submenu remembers its row**, also after Escape.
- **Refreshing never moves the cursor.**
- **A dark terminal looks the same.** A label is a value, as it was. Only the
  chevron moves, to the edge of the panel, and has the color of its label.
- **The row under the cursor has the band of the shared palette**, from its
  marker to the edge: bold and bright white on a dark background, as today,
  shaded on a light one, and reversed where the terminal did not say or where
  there is no color. Only the first is bold. The app assumes a dark background
  until `m4-huckleberry-background`, so the tests make the other themes
  themselves, and one changes the theme between two frames as a late answer
  will.

---

### Task 1: The menus

**Files:**

- Create and test: `src/theme/list.rs`
- Change: `Cargo.toml`, `Cargo.lock`, `src/interactive/catalog.rs`,
  `src/theme.rs`, `src/tui/state.rs`, `src/tui/draw/menu.rs`,
  `src/tui/shell.rs`, `src/tui/mod.rs`
- Change and test: `src/tui/draw/mod.rs`, `src/tui/input.rs`
- Test: `src/tui/job.rs`, `tests/interactive_catalog.rs`,
  `tests/tui_shell.rs`, `tests/version_modal.rs`, `tests/pump_cli.rs`,
  `tests/form_lifecycle.rs`, `tests/support/prompt_driver.rs`

- [ ] **Step 1: Turn on `clap`**

Run:

```sh
perl -pi -e 's/features = \["charts", "document"/features = ["charts", "clap", "document"/ if /^avandar-tui-kit = /' Cargo.toml
grep '^avandar-tui-kit = ' Cargo.toml | grep -F "${TOOLKIT_REV:?check the pin before Task 1}" || exit 1
cargo check
git diff --stat
```

Expected: `Cargo.toml` and `Cargo.lock` changed. `git diff Cargo.lock` adds
`clap`, which the app already has, to `avandar-tui-widgets`, and moves no
package that is not the toolkit's.

- [ ] **Step 2: Take the row count out of the tests**

A menu learns how many rows fit when it is drawn, so no test passes that on.

Run:

```sh
perl -0pi -e 's/, (?:HEIGHT|4|20)\)/)/g; s/^const HEIGHT: usize = 20;\n\n//m' tests/tui_shell.rs
perl -0pi -e 's/, 20\)/)/g' tests/version_modal.rs tests/pump_cli.rs
perl -0pi -e 's/(modifiers\)\),\n +)20,\n +/$1/g' tests/form_lifecycle.rs
perl -0pi -e 's/let height = (shell\.draw_with)/$1/; s/(app\.apply\(motion), height\)/$1)/' tests/support/prompt_driver.rs
```

Expected: no output. `grep -rnE "HEIGHT|apply\(.*, (4|20)\)" tests/tui_shell.rs
tests/version_modal.rs tests/pump_cli.rs` prints nothing. The last file is the
program that the app's journeys drive. Cargo does not build it, so a leftover
there shows only in step 2 of the last task.

- [ ] **Step 3: Write the failing tests**

Create `src/theme/list.rs`:

```rust
//! The rows of a list, as the parts of `avandar-tui-kit` draw them.
//!
//! A label has no look of its own there. In this tool it is a value, like the
//! text of every other row.

#[cfg(test)]
mod tests {
    use ratatui::text::Span;

    use super::*;

    #[test]
    fn only_a_text_without_a_look_becomes_a_value() {
        for theme in [Theme::dark(true), Theme::from_background(None, true)] {
            let muted = theme.style(Tone::Muted);
            let row = Line::from(vec![Span::styled("1. ", muted), Span::raw("Log a feed")]);
            let hint = Line::styled("the keys", muted);
            let value = Span::styled("Log a feed", theme.style(Tone::Value));
            assert_eq!(
                theme.with_values(vec![row, hint.clone()]),
                [Line::from(vec![Span::styled("1. ", muted), value]), hint]
            );
        }
    }
}
```

In `src/theme.rs`, replace:

```rust
mod border;
```

with:

```rust
mod border;
mod list;
```

In `tests/interactive_catalog.rs`, replace:

```rust
use app::interactive::{catalog, draft::CommandDraft, session::SessionOptions};
```

with:

```rust
use app::interactive::catalog::{self, MenuAction, MenuId};
use app::interactive::{draft::CommandDraft, session::SessionOptions};
use avandar_tui_kit::widgets::pick::{MenuDestination, MenuRow, clap_leaf_paths};
```

In `tests/interactive_catalog.rs`, replace:

```rust
fn leaves(command: &clap::Command, prefix: &[String], output: &mut BTreeSet<Vec<String>>) {
    for child in command
        .get_subcommands()
        .filter(|child| child.get_name() != "help")
    {
        let mut path = prefix.to_vec();
        path.push(child.get_name().into());
        if child.has_subcommands() {
            leaves(child, &path, output);
        } else {
            output.insert(path);
        }
    }
}
#[test]
fn home_order_and_all_commands_are_reachable() {
    let home = catalog::entries(catalog::MenuId::Home);
    assert_eq!(
        home.iter()
            .map(|entry| entry.label.as_str())
```

with:

```rust
fn rows(id: MenuId) -> Vec<MenuRow<MenuId, MenuAction>> {
    let menus = catalog::menus();
    let menu = menus.menu(&id).expect("every id has a menu");
    menu.rows.clone()
}

#[test]
fn every_row_that_opens_a_menu_leads_to_one() {
    assert!(catalog::menus().missing_submenus().is_empty());
}

#[test]
fn home_order_and_all_commands_are_reachable() {
    let home = rows(MenuId::Home);
    assert_eq!(
        home.iter()
            .map(|row| row.label.as_str())
```

In `tests/interactive_catalog.rs`, replace:

```rust
    let mut actual = BTreeSet::new();
    leaves(&Cli::command(), &[], &mut actual);
```

with:

```rust
    let mut actual: BTreeSet<_> = clap_leaf_paths(&Cli::command()).into_iter().collect();
```

In `tests/interactive_catalog.rs`, replace:

```rust
    let home = catalog::entries(catalog::MenuId::Home);
    let catalog::MenuTarget::Command(path) = &home[0].target else {
```

with:

```rust
    let home = rows(MenuId::Home);
    let MenuDestination::Action(MenuAction::Command(path)) = &home[0].destination else {
```

In `tests/interactive_catalog.rs`, replace:

```rust
    for (menu, label, command) in [
        (catalog::MenuId::More, "Potty", "potty"),
        (catalog::MenuId::More, "Growth", "growth"),
    ] {
        let entries = catalog::entries(menu);
        let entry = entries.iter().find(|entry| entry.label == label).unwrap();
        assert_eq!(
            entry.target,
            catalog::MenuTarget::Command(catalog::CommandPath(vec![command.into()]))
        );
    }
    assert!(
        !catalog::MenuId::ALL
            .into_iter()
            .flat_map(catalog::entries)
            .collect::<Vec<_>>()
            .iter()
            .any(|entry| entry.label == "Summary")
    );
```

with:

```rust
    let more = rows(MenuId::More);
    for (label, command) in [("Potty", "potty"), ("Growth", "growth")] {
        let row = more.iter().find(|row| row.label == label).unwrap();
        let path = catalog::CommandPath(vec![command.into()]);
        assert_eq!(
            row.destination,
            MenuDestination::Action(MenuAction::Command(path))
        );
    }
    let mut every_row = MenuId::ALL.into_iter().flat_map(rows);
    assert!(!every_row.any(|row| row.label == "Summary"));
```

In `tests/tui_shell.rs`, replace:

```rust
use app::interactive::catalog::{self, MenuId};
use app::tui::{App, Intent, Motion, draw, motion_for};
```

with:

```rust
use app::interactive::catalog::{self, MenuAction, MenuId};
use app::tui::{App, Intent, Motion, draw, motion_for};
use avandar_tui_kit::widgets::pick::{MenuDestination, MenuRow};
```

In `tests/tui_shell.rs`, replace:

```rust
    assert!(feed.opens_menu);
    assert!(!diaper.opens_menu);
```

with:

```rust
    let opens_menu = |row: &MenuRow<_, _>| matches!(row.destination, MenuDestination::Submenu(_));
    assert!(opens_menu(feed));
    assert!(!opens_menu(diaper));
```

In `tests/tui_shell.rs`, replace:

```rust
    assert!(app.top() > 0, "a menu taller than its viewport scrolls");
    assert!(app.top() <= app.cursor());
    app.apply(Motion::First);
    assert_eq!(app.top(), 0);
```

with:

```rust
    let drawn = screen(&mut app, 100, 9);
    assert!(drawn.contains("▌ 9. More"), "{drawn}");
    assert!(!drawn.contains("Log a diaper"), "{drawn}");
    app.apply(Motion::First);
    let drawn = screen(&mut app, 100, 9);
    assert!(drawn.contains("▌ 1. Log a diaper"), "{drawn}");
    assert!(!drawn.contains("More"), "{drawn}");
```

In `tests/tui_shell.rs`, replace:

```rust
        let has_back = catalog::entries(menu)
            .iter()
            .any(|entry| entry.target == catalog::MenuTarget::Back);
```

with:

```rust
        let menus = catalog::menus();
        let last = menus.menu(&menu).and_then(|menu| menu.rows.last());
        let has_back =
            last.is_some_and(|row| row.destination == MenuDestination::Action(MenuAction::Back));
```

In `tests/tui_shell.rs`, replace:

```rust
        .into_iter()
        .map(|row| row.label)
        .collect::<Vec<_>>();
    assert!(
        !labels.contains(&"View latest".to_owned()),
        "the Now widget shows it permanently, so the row is redundant: {labels:?}"
    );
    assert_eq!(labels.first().map(String::as_str), Some("Log a diaper"));
    assert_eq!(labels.last().map(String::as_str), Some("More"));
```

with:

```rust
        .iter()
        .map(|row| row.label.as_str())
        .collect::<Vec<_>>();
    assert!(
        !labels.contains(&"View latest"),
        "the Now widget shows it permanently, so the row is redundant: {labels:?}"
    );
    assert_eq!(labels.first(), Some(&"Log a diaper"));
    assert_eq!(labels.last(), Some(&"More"));
```

In `tests/tui_shell.rs`, replace:

```rust
        assert_eq!(
            app.apply(motion_for(key(KeyCode::Esc))),
            Intent::Stay
        );
```

with:

```rust
        assert_eq!(app.apply(motion_for(key(KeyCode::Esc))), Intent::Stay);
```

In `src/tui/draw/mod.rs`, replace:

```rust
    use ratatui::backend::TestBackend;
```

with:

```rust
    use ratatui::backend::TestBackend;
    use ratatui::buffer::Cell;
    use ratatui::style::Modifier;
```

In `src/tui/draw/mod.rs`, replace:

```rust
    use crate::theme::Theme;
```

with:

```rust
    use crate::theme::Theme;
    use crate::tui::Motion;
```

In `src/tui/draw/mod.rs`, replace:

```rust
        app.apply(crate::tui::Motion::FocusSummary, 20);
```

with:

```rust
        app.apply(crate::tui::Motion::FocusSummary);
```

In `src/tui/draw/mod.rs`, replace:

```rust
    #[test]
    fn the_row_under_the_cursor_shows_in_every_palette() {
```

with:

```rust
    /// The row of the menu that says `text`, inside its border.
    fn menu_row(app: &mut App, text: &str) -> Vec<Cell> {
        let drawn = buffer(app);
        let to_text = |cells: &[Cell]| cells.iter().map(Cell::symbol).collect::<String>();
        let row = drawn
            .content()
            .chunks(120)
            .find(|row| to_text(row).contains(text))
            .expect("the row is there");
        let inside = row[1..].iter().take_while(|cell| cell.symbol() != "┃");
        inside.cloned().collect()
    }

    /// Checks the highlighted row, from its marker to the edge of the panel.
    /// The terminal's own bright white on a dark background, the shared shade
    /// on a light one, and reversed where neither is known or there is no
    /// color. Only the first is bold.
    #[track_caller]
    fn assert_highlight(theme: Theme, row: &[Cell]) {
        use ratatui::style::Color;
        let [dark, light, ..] = every_theme();
        let shade = light.style(Tone::Selected).bg.expect("a shade");
        let look = match theme {
            _ if theme == dark => (Color::Reset, Modifier::BOLD),
            _ if theme == light => (shade, Modifier::empty()),
            _ => (Color::Reset, Modifier::REVERSED),
        };
        assert_eq!(row[0].symbol(), "▌");
        for cell in &row[2..] {
            let watched = Modifier::BOLD.union(Modifier::REVERSED);
            assert_eq!((cell.bg, cell.modifier.intersection(watched)), look);
            assert!(theme != dark || cell.fg == Color::White);
        }
    }

    #[test]
    fn the_row_under_the_cursor_has_the_band_of_its_palette() {
```

In `src/tui/draw/mod.rs`, replace:

```rust
            let drawn = buffer(&mut app);
            let marker = drawn
                .content()
                .iter()
                .position(|cell| cell.symbol() == "▌")
                .expect("the cursor is a glyph, whatever the colors are");
            let selected = theme.style(Tone::Selected);
            // The first letter of "1. Log a diaper", after the marker's space.
            let label = drawn.content()[marker + 5].style();
            assert_eq!(label.bg, Some(selected.bg.unwrap_or_default()));
            assert!(label.add_modifier.contains(selected.add_modifier));
            let Some(color) = selected.fg else { continue };
            assert_eq!(label.fg, Some(color));
```

with:

```rust
            assert_highlight(theme, &menu_row(&mut app, "1. Log a diaper"));
            app.apply(Motion::Next);
            assert_eq!(menu_row(&mut app, "1. Log a diaper")[0].symbol(), " ");
        }
    }

    #[test]
    fn a_row_that_opens_a_menu_ends_in_an_arrow_that_looks_like_its_name() {
        let mut app = loaded();
        for _ in 0..2 {
            let row = menu_row(&mut app, "2. Log a feed");
            let (name, arrow) = (&row[5], &row[row.len() - 1]);
            assert_eq!([name, arrow].map(Cell::symbol), ["L", "›"]);
            assert_eq!((arrow.fg, arrow.modifier), (name.fg, name.modifier));
            app.apply(Motion::Next);
        }
    }

    /// A terminal can say that its background is light after the first frame.
    #[test]
    fn a_light_background_that_is_known_late_shades_the_row_from_then_on() {
        let [_, light, unknown, _] = every_theme();
        let mut app = loaded();
        for theme in [unknown, light] {
            app.theme = theme;
            assert_highlight(theme, &menu_row(&mut app, "1. Log a diaper"));
```

In `src/tui/draw/mod.rs`, delete:

```rust

    #[test]
    fn the_viewport_leaves_room_for_the_rows_it_reports() {
        for (width, height) in [(100_u16, 24_u16), (60, 24), (40, 14), (100, 8)] {
            let body = Rect::new(0, 1, width, height.saturating_sub(2));
            let rows = viewport(body, &loaded(), AFTERNOON);
            assert!(rows >= 1, "{width}x{height} reported {rows} rows");
        }
    }
```

In `src/tui/input.rs`, replace:

```rust
            let intent = route(&mut app, None, Input::Key(key), 20, 0.0);
```

with:

```rust
            let intent = route(&mut app, None, Input::Key(key), 0.0);
```

In `src/tui/input.rs`, replace:

```rust
        route(&mut app, None, Input::Key(released), 20, 0.0);
```

with:

```rust
        route(&mut app, None, Input::Key(released), 0.0);
```

In `src/tui/input.rs`, replace:

```rust
        route(
            app,
            None,
            Input::Key(KeyEvent::new(code, modifiers)),
            20,
            0.0,
        )
```

with:

```rust
        route(app, None, Input::Key(KeyEvent::new(code, modifiers)), 0.0)
```

In `src/tui/input.rs`, replace:

```rust
            )),
            20,
```

with:

```rust
            )),
```

In `src/tui/input.rs`, replace:

```rust
        route(
            &mut app,
            None,
            key(KeyCode::Left, KeyModifiers::ALT),
            20,
            0.0,
        );
        assert_eq!(app.focus, Panel::Summary);
        assert!(app.summary.state.is_comparing());
        route(
            &mut app,
            None,
            key(KeyCode::Esc, KeyModifiers::NONE),
            20,
            0.0,
        );
```

with:

```rust
        route(&mut app, None, key(KeyCode::Left, KeyModifiers::ALT), 0.0);
        assert_eq!(app.focus, Panel::Summary);
        assert!(app.summary.state.is_comparing());
        route(&mut app, None, key(KeyCode::Esc, KeyModifiers::NONE), 0.0);
```

In `src/tui/job.rs`, replace:

```rust
        let send = |app: &mut App, job: &mut Job, input| route(app, Some(job), input, 20, 0.0);
```

with:

```rust
        let send = |app: &mut App, job: &mut Job, input| route(app, Some(job), input, 0.0);
```

In `src/tui/job.rs`, replace:

```rust
                route(&mut app, Some(&mut job), press(code, modifiers), 20, 0.0),
```

with:

```rust
                route(&mut app, Some(&mut job), press(code, modifiers), 0.0),
```

In `src/tui/job.rs`, replace:

```rust
            press(KeyCode::Esc, KeyModifiers::NONE),
            20,
```

with:

```rust
            press(KeyCode::Esc, KeyModifiers::NONE),
```

- [ ] **Step 4: Run them**

Run: `cargo test --test interactive_catalog`

Expected: FAIL. It does not compile: `unresolved import
'app::interactive::catalog::MenuAction'` and `cannot find function 'menus' in
module 'catalog'`.

- [ ] **Step 5: Give every menu as data**

In `src/interactive/catalog.rs`, replace:

```rust
use crate::cli::Cli;
use clap::CommandFactory;
```

with:

```rust
use avandar_tui_kit::widgets::pick::{Menu, MenuDestination, MenuRow, MenuSet, clap_subcommands};
use clap::CommandFactory;

use crate::cli::Cli;
use crate::render::output::words;
```

In `src/interactive/catalog.rs`, replace:

```rust
/// Destination of one highlighted entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuTarget {
    /// Open another menu.
    Menu(MenuId),
```

with:

```rust
/// What a row does that opens no other menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuAction {
```

In `src/interactive/catalog.rs`, replace:

```rust
/// A label and its destination.
#[derive(Debug, Clone)]
pub struct MenuEntry {
    /// Parent-facing name.
    pub label: String,
    /// What Enter opens.
    pub target: MenuTarget,
}

fn command(label: &str, path: &str) -> MenuEntry {
    MenuEntry {
        label: label.into(),
        target: MenuTarget::Command(CommandPath(
            path.split_whitespace().map(str::to_owned).collect(),
        )),
    }
}
fn menu(label: &str, id: MenuId) -> MenuEntry {
    MenuEntry {
        label: label.into(),
        target: MenuTarget::Menu(id),
    }
}

/// Entries in the approved home order and its submenus.
```

with:

```rust
type Row = MenuRow<MenuId, MenuAction>;

fn command(label: &str, path: &str) -> Row {
    let words = path.split_whitespace().map(str::to_owned).collect();
    MenuRow::action(label, MenuAction::Command(CommandPath(words)))
}

/// Every menu, with its rows in the approved order.
```

In `src/interactive/catalog.rs`, replace:

```rust
pub fn entries(id: MenuId) -> Vec<MenuEntry> {
    let mut entries = rows(id);
    if id != MenuId::Home {
        entries.push(MenuEntry {
            label: "Back".into(),
            target: MenuTarget::Back,
        });
    }
    entries
}

fn rows(id: MenuId) -> Vec<MenuEntry> {
```

with:

```rust
pub fn menus() -> MenuSet<MenuId, MenuAction> {
    let program = Cli::command();
    let home = Menu {
        id: MenuId::Home,
        name: "Home".to_owned(),
        rows: rows(MenuId::Home, &program),
    };
    let submenus = MenuId::ALL.into_iter().filter(|id| *id != MenuId::Home);
    submenus.fold(MenuSet::new(home), |menus, id| {
        let mut rows = rows(id, &program);
        rows.push(MenuRow::action("Back", MenuAction::Back));
        let name = title(id).to_owned();
        menus.with_menu(Menu { id, name, rows })
    })
}

fn rows(id: MenuId, program: &clap::Command) -> Vec<Row> {
```

In `src/interactive/catalog.rs`, replace:

```rust
            menu("Log a feed", MenuId::Feed),
            menu("Log sleep", MenuId::Sleep),
            menu("Log pumping", MenuId::Pump),
            menu("Visualizations", MenuId::Visualizations),
```

with:

```rust
            MenuRow::submenu("Log a feed", MenuId::Feed),
            MenuRow::submenu("Log sleep", MenuId::Sleep),
            MenuRow::submenu("Log pumping", MenuId::Pump),
            MenuRow::submenu("Visualizations", MenuId::Visualizations),
```

In `src/interactive/catalog.rs`, replace:

```rust
            menu("More", MenuId::More),
```

with:

```rust
            MenuRow::submenu("More", MenuId::More),
```

In `src/interactive/catalog.rs`, replace:

```rust
            menu("Nursing", MenuId::Nursing),
```

with:

```rust
            MenuRow::submenu("Nursing", MenuId::Nursing),
```

In `src/interactive/catalog.rs`, replace:

```rust
        MenuId::Pump => children("pump"),
        MenuId::Nursing => children("feed nursing"),
        MenuId::Foods => children("foods"),
        MenuId::Children => children("child"),
        MenuId::Account => children("auth"),
        MenuId::Settings => children("config"),
```

with:

```rust
        MenuId::Pump => subcommands(program, &["pump"]),
        MenuId::Nursing => subcommands(program, &["feed", "nursing"]),
        MenuId::Foods => subcommands(program, &["foods"]),
        MenuId::Children => subcommands(program, &["child"]),
        MenuId::Account => subcommands(program, &["auth"]),
        MenuId::Settings => subcommands(program, &["config"]),
```

In `src/interactive/catalog.rs`, replace:

```rust
fn sleep() -> Vec<MenuEntry> {
```

with:

```rust
fn sleep() -> Vec<Row> {
```

In `src/interactive/catalog.rs`, replace:

```rust
fn more() -> Vec<MenuEntry> {
    let mut entries = vec![
        command("Potty", "potty"),
        command("Growth", "growth"),
        menu("Foods", MenuId::Foods),
        menu("Children", MenuId::Children),
        menu("Account", MenuId::Account),
        menu("Settings", MenuId::Settings),
        command("Export", "export"),
        command("About this build", "info"),
    ];
    entries.extend([
        MenuEntry {
            label: "Help".into(),
            target: MenuTarget::Help,
        },
        MenuEntry {
            label: "Version".into(),
            target: MenuTarget::Version,
        },
    ]);
    entries
}

fn children(parent: &str) -> Vec<MenuEntry> {
    let path = CommandPath(parent.split_whitespace().map(str::to_owned).collect());
    metadata(&path).map_or_else(Vec::new, |command_meta| {
        command_meta
            .get_subcommands()
            .filter(|child| child.get_name() != "help")
            .map(|child| {
                command(
                    &crate::render::output::words(child.get_name()),
                    &format!("{parent} {}", child.get_name()),
                )
            })
            .collect()
    })
```

with:

```rust
fn more() -> Vec<Row> {
    vec![
        command("Potty", "potty"),
        command("Growth", "growth"),
        MenuRow::submenu("Foods", MenuId::Foods),
        MenuRow::submenu("Children", MenuId::Children),
        MenuRow::submenu("Account", MenuId::Account),
        MenuRow::submenu("Settings", MenuId::Settings),
        command("Export", "export"),
        command("About this build", "info"),
        MenuRow::action("Help", MenuAction::Help),
        MenuRow::action("Version", MenuAction::Version),
    ]
}

/// A row for each command below `path`, so that a menu has what the command
/// line has.
fn subcommands(program: &clap::Command, path: &[&str]) -> Vec<Row> {
    let found = clap_subcommands(program, path).unwrap_or_default();
    found
        .into_iter()
        .map(|child| {
            let label = words(child.command.get_name());
            MenuRow::action(label, MenuAction::Command(CommandPath(child.path)))
        })
        .collect()
```

In `src/interactive/catalog.rs`, replace:

```rust
    let mut queue = vec![MenuId::Home];
    let mut paths = Vec::new();
    while let Some(id) = queue.pop() {
        for entry in entries(id) {
            match entry.target {
                MenuTarget::Menu(child) => queue.push(child),
                MenuTarget::Command(path) => paths.push(path),
                _ => {}
```

with:

```rust
    let menus = menus();
    let mut queue = vec![MenuId::Home];
    let mut paths = Vec::new();
    while let Some(menu) = queue.pop().and_then(|id| menus.menu(&id)) {
        for row in &menu.rows {
            match &row.destination {
                MenuDestination::Submenu(id) => queue.push(*id),
                MenuDestination::Action(MenuAction::Command(path)) => paths.push(path.clone()),
                MenuDestination::Action(_) => {}
```

- [ ] **Step 6: Hold the open ones**

In `src/tui/state.rs`, replace:

```rust
use super::facts::Facts;
use super::keys::Motion;
use crate::interactive::catalog::{self, CommandPath, MenuEntry, MenuId, MenuTarget};
```

with:

```rust
use avandar_tui_kit::widgets::command;
use avandar_tui_kit::widgets::pick::{MenuOutcome, MenuRow, MenuState};

use super::facts::Facts;
use super::keys::Motion;
use crate::interactive::catalog::{self, CommandPath, MenuAction, MenuId};
```

In `src/tui/state.rs`, delete:

```rust
}

/// One menu on the stack: which one, where the cursor is, and how far it has
/// scrolled. Each level keeps its own cursor so backing out of a submenu lands
/// on the row it was opened from.
struct Level {
    menu: MenuId,
    name: String,
    cursor: usize,
    top: usize,
}

impl Level {
    const fn new(menu: MenuId, name: String) -> Self {
        Self {
            menu,
            name,
            cursor: 0,
            top: 0,
        }
    }
}

/// One row, ready to draw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// What the parent reads.
    pub label: String,
    /// True when opening this row reveals another menu rather than doing
    /// something. The screen marks those, so nothing is a surprise.
    pub opens_menu: bool,
```

In `src/tui/state.rs`, replace:

```rust
    levels: Vec<Level>,
    remembered: Vec<Level>,
```

with:

```rust
    /// The open menus. Each keeps its own cursor, so backing out of a submenu
    /// lands on the row it was opened from, and opening it again on the row it
    /// was left on.
    pub menus: MenuState<MenuId, MenuAction>,
```

In `src/tui/state.rs`, replace:

```rust
            levels: vec![Level::new(MenuId::Home, "Home".into())],
            remembered: Vec::new(),
```

with:

```rust
            menus: MenuState::new(catalog::menus()),
```

In `src/tui/state.rs`, replace:

```rust
        self.level().menu
```

with:

```rust
        self.menus.open_menu().id
```

In `src/tui/state.rs`, replace:

```rust
        self.levels
            .iter()
            .map(|level| level.name.as_str())
            .collect::<Vec<_>>()
            .join(" › ")
```

with:

```rust
        self.menus.breadcrumb().join(" › ")
```

In `src/tui/state.rs`, replace:

```rust
    pub fn rows(&self) -> Vec<Row> {
        catalog::entries(self.menu())
            .into_iter()
            .map(|entry| Row {
                opens_menu: matches!(entry.target, MenuTarget::Menu(_)),
                label: entry.label,
            })
            .collect()
```

with:

```rust
    pub fn rows(&self) -> &[MenuRow<MenuId, MenuAction>] {
        &self.menus.open_menu().rows
```

In `src/tui/state.rs`, replace:

```rust
        self.level().cursor
    }

    /// The first visible row, once the menu is taller than its viewport.
    #[must_use]
    pub fn top(&self) -> usize {
        self.level().top
```

with:

```rust
        self.menus.highlighted_row().unwrap_or_default()
```

In `src/tui/state.rs`, replace:

```rust
        while self.levels.len() > 1 {
            self.pop();
        }
```

with:

```rust
        self.menus.go_home();
```

In `src/tui/state.rs`, replace:

```rust
    /// Applies one motion, given how many rows the viewport can show.
    pub fn apply(&mut self, motion: Motion, height: usize) -> Intent {
```

with:

```rust
    /// Applies one motion.
    pub fn apply(&mut self, motion: Motion) -> Intent {
```

In `src/tui/state.rs`, replace:

```rust
        let entries = catalog::entries(self.menu());
        let last = entries.len().saturating_sub(1);
        match motion {
            Motion::Ignore | Motion::FocusMenu | Motion::FocusSummary => return Intent::Stay,
            Motion::Next => self.level_mut().cursor = self.cursor().saturating_add(1).min(last),
            Motion::Previous => self.level_mut().cursor = self.cursor().saturating_sub(1),
            Motion::First => self.level_mut().cursor = 0,
            Motion::Last => self.level_mut().cursor = last,
            Motion::Highlight(index) => {
                if index >= entries.len() {
                    return Intent::Stay;
                }
                self.level_mut().cursor = index;
            }
            Motion::Back => self.pop(),
            Motion::Home => self.go_home(),
            // Cancel what you are in. At the top level that is the session.
            Motion::Cancel => {
                if self.levels.len() == 1 {
                    return Intent::Quit;
                }
                self.pop();
            }
            Motion::Quit => return Intent::Quit,
            // Deliberately not a movement: refreshing under somebody's cursor
            // and then moving it would be its own small betrayal.
            Motion::Refresh => return Intent::Refresh,
            Motion::Open => {
                let Some(entry) = entries.get(self.cursor()) else {
                    return Intent::Stay;
                };
                return self.open(entry);
            }
        }
        self.scroll(height, entries.len());
        Intent::Stay
    }

    /// Opens whatever the highlighted row points at.
    fn open(&mut self, entry: &MenuEntry) -> Intent {
        match &entry.target {
            MenuTarget::Menu(menu) => {
                let level = self
                    .remembered
                    .iter()
                    .position(|level| level.menu == *menu)
                    .map_or_else(
                        || Level::new(*menu, entry.label.clone()),
                        |index| self.remembered.remove(index),
                    );
                self.levels.push(level);
                Intent::Stay
            }
```

with:

```rust
        match motion {
            Motion::Quit => Intent::Quit,
            // Deliberately not a movement: refreshing under somebody's cursor
            // and then moving it would be its own small betrayal.
            Motion::Refresh => Intent::Refresh,
            // Cancel what you are in. At the top level that is the session.
            Motion::Cancel if !self.menus.close() => Intent::Quit,
            _ => self.move_menu(motion),
        }
    }

    /// Moves in the open menu, or does what the highlighted row says.
    fn move_menu(&mut self, motion: Motion) -> Intent {
        let Some(motion) = to_menu_motion(motion) else {
            return Intent::Stay;
        };
        let MenuOutcome::Chosen(action) = self.menus.apply(motion) else {
            return Intent::Stay;
        };
        match action {
```

In `src/tui/state.rs`, replace:

```rust
            MenuTarget::Command(path) if is_dashboard(path) => Intent::Dashboard,
            MenuTarget::Command(path) => Intent::Run(path.clone()),
            MenuTarget::Back => {
                self.pop();
                Intent::Stay
            }
            MenuTarget::Help => Intent::Help,
            MenuTarget::Version => Intent::Version,
        }
    }

    /// Back at Home is a no-op: see [`super::keys::motion_for`].
    fn pop(&mut self) {
        if self.levels.len() > 1 {
            let level = self.levels.pop().expect("submenu exists");
            self.remembered.retain(|saved| saved.menu != level.menu);
            self.remembered.push(level);
        }
    }

    fn scroll(&mut self, height: usize, count: usize) {
        let (top, cursor) = (self.top(), self.cursor());
        self.level_mut().top = crate::listing::state::scrolled(top, cursor, height, count);
    }

    fn level(&self) -> &Level {
        // The stack is created with Home and `pop` never empties it.
        self.levels.last().expect("the menu stack is never empty")
    }

    fn level_mut(&mut self) -> &mut Level {
        self.levels
            .last_mut()
            .expect("the menu stack is never empty")
    }
```

with:

```rust
            MenuAction::Command(path) if is_dashboard(&path) => Intent::Dashboard,
            MenuAction::Command(path) => Intent::Run(path),
            MenuAction::Back => {
                self.menus.close();
                Intent::Stay
            }
            MenuAction::Help => Intent::Help,
            MenuAction::Version => Intent::Version,
        }
    }
}

/// The motions of the shell that move in a menu.
fn to_menu_motion(motion: Motion) -> Option<command::Motion> {
    Some(match motion {
        Motion::Next => command::Motion::Down(1),
        Motion::Previous => command::Motion::Up(1),
        Motion::First => command::Motion::Start,
        Motion::Last => command::Motion::End,
        Motion::Highlight(row) => command::Motion::Numbered(u16::try_from(row + 1).ok()?),
        Motion::Open => command::Motion::Open,
        // Back at Home does nothing: see [`super::keys::motion_for`].
        Motion::Back => command::Motion::Back,
        _ => return None,
    })
```

In `src/tui/mod.rs`, replace:

```rust
pub use state::{App, Intent, Row};
```

with:

```rust
pub use state::{App, Intent};
```

In `src/tui/mod.rs`, replace:

```rust
        let height = shell.draw_with(app, job.as_ref(), now_seconds())?;
```

with:

```rust
        shell.draw_with(app, job.as_ref(), now_seconds())?;
```

In `src/tui/mod.rs`, replace:

```rust
        match input::route_with_draft(
            app,
            job.as_mut(),
            &mut suspended,
            input,
            height,
            now_seconds(),
        ) {
```

with:

```rust
        match input::route_with_draft(app, job.as_mut(), &mut suspended, input, now_seconds()) {
```

- [ ] **Step 7: Draw them**

In `src/theme/list.rs`, replace:

```rust
//! text of every other row.
```

with:

```rust
//! text of every other row.

use ratatui::style::Style;
use ratatui::text::Line;

use super::{Theme, Tone};

impl Theme {
    /// The same lines, with every text that has no look yet as a value.
    #[must_use]
    pub fn with_values(self, mut lines: Vec<Line<'static>>) -> Vec<Line<'static>> {
        let plain_lines = lines
            .iter_mut()
            .filter(|line| line.style == Style::default());
        for span in plain_lines.flat_map(|line| &mut line.spans) {
            if span.style == Style::default() {
                span.style = self.style(Tone::Value);
            }
        }
        lines
    }
}
```

In `src/tui/draw/menu.rs`, replace:

```rust
//! place whether its row is 9 or 10.

use avandar_tui_kit::widgets::style::{cell_width, truncate_to_width};
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{List, ListItem, ListState};

use crate::theme::{Theme, Tone};
use crate::tui::state::{App, Row};
```

with:

```rust
//! place whether its row is 9 or 10. All of that is how `avandar-tui-kit` draws
//! its menus.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::widgets::Paragraph;

use crate::tui::state::App;
```

In `src/tui/draw/menu.rs`, replace:

```rust
/// The cursor, drawn as a bar down the left of the highlighted row.
const CURSOR: &str = "▌ ";

/// A row that opens another menu says so.
const CHEVRON: char = '›';

/// Draws the rows, inside a block that names the question they answer.
pub fn draw(frame: &mut Frame, area: Rect, app: &App) {
```

with:

```rust
/// Draws the rows, inside a block that names the question they answer.
pub fn draw(frame: &mut Frame, area: Rect, app: &mut App) {
```

In `src/tui/draw/menu.rs`, replace:

```rust

    let rows = app.rows();
    let digits = rows.len().to_string().len();
    let items = rows
        .iter()
        .enumerate()
        .map(|(index, row)| item(index, row, inner.width, digits, app.theme))
        .collect::<Vec<_>>();
    let list = List::new(items)
        .highlight_symbol(CURSOR)
        .highlight_style(app.theme.style(Tone::Selected));
    let mut state = ListState::default()
        .with_selected(Some(app.cursor()))
        .with_offset(app.top());
    frame.render_stateful_widget(list, inner, &mut state);
}

/// One row: its number, its label, and a chevron when it opens a menu.
fn item(index: usize, row: &Row, width: u16, digits: usize, theme: Theme) -> ListItem<'static> {
    let number = format!("{:>digits$}. ", index + 1);
    // The cursor symbol is drawn by the list, in the same width on every row.
    let room = usize::from(width).saturating_sub(cell_width(CURSOR) + cell_width(&number));
    // Two columns held back: the chevron, and a space between it and the edge.
    let label = truncate_to_width(&row.label, room.saturating_sub(2)).into_owned();
    let mut spans = vec![
        Span::styled(number, theme.style(Tone::Muted)),
        Span::styled(label.clone(), theme.style(Tone::Value)),
    ];
    if row.opens_menu {
        let used = cell_width(&label);
        spans.push(Span::raw(" ".repeat(room.saturating_sub(used + 2))));
        spans.push(Span::styled(CHEVRON.to_string(), theme.style(Tone::Muted)));
    }
    ListItem::new(Line::from(spans))
}
```

with:

```rust
    let size = inner.as_size();
    // How many rows fit is what makes a long menu scroll.
    app.menus.record_size(size);
    let rows = app.menus.to_lines(size, &app.theme.shared());
    frame.render_widget(Paragraph::new(app.theme.with_values(rows)), inner);
}
```

In `src/tui/draw/mod.rs`, delete:

```rust
/// How many rows fit in the menu list, given the whole terminal.
///
/// The loop passes the same number to [`App::apply`](super::state::App::apply),
/// so scrolling and drawing agree about what is on screen.
#[must_use]
pub fn viewport(area: Rect, app: &App, at: f64) -> usize {
    let menu = split_now(frame_areas(area).body, app, MENU_FLOOR, at).body;
    usize::from(menu.height).saturating_sub(2).max(1)
}

```

In `src/tui/draw/mod.rs`, replace:

```rust
    let areas = frame_areas(frame.area());
```

with:

```rust
    let areas = split_frame(frame.area(), 1, 1, BODY_FLOOR);
```

In `src/tui/draw/mod.rs`, delete:

```rust
/// Stable frame regions shared by rendering and menu scrolling.
fn frame_areas(area: Rect) -> FrameAreas {
    split_frame(area, 1, 1, BODY_FLOOR)
}

```

In `src/tui/draw/mod.rs`, replace:

```rust
    app: &App,
```

with:

```rust
    app: &mut App,
```

- [ ] **Step 8: Stop passing the row count on**

In `src/tui/input.rs`, replace:

```rust
    suspended: &mut Option<super::forms::Forms>,
    input: Input,
    height: usize,
    now: f64,
```

with:

```rust
    suspended: &mut Option<super::forms::Forms>,
    input: Input,
    now: f64,
```

In `src/tui/input.rs`, replace:

```rust
    route(app, job, input, height, now)
```

with:

```rust
    route(app, job, input, now)
```

In `src/tui/input.rs`, replace:

```rust
pub fn route(
    app: &mut App,
    job: Option<&mut Job>,
    input: Input,
    height: usize,
    now: f64,
) -> Intent {
```

with:

```rust
pub fn route(app: &mut App, job: Option<&mut Job>, input: Input, now: f64) -> Intent {
```

In `src/tui/input.rs`, replace:

```rust
        Layer::Summary => return summary_key(app, job, key, height, now),
```

with:

```rust
        Layer::Summary => return summary_key(app, job, key, now),
```

In `src/tui/input.rs`, replace:

```rust
            return app.apply(motion_for(key), height);
```

with:

```rust
            return app.apply(motion_for(key));
```

In `src/tui/input.rs`, replace:

```rust
fn summary_key(
    app: &mut App,
    job: Option<&mut Job>,
    key: KeyEvent,
    height: usize,
    now: f64,
) -> Intent {
```

with:

```rust
fn summary_key(app: &mut App, job: Option<&mut Job>, key: KeyEvent, now: f64) -> Intent {
```

In `src/tui/input.rs`, replace:

```rust
                None => return app.apply(Motion::Home, height),
```

with:

```rust
                None => return app.apply(Motion::Home),
```

In `src/tui/shell.rs`, replace:

```rust
    /// Draws one frame as of `at`, and returns how many rows the menu shows.
    pub fn draw(&mut self, app: &mut App, at: f64) -> Result<usize> {
```

with:

```rust
    /// Draws one frame as of `at`.
    pub fn draw(&mut self, app: &mut App, at: f64) -> Result<()> {
```

In `src/tui/shell.rs`, replace:

```rust
    ) -> Result<usize> {
        self.repaint_after_panics()?;
        let frame = self
            .screen
            .draw(|frame| super::draw::draw_with(frame, app, job, at))
            .context("drawing the menu")?;
        Ok(super::draw::viewport(frame.area, app, at))
```

with:

```rust
    ) -> Result<()> {
        self.repaint_after_panics()?;
        self.screen
            .draw(|frame| super::draw::draw_with(frame, app, job, at))
            .context("drawing the menu")?;
        Ok(())
```

- [ ] **Step 9: Run the tests**

Run: `cargo test --lib && cargo test --test interactive_catalog --test tui_shell --test version_modal --test pump_cli --test form_lifecycle`

Expected: PASS.

- [ ] **Step 10: Commit**

```sh
git add Cargo.toml Cargo.lock src tests
git commit -m "refactor: hand the menus to the toolkit as data"
```

### Task 2: Finish

**Files:**

- Change: `docs/architecture.md`, `docs/tui.md`, `docs/decisions.md`

- [ ] **Step 1: Docs**

In `docs/architecture.md`, replace:

```markdown
| `tui/state.rs` | the menu stack, the cursor, and what a `Motion` does to them. Pure. |
```

with:

```markdown
| `tui/state.rs` | what the shell shows, and what a `Motion` does to it. The open menus and their cursors are the `MenuState` of `avandar-tui-kit`. Pure. |
```

In `docs/architecture.md`, replace:

```markdown
| `avandar-tui-kit` (`charts`, `document`, `tasks`, `term`, `tokio`, `widgets`) | Taking the terminal and giving it back, after a crash too, and waiting for a key or a whole paste. Running one read or check off the event loop, keeping the last good reading, and queuing what is typed ahead. Measuring, cutting and wrapping text in terminal cells. The palettes, and the look of the eleven roles every app has. Bars, sparklines, stripes, columns, line plots, the browsable table and receipt tables. The text of the pager. The table of the shell's keys, and which layer of the screen takes one. Dividing the screen, the borders of its panels, and the dashboard's tabs. Pinned to one commit. |
```

with:

```markdown
| `avandar-tui-kit` (`charts`, `clap`, `document`, `tasks`, `term`, `tokio`, `widgets`) | Taking the terminal and giving it back, after a crash too, and waiting for a key or a whole paste. Running one read or check off the event loop, keeping the last good reading, and queuing what is typed ahead. Measuring, cutting and wrapping text in terminal cells. The palettes, and the look of the eleven roles every app has. Bars, sparklines, stripes, columns, line plots, the browsable table and receipt tables. The text of the pager. The table of the shell's keys, and which layer of the screen takes one. Dividing the screen, the borders of its panels, and the dashboard's tabs. The menus, and the rows of those that follow clap's commands. Pinned to one commit. |
```

In `docs/tui.md`, replace:

```markdown
┃  2. Log a feed           › ┃│ today~            6       430             │
┃  3. Log sleep            › ┃│ yesterday         8       610             │
┃  4. Log pumping          › ┃│                                           │
┃  5. Edit                   ┃│ feed / feeds                              │
┃  6. Visualizations       › ┃│       █                                   │
┃  7. View logs              ┃│       █    █                              │
┃  8. Delete                 ┃│       █    █                              │
┃  9. More                 › ┃│                                           │
```

with:

```markdown
┃  2. Log a feed            ›┃│ today~            6       430             │
┃  3. Log sleep             ›┃│ yesterday         8       610             │
┃  4. Log pumping           ›┃│                                           │
┃  5. Edit                   ┃│ feed / feeds                              │
┃  6. Visualizations        ›┃│       █                                   │
┃  7. View logs              ┃│       █    █                              │
┃  8. Delete                 ┃│       █    █                              │
┃  9. More                  ›┃│                                           │
```

In `docs/decisions.md`, replace:

```markdown
**Revisit when.** A third panel shares the bottom of the screen.
```

with:

```markdown
**Revisit when.** A third panel shares the bottom of the screen.

## The menus are data for a shared toolkit

**Decision.** `interactive::catalog::menus` gives every menu as a `MenuSet` of
`avandar-tui-kit`: rows with a label and what they lead to. Its `MenuState`
holds which menus are open and the row each was left on, and draws them. The
order of the rows, their labels, the Back row and what a chosen row does stay
here.

**Why.** The stack, the remembered cursors, the scrolling and the numbered rows
know nothing about a baby. The menus that follow the
command line come from clap's own definition, and a test compares every
command it has with every command a menu reaches.

**Consequences.** A long menu scrolls when it is drawn, so nothing tells the
state how many rows fit any more. The chevron of a row that opens a menu is at
the edge of the panel, in the color of the label. Back is a row with an action,
like Help, because a menu of the toolkit has no such row of its own.

**Revisit when.** A menu depends on what has been read, such as one row per
child.
```

- [ ] **Step 2: Checks**

Run:

```sh
export RUSTUP_TOOLCHAIN=1.95.0
just check
cargo test --locked
python3 tests/support/piped_output.py "$BEFORE/huckleberry-cli" target/debug/huckleberry-cli
python3 tests/support/interactive_pty.py --scenario all
grep -rnE "MenuTarget|MenuEntry|catalog::entries|draw::viewport|ListState" src tests docs/*.md
```

Expected: everything passes, with 1,502 tests in all. The comparison ends in
`158 outputs compared, 0 different`, the journeys in `PTY checks passed`, and
the last command prints nothing. Fix what they report, then run all of them
again. The journeys need `CARGO_TARGET_DIR` unset, and reach no account and no
network.

- [ ] **Step 3: Commit and push**

```sh
git add docs
git commit -m "docs: say whose the menus are"
git push -u origin HEAD
rm -r "$BEFORE"
```

The app has no checks that run on a branch, so step 2 is what counts. Landing
means that `feat/toolkit` holds these commits. The app's `main` does not move
and nothing is published.
