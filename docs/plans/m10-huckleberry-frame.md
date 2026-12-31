# `m10-huckleberry-frame` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** The toolkit divides huckleberry-cli's screen, draws the borders of its
panels, and holds the tabs of its dashboard.

**Architecture:** `src/tui/draw/` and `src/dashboard/draw/` ask the toolkit for
rectangles and keep the numbers. One new file, `src/theme/border.rs`, gives a
`Panel` the app's look. The dashboard's `State` holds a `TabsState` over the
app's own `Tab`.

**Tech Stack:** Rust edition 2024, ratatui 0.30, and `avandar-tui-kit` with
features `charts`, `document`, `tasks`, `term`, `tokio` and `widgets`, from one
commit.

**Repository:** `jpsyx/huckleberry-cli`, from the branch `feat/toolkit`. Every
path is relative to that repository.

**Specs:** [roadmap, M10](../specs/roadmap.md#m10-widgets-layout-and-command),
[the frame](../specs/avandar-tui-widgets.md#frame),
[splits](../specs/avandar-tui-widgets.md#splits),
[tabs](../specs/avandar-tui-widgets.md#tabs) and
[the adoption](../specs/avandar-tui-widgets.md#huckleberry-cli).

---

## Before you start

| Needs | Command | Expected |
| --- | --- | --- |
| `m10-huckleberry-keys`, on `feat/toolkit` | `git fetch origin && git show origin/feat/toolkit:src/tui/input.rs \| grep -c "find_key_layer"` | `1` or more |
| The app passes at its base | `git switch -c feat/toolkit-frame origin/feat/toolkit && cargo test --locked` | 1,494 tests pass |
| The build from before the change | `cargo build && mkdir -p "$BEFORE" && cp target/debug/huckleberry-cli "$BEFORE/"`, after `export BEFORE="$(mktemp -d)"` | The copy is there, outside this repository |

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `widgets::layout` has the items under [Consumes](#consumes) | `cargo doc -p avandar-tui-widgets --no-deps`, then the page of `layout` | Import from the module that holds it. A missing item is a toolkit change: stop and say so. |
| `src/theme.rs` has `Theme::shared`, `regular_style` and `line` | `grep -nE "pub (const )?fn (shared\|regular_style\|line)" src/theme.rs` | They come with `m4-huckleberry-theme` and `m9a-huckleberry-pager`: use the names that are there. |
| The shell draws from `draw_with` in `src/tui/draw/mod.rs`, and `block` and `bordered` make its borders | `grep -rnE "fn (draw_with\|block\|bordered\|panel_block)" src` | Move what is there, and keep the numbers. |

## Interfaces

### Consumes

```rust
// avandar_tui_kit::widgets::layout
pub fn split_frame(area: Rect, header_rows: u16, footer_rows: u16, min_body_rows: u16) -> FrameAreas;
pub fn split_drawer(area: Rect, wanted_rows: u16, min_main_rows: u16) -> DrawerAreas;
pub fn centered_rect(area: Rect, size: Size) -> Rect;
pub fn inset_rect(area: Rect, horizontal: u16, vertical: u16) -> Rect;

impl SplitState {
    pub const fn new(settings: SplitSettings) -> Self;
    pub fn areas(&self, area: Rect) -> SplitAreas;
}

impl Panel {
    pub fn new(title: impl Into<String>) -> Self;
    pub fn with_hint(self, hint: impl Into<String>) -> Self;
    pub const fn with_focus(self, is_focused: bool) -> Self;
    pub fn to_block(&self, width: u16, theme: &Theme) -> Block<'static>;
}

impl<I: Clone + Eq> TabsState<I> {
    pub fn new(first_tab: Tab<I>) -> Self;
    pub fn with_settings(self, settings: TabStripSettings) -> Self;
    pub fn tabs(&self) -> &[Tab<I>];
    pub fn active_id(&self) -> &I;
    pub fn replace_tabs(&mut self, tabs: Vec<Tab<I>>) -> bool;
    pub fn select(&mut self, id: &I) -> bool;
    pub fn select_number(&mut self, number: usize) -> bool;
    pub fn cycle(&mut self, steps: i32) -> bool;
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
}

// avandar_tui_kit::widgets::style
pub fn join_to_width(left: &Line<'_>, right: &Line<'_>, width: u16) -> Line<'static>;
```

### Produces

```rust
// src/theme/border.rs
impl Theme {
    pub fn border(self, title: &str, width: u16) -> Block<'static>;
    pub fn focus_border(self, title: &str, hint: &str, is_focused: bool, width: u16) -> Block<'static>;
}

// src/tui/draw/version.rs and src/tui/draw/summary.rs, no longer const
pub fn area(terminal: Rect) -> Rect;
pub fn comparison_area(area: Rect) -> Rect;

// src/dashboard/state.rs
pub enum Action { Ignore, Quit, Refresh, MoveTabs(i32), ShowTab(usize), ScrollDown, ScrollUp }
pub struct State { pub tabs: TabsState<Tab>, /* the rest as it was */ }
impl State {
    pub fn tab(&self) -> Tab;
}
```

Gone: `tui::draw::block`, `dashboard::draw::bordered`,
`dashboard::draw::tab_titles`, `Tab::{index, next, previous, from_digit}`,
`State::{tabs, tab_index}` as functions, and the field `State::tab`.

## Files

No file is deleted: what goes leaves files that stay.

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/theme/border.rs` | create | The border of a panel, with this app's look |
| `src/theme.rs` | change | The new module |
| `src/tui/draw/mod.rs` | change | The rows and shares of the shell's parts, and its header |
| `src/tui/draw/menu.rs`, `src/tui/draw/flow.rs`, `src/tui/draw/summary.rs`, `src/tui/draw/version.rs` | change | The panels and the two modals |
| `src/dashboard/draw/mod.rs`, `src/dashboard/draw/panels.rs` | change | The parts of the dashboard and of its tabs, and the row of tabs |
| `src/dashboard/state.rs` | change | The tabs there are, and what a key does to them |
| `src/tui/input.rs`, `tests/menu_choices.rs`, `tests/mixed_diapers.rs`, `tests/volume_units.rs` | change | Tests that open a tab |
| `docs/architecture.md`, `docs/tui.md`, `docs/dashboards.md`, `docs/decisions.md` | change | Who divides the screen, and the row of tabs |

What this slice covers of [the inventory](../inventory/huckleberry-cli.md):

| Entry | Where it goes |
| --- | --- |
| Shell frame: header, footer, focus-bordered panels, drawer | `split_frame`, `SplitState`, `join_to_width` and `Panel`. The footer's words stay here. |
| Content-sized drawer with a responsive column layout | `split_frame` with the drawer as its header. Its two columns stay in `src/render/now/layout.rs`: they are rows of text that `h now` prints too. |
| Centered modal helpers | `centered_rect` and `inset_rect` |
| Tabbed dashboard drawable in any area | `TabsState`, `split_frame` and `split_drawer`. The dashboard's loop and its panels stay here. |
| Panel inside the shell for a running command | Stays here, in the toolkit's border |

## Rules for this slice

- **Every rectangle stays where it is**, at every size. The drawer is on top, so
  it is the header of what is under it, not a `split_drawer`.
- **The Menu does not change.** Its rows, its cursor and what they open belong
  to `m11-huckleberry-menus`.
- **The colors of a border stay.** A title is not bold in a border, and a hint
  has the color of its border. The toolkit's own roles are changed for that in
  one place.
- **A label that is cut says so.** A title, a hint and a name in the header end
  in an ellipsis where they do not fit.
- **The open tab is always in view.** Its name is a heading and the other names
  are accents, as today. The numbers, the lines between them and the marks of a
  cut end are accents too. A name wider than the whole row shows how it starts.
- **The numbers count the tabs that are there.** Inside the shell there is no
  Now tab, so `1` is Sleep.

---

### Task 1: The frame and its borders

**Files:**

- Create and test: `src/theme/border.rs`
- Change: `src/theme.rs`, `src/tui/draw/menu.rs`, `src/tui/draw/flow.rs`,
  `src/tui/draw/summary.rs`, `src/tui/draw/version.rs`,
  `src/dashboard/draw/mod.rs`, `src/dashboard/draw/panels.rs`
- Change and test: `src/tui/draw/mod.rs`

- [ ] **Step 1: Write the failing tests**

Create `src/theme/border.rs`:

```rust
//! The border around a panel, for the shell and the dashboard.
//!
//! The border is a [`Panel`] of `avandar-tui-kit`: heavy where the keys go and
//! light everywhere else. Two looks are this tool's own. A title in a border is
//! not bold, and a hint has the color of the border it sits in.

#[cfg(test)]
mod tests {
    use ratatui::buffer::{Buffer, Cell};
    use ratatui::layout::Rect;
    use ratatui::widgets::Widget;

    use super::*;

    fn themes() -> [Theme; 3] {
        [
            Theme::dark(true),
            Theme::from_background(None, false),
            Theme::from_background(None, true),
        ]
    }

    fn draw(block: Block<'_>) -> Buffer {
        let mut buffer = Buffer::empty(Rect::new(0, 0, 20, 3));
        block.render(buffer.area, &mut buffer);
        buffer
    }

    fn row(buffer: &Buffer, row: u16) -> String {
        (0..20)
            .map(|column| buffer[(column, row)].symbol())
            .collect()
    }

    fn look(cell: &Cell) -> (ratatui::style::Color, ratatui::style::Modifier) {
        (cell.fg, cell.modifier)
    }

    #[test]
    fn a_panel_without_the_keys_has_a_light_border_and_a_quiet_title() {
        for theme in themes() {
            let drawn = draw(theme.border("Now", 20));
            assert_eq!(row(&drawn, 0), "┌ Now ─────────────┐");
            assert_eq!(row(&drawn, 2), "└──────────────────┘");
            let title = theme.regular_style(Tone::Heading);
            let cell = &drawn[(2, 0)];
            assert_eq!(
                look(cell),
                (title.fg.unwrap_or_default(), title.add_modifier)
            );
        }
    }

    #[test]
    fn a_hint_has_the_color_of_the_border_it_sits_in() {
        for theme in themes() {
            for (is_focused, bottom) in [
                (true, "┗ Alt+A focus ━━━━━┛"),
                (false, "└ Alt+A focus ─────┘"),
            ] {
                let drawn = draw(theme.focus_border("Menu", "Alt+A focus", is_focused, 20));
                assert_eq!(row(&drawn, 2), bottom);
                assert_eq!(look(&drawn[(2, 2)]), look(&drawn[(0, 2)]));
            }
        }
    }

    #[test]
    fn a_title_wider_than_its_panel_says_that_it_is_cut() {
        let drawn = draw(Theme::dark(true).border("Where sleep lands today", 20));
        assert_eq!(row(&drawn, 0), "┌ Where sleep lan… ┐");
    }
}
```

In `src/theme.rs`, replace:

```rust

mod painted;
```

with:

```rust

mod border;
mod painted;
```

In `src/tui/draw/mod.rs`, replace:

```rust
    use crate::domain::types::Dataset;
```

with:

```rust
    use crate::domain::types::Dataset;
    use crate::theme::Theme;
```

In `src/tui/draw/mod.rs`, replace:

```rust
        let (menu, facts) = split(body, &app, AFTERNOON);
```

with:

```rust
        let FrameAreas {
            header: facts,
            body: menu,
            ..
        } = split_now(body, &app, MENU_FLOOR, AFTERNOON);
```

In `src/tui/draw/mod.rs`, replace:

```rust
        let (short_menu, _) = split(Rect::new(0, 1, 100, 28), &app, AFTERNOON);
```

with:

```rust
        let short_body = Rect::new(0, 1, 100, 28);
        let short_menu = split_now(short_body, &app, MENU_FLOOR, AFTERNOON).body;
```

In `src/tui/draw/mod.rs`, replace:

```rust
        assert!(screen(&mut App::new(), 100, 30).contains("Huckleberry"));
```

with:

```rust
        assert!(screen(&mut App::new(), 100, 30).contains("Huckleberry"));
    }

    #[test]
    fn a_long_name_gives_way_to_where_you_are() {
        let mut data = populated();
        data.child.name = "Bartholomew Maximilian".to_owned();
        let mut app = App::new();
        app.facts.replace(data, calendar(), Units::Ml, rule());
        let drawn = screen(&mut app, 30, 24);
        let header = drawn.lines().next().expect("a header");
        assert_eq!(header, " Huckleberry · Bartholo… Home ");
```

- [ ] **Step 2: Run them**

Run: `cargo test --lib theme::border`

Expected: FAIL. It does not compile: `cannot find type 'Theme' in this scope`
and `cannot find function 'split_now' in this scope` among the errors.

- [ ] **Step 3: Give the toolkit's border the app's look**

In `src/theme/border.rs`, replace:

```rust
//! not bold, and a hint has the color of the border it sits in.
```

with:

```rust
//! not bold, and a hint has the color of the border it sits in.

use avandar_tui_kit::widgets::layout::Panel;
use avandar_tui_kit::widgets::style::{self, Role};
use ratatui::widgets::Block;

use super::{Theme, Tone};

impl Theme {
    /// The border of a panel `width` cells wide that never takes the keys.
    #[must_use]
    pub fn border(self, title: &str, width: u16) -> Block<'static> {
        Panel::new(title).to_block(width, &self.border_look(false))
    }

    /// The border of a panel that shares the keys with another one. The hint
    /// says how to get to it.
    #[must_use]
    pub fn focus_border(
        self,
        title: &str,
        hint: &str,
        is_focused: bool,
        width: u16,
    ) -> Block<'static> {
        Panel::new(title)
            .with_hint(hint)
            .with_focus(is_focused)
            .to_block(width, &self.border_look(is_focused))
    }

    /// The toolkit draws a title as `Heading` and a hint as `Muted`.
    const fn border_look(self, is_focused: bool) -> style::Theme {
        let border = if is_focused {
            Tone::Accent
        } else {
            Tone::Muted
        };
        self.shared
            .with_role(Role::Heading, self.regular_style(Tone::Heading))
            .with_role(Role::Muted, self.style(border))
    }
}
```

- [ ] **Step 4: Divide the shell**

In `src/tui/draw/mod.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::{cell_width, line_to_portable, text_to_portable};
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Paragraph};

use super::state::{App, Panel};
use crate::theme::{Theme, Tone};
```

with:

```rust
use avandar_tui_kit::widgets::layout::{
    FrameAreas, SplitAreas, SplitSettings, SplitState, split_frame,
};
use avandar_tui_kit::widgets::style::{join_to_width, line_to_portable};
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};

use super::state::{App, Panel};
use crate::theme::Tone;
```

In `src/tui/draw/mod.rs`, replace:

```rust

/// How many rows fit in the menu list, given the whole terminal.
```

with:

```rust

/// The fewest rows between the header and the keys: one line in a border.
const BODY_FLOOR: u16 = 3;

/// The Menu's share of the width. The Summary has the rest.
const MENU_PERCENT: u16 = 40;

/// How many rows fit in the menu list, given the whole terminal.
```

In `src/tui/draw/mod.rs`, replace:

```rust
    let menu = split(frame_areas(area)[1], app, at).0;
```

with:

```rust
    let menu = split_now(frame_areas(area).body, app, MENU_FLOOR, at).body;
```

In `src/tui/draw/mod.rs`, replace:

```rust

    frame.render_widget(header(app, areas[0].width), areas[0]);
    let (rows, facts) = if job.is_some() || app.dashboard.is_some() {
        split_with_floor(areas[1], app, areas[1].height / 2 + 1, at)
    } else {
        split(areas[1], app, at)
    };
    let bottom = Layout::horizontal([Constraint::Ratio(2, 5), Constraint::Ratio(3, 5)]).split(rows);
    draw_left(frame, bottom[0], app, job, at);
    summary::draw(frame, bottom[1], app, at);
    frame.render_widget(
        now::widget(&app.facts, at, facts.width.saturating_sub(2), app.theme)
            .block(block("Now", app.theme)),
        facts,
    );
    frame.render_widget(footer(app, job.is_some()), areas[2]);
```

with:

```rust
    frame.render_widget(header(app, areas.header.width), areas.header);
    // Commands and the dashboard keep the larger panel they need for input.
    let floor = if job.is_some() || app.dashboard.is_some() {
        (areas.body.height / 2 + 1).max(BODY_FLOOR)
    } else {
        MENU_FLOOR
    };
    let FrameAreas {
        header: facts,
        body: rows,
        ..
    } = split_now(areas.body, app, floor, at);
    let panels = split_panels(rows);
    draw_left(frame, panels.primary, app, job, at);
    summary::draw(frame, panels.secondary, app, at);
    frame.render_widget(
        now::widget(&app.facts, at, facts.width.saturating_sub(2), app.theme)
            .block(app.theme.border("Now", facts.width)),
        facts,
    );
    frame.render_widget(footer(app, job.is_some()), areas.footer);
```

In `src/tui/draw/mod.rs`, replace:

```rust
fn frame_areas(area: Rect) -> [Rect; 3] {
    Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(3),
        Constraint::Length(1),
    ])
    .areas(area)
```

with:

```rust
fn frame_areas(area: Rect) -> FrameAreas {
    split_frame(area, 1, 1, BODY_FLOOR)
}

/// The Menu and the Summary, side by side.
fn split_panels(area: Rect) -> SplitAreas {
    SplitState::new(SplitSettings::default().with_primary_percent(MENU_PERCENT)).areas(area)
```

In `src/tui/draw/mod.rs`, replace:

```rust
        (Some(job), _) => flow::draw(frame, area, job, app.focus == Panel::Menu, app.theme),
        (None, Some(dashboard)) => {
            let outline = panel_block("Dashboard", Panel::Menu, app.focus, app.theme);
```

with:

```rust
        (Some(job), _) => flow::draw(frame, area, job, app),
        (None, Some(dashboard)) => {
            let outline = panel_block("Dashboard", Panel::Menu, app, area.width);
```

In `src/tui/draw/mod.rs`, replace:

```rust
/// Where the Now drawer sits, and what the menu gets under it.
```

with:

```rust
/// The Now drawer as the header, and the panels under it as the body.
```

In `src/tui/draw/mod.rs`, replace:

```rust
/// to say, and gives way to the menu on a short terminal rather than the other
/// way round: the menu is the part being operated, and a drawer short of its
/// last line is still readable where a menu with no rows is not.
fn split(body: Rect, app: &App, at: f64) -> (Rect, Rect) {
    split_with_floor(body, app, MENU_FLOOR, at)
}

/// Commands and dashboards retain the larger panel they need for input.
fn split_with_floor(body: Rect, app: &App, floor: u16, at: f64) -> (Rect, Rect) {
    let room = body.height.saturating_sub(floor);
    let areas = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(now::height(&app.facts, body.width.saturating_sub(2), at).min(room)),
            Constraint::Min(3),
        ])
        .split(body);
    (areas[1], areas[0])
```

with:

```rust
/// to say, and leaves the panels `floor` rows on a short terminal rather than
/// the other way round: the menu is the part being operated, and a drawer short
/// of its last line is still readable where a menu with no rows is not.
fn split_now(body: Rect, app: &App, floor: u16, at: f64) -> FrameAreas {
    let wanted_rows = now::height(&app.facts, body.width.saturating_sub(2), at);
    split_frame(body, wanted_rows, 0, floor)
```

In `src/tui/draw/mod.rs`, replace:

```rust
    let name = text_to_portable(&name);
    let breadcrumb = app.breadcrumb();
    let used = cell_width(&name) + cell_width(&breadcrumb) + 2;
    let gap = usize::from(width).saturating_sub(used).max(1);
    Paragraph::new(Line::from(vec![
        Span::styled(format!(" {name}"), app.theme.style(Tone::Heading)),
        Span::raw(" ".repeat(gap)),
        Span::styled(breadcrumb, app.theme.style(Tone::Accent)),
    ]))
}

/// A bordered block with a title, which every widget uses.
fn block(title: &str, theme: Theme) -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_style(theme.style(Tone::Muted))
        .title(Span::styled(
            format!(" {title} "),
            theme.regular_style(Tone::Heading),
        ))
```

with:

```rust
    let name = app.theme.line(Tone::Heading, format!(" {name}"));
    let breadcrumb = app.theme.line(Tone::Accent, app.breadcrumb());
    // As far from the right edge as the name is from the left one.
    Paragraph::new(join_to_width(&name, &breadcrumb, width.saturating_sub(1)))
```

In `src/tui/draw/mod.rs`, replace:

```rust
fn panel_block(title: &str, panel: Panel, focused: Panel, theme: Theme) -> Block<'static> {
    let is_focused = panel == focused;
    block(title, theme)
        .border_type(if is_focused {
            BorderType::Thick
        } else {
            BorderType::Plain
        })
        .border_style(theme.style(if is_focused {
            Tone::Accent
        } else {
            Tone::Muted
        }))
        .title_bottom(match panel {
            Panel::Menu => " Alt+←/h/a focus ",
            Panel::Summary => " Alt+→/l/d focus ",
        })
```

with:

```rust
fn panel_block(title: &str, panel: Panel, app: &App, width: u16) -> Block<'static> {
    let hint = match panel {
        Panel::Menu => "Alt+←/h/a focus",
        Panel::Summary => "Alt+→/l/d focus",
    };
    app.theme
        .focus_border(title, hint, panel == app.focus, width)
```

In `src/tui/draw/menu.rs`, replace:

```rust
    let outline = panel_block(app.title(), super::Panel::Menu, app.focus, app.theme);
```

with:

```rust
    let outline = panel_block(app.title(), super::Panel::Menu, app, area.width);
```

In `src/tui/draw/flow.rs`, replace:

```rust
use crate::theme::Theme;
use crate::tui::job::Job;
```

with:

```rust
use crate::tui::job::Job;
use crate::tui::state::App;
```

In `src/tui/draw/flow.rs`, replace:

```rust
pub fn draw(frame: &mut Frame, area: Rect, job: &Job, is_focused: bool, theme: Theme) {
    let focus = if is_focused {
        Panel::Menu
    } else {
        Panel::Summary
    };
    let outline = panel_block(job.title(), Panel::Menu, focus, theme);
```

with:

```rust
pub fn draw(frame: &mut Frame, area: Rect, job: &Job, app: &App) {
    let outline = panel_block(job.title(), Panel::Menu, app, area.width);
```

- [ ] **Step 5: Place the two modals**

In `src/tui/draw/summary.rs`, replace:

```rust

use ratatui::{Frame, layout::Rect, text::Line, widgets::Paragraph};
```

with:

```rust

use avandar_tui_kit::widgets::layout::inset_rect;
use ratatui::{Frame, layout::Rect, text::Line, widgets::Paragraph};
```

In `src/tui/draw/summary.rs`, replace:

```rust
    let outline = panel_block("Summary", Panel::Summary, app.focus, app.theme);
```

with:

```rust
    let outline = panel_block("Summary", Panel::Summary, app, area.width);
```

In `src/tui/draw/summary.rs`, replace:

```rust
pub const fn comparison_area(area: Rect) -> Rect {
    let horizontal = if area.width >= 60 { 2 } else { 0 };
    let vertical = if area.height >= 18 { 1 } else { 0 };
    Rect::new(
        area.x + horizontal,
        area.y + vertical,
        area.width.saturating_sub(horizontal * 2),
        area.height.saturating_sub(vertical * 2),
    )
```

with:

```rust
pub fn comparison_area(area: Rect) -> Rect {
    let horizontal = if area.width >= 60 { 2 } else { 0 };
    let vertical = u16::from(area.height >= 18);
    inset_rect(area, horizontal, vertical)
```

In `src/tui/draw/summary.rs`, replace:

```rust
    let outline = super::block("Cumulative comparison", theme);
```

with:

```rust
    let outline = theme.border("Cumulative comparison", area.width);
```

In `src/tui/draw/version.rs`, replace:

```rust
use ratatui::Frame;
use ratatui::layout::{Alignment, Rect};
```

with:

```rust
use avandar_tui_kit::widgets::layout::centered_rect;
use ratatui::Frame;
use ratatui::layout::{Alignment, Rect, Size};
```

In `src/tui/draw/version.rs`, delete:

```rust
use super::block;
```

In `src/tui/draw/version.rs`, replace:

```rust
pub const fn area(terminal: Rect) -> Rect {
    let width = if terminal.width < 64 {
        terminal.width
    } else {
        64
    };
    let height = if terminal.height < 12 {
        terminal.height
    } else {
        12
    };
    Rect::new(
        terminal.x + (terminal.width - width) / 2,
        terminal.y + (terminal.height - height) / 2,
        width,
        height,
    )
```

with:

```rust
pub fn area(terminal: Rect) -> Rect {
    centered_rect(terminal, Size::new(64, 12))
```

In `src/tui/draw/version.rs`, replace:

```rust
    let outline = block("Version", theme);
```

with:

```rust
    let outline = theme.border("Version", modal.width);
```

- [ ] **Step 6: Divide the dashboard**

In `src/dashboard/draw/mod.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::line_to_portable;
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Tabs};
```

with:

```rust
use avandar_tui_kit::widgets::layout::split_frame;
use avandar_tui_kit::widgets::style::line_to_portable;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Tabs};
```

In `src/dashboard/draw/mod.rs`, replace:

```rust
    let areas = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(6),
            Constraint::Length(1),
        ])
        .split(area);

    frame.render_widget(tab_bar(state, theme), areas[0]);
    match state.tab {
        Tab::Now => draw_now(frame, areas[1], state, units, at, theme),
        Tab::Sleep => draw_sleep(frame, areas[1], state, at, theme),
        Tab::Feeding => draw_feeding(frame, areas[1], state, units, at, theme),
        Tab::Diapers => draw_diapers(frame, areas[1], state, at, theme),
        Tab::Log => draw_log(frame, areas[1], state, units, theme),
    }
    frame.render_widget(status_bar(state, at, theme), areas[2]);
```

with:

```rust
    let areas = split_frame(area, 1, 1, 6);
    frame.render_widget(tab_bar(state, theme), areas.header);
    match state.tab {
        Tab::Now => draw_now(frame, areas.body, state, units, at, theme),
        Tab::Sleep => draw_sleep(frame, areas.body, state, at, theme),
        Tab::Feeding => draw_feeding(frame, areas.body, state, units, at, theme),
        Tab::Diapers => draw_diapers(frame, areas.body, state, at, theme),
        Tab::Log => draw_log(frame, areas.body, state, units, theme),
    }
    frame.render_widget(status_bar(state, at, theme), areas.footer);
```

In `src/dashboard/draw/mod.rs`, delete:

```rust
}

/// A bordered block with a title, which every panel uses.
pub(super) fn bordered(title: &str, theme: Theme) -> Block<'_> {
    Block::default()
        .borders(Borders::ALL)
        .border_style(theme.style(Tone::Muted))
        .title(Span::styled(
            format!(" {title} "),
            theme.regular_style(Tone::Heading),
        ))
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::{WidthLimit, line_to_portable};
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
```

with:

```rust
use avandar_tui_kit::widgets::layout::{split_drawer, split_frame};
use avandar_tui_kit::widgets::style::{WidthLimit, line_to_portable};
use ratatui::Frame;
use ratatui::layout::{Constraint, Rect};
```

In `src/dashboard/draw/panels.rs`, delete:

```rust
use super::bordered;

```

In `src/dashboard/draw/panels.rs`, replace:

```rust
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(9), Constraint::Min(4)])
        .split(area);
```

with:

```rust
    let areas = split_frame(area, 9, 0, 4);
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
    frame.render_widget(Paragraph::new(lines).block(bordered("Now", theme)), rows[0]);
    draw_stripe_chart(frame, rows[1], state, at, 7, theme);
```

with:

```rust
    let outline = theme.border("Now", areas.header.width);
    frame.render_widget(Paragraph::new(lines).block(outline), areas.header);
    draw_stripe_chart(frame, areas.body, state, at, 7, theme);
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
    let panel = bordered("Where sleep lands", theme);
```

with:

```rust
    let panel = theme.border("Where sleep lands", area.width);
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
) {
    let rows = summaries::build(&state.dataset, &state.calendar, state.rule, at, state.days);
    let areas = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(6), Constraint::Length(3)])
        .split(area);

```

with:

```rust
) {
    let rows = summaries::build(&state.dataset, &state.calendar, state.rule, at, state.days);
    let areas = split_drawer(area, 3, 6);

```

In `src/dashboard/draw/panels.rs`, replace:

```rust
        .block(bordered("Feeding", theme)),
        areas[0],
```

with:

```rust
        .block(theme.border("Feeding", area.width)),
        areas.main,
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
        .collect();
    frame.render_widget(
```

with:

```rust
        .collect();
    let chart_title = format!("Milk per day ({unit} by bottle)");
    frame.render_widget(
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
            .block(bordered(&format!("Milk per day ({unit} by bottle)"), theme)),
        areas[1],
```

with:

```rust
            .block(theme.border(&chart_title, area.width)),
        areas.drawer,
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
pub(super) fn draw_diapers(frame: &mut Frame, area: Rect, state: &State, at: f64, theme: Theme) {
    let rows = summaries::build(&state.dataset, &state.calendar, state.rule, at, state.days);
    let areas = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(6), Constraint::Length(3)])
        .split(area);

```

with:

```rust
pub(super) fn draw_diapers(frame: &mut Frame, area: Rect, state: &State, at: f64, theme: Theme) {
    let rows = summaries::build(&state.dataset, &state.calendar, state.rule, at, state.days);
    let areas = split_drawer(area, 3, 6);

```

In `src/dashboard/draw/panels.rs`, replace:

```rust
        .block(bordered("Diapers", theme)),
        areas[0],
```

with:

```rust
        .block(theme.border("Diapers", area.width)),
        areas.main,
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
            .block(bordered("Wet diapers per day", theme)),
        areas[1],
```

with:

```rust
            .block(theme.border("Wet diapers per day", area.width)),
        areas.drawer,
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
                .block(bordered("Log", theme)),
```

with:

```rust
                .block(theme.border("Log", area.width)),
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
    frame.render_widget(Paragraph::new(lines).block(bordered(&title, theme)), area);
```

with:

```rust
    frame.render_widget(
        Paragraph::new(lines).block(theme.border(&title, area.width)),
        area,
    );
```

- [ ] **Step 7: Run the tests**

Run: `cargo test --lib && cargo test --test version_modal`

Expected: PASS.

- [ ] **Step 8: Commit**

```sh
git add src
git commit -m "refactor: divide the screen with the toolkit's layout"
```

### Task 2: The dashboard's tabs

**Files:**

- Change and test: `src/dashboard/state.rs`, `src/dashboard/draw/mod.rs`
- Test: `src/tui/draw/mod.rs`, `src/tui/input.rs`, `tests/menu_choices.rs`,
  `tests/mixed_diapers.rs`, `tests/volume_units.rs`

- [ ] **Step 1: Write the failing tests**

In `src/dashboard/state.rs`, delete:

```rust
mod tabs {
    use super::*;

    #[test]
    fn tabbing_past_the_last_tab_wraps_to_the_first() {
        assert_eq!(Tab::Log.next(), Tab::Now);
        assert_eq!(Tab::Now.previous(), Tab::Log);
    }

    #[test]
    fn a_number_key_selects_the_tab_at_that_position() {
        assert_eq!(Tab::from_digit('1'), Some(Tab::Now));
        assert_eq!(Tab::from_digit('5'), Some(Tab::Log));
        assert_eq!(Tab::from_digit('6'), None);
        assert_eq!(Tab::from_digit('0'), None);
    }

    #[test]
    fn every_tab_has_a_title_and_knows_where_it_sits() {
        for (position, tab) in Tab::ALL.into_iter().enumerate() {
            assert!(!tab.title().is_empty());
            assert_eq!(tab.index(), position);
        }
    }
}

#[cfg(test)]
```

In `src/dashboard/state.rs`, replace:

```rust
        assert_eq!(state.tab, Tab::Sleep);
        state.apply(press(KeyCode::BackTab));
        assert_eq!(state.tab, Tab::Now);
```

with:

```rust
        assert_eq!(state.tab(), Tab::Sleep);
        state.apply(press(KeyCode::BackTab));
        assert_eq!(state.tab(), Tab::Now);
```

In `src/dashboard/state.rs`, replace:

```rust
        assert_eq!(state.tab, Tab::Sleep);
        state.apply(press(KeyCode::Char('h')));
        assert_eq!(state.tab, Tab::Now);
```

with:

```rust
        assert_eq!(state.tab(), Tab::Sleep);
        state.apply(press(KeyCode::Char('h')));
        assert_eq!(state.tab(), Tab::Now);
```

In `src/dashboard/state.rs`, replace:

```rust
        assert_eq!(state.tab, Tab::Log);
```

with:

```rust
        assert_eq!(state.tab(), Tab::Log);
```

In `src/dashboard/state.rs`, replace:

```rust
        state.apply(press(KeyCode::Char('z')));
        assert_eq!(state.tab, Tab::Now);
```

with:

```rust
        state.apply(press(KeyCode::Char('z')));
        assert_eq!(state.tab(), Tab::Now);
```

In `src/dashboard/state.rs`, replace:

```rust

    use super::*;
```

with:

```rust

    use avandar_tui_kit::widgets::style::WidthLimit;

    use super::*;
```

In `src/dashboard/state.rs`, replace:

```rust

    fn press(character: char) -> KeyEvent {
```

with:

```rust

    /// The same dashboard on its own, or inside the shell.
    fn state_where(in_panel: bool) -> State {
        let state = state();
        if in_panel { state.in_panel() } else { state }
    }

    fn ids(state: &State) -> Vec<Tab> {
        state.tabs.tabs().iter().map(|tab| tab.id).collect()
    }

    fn press(character: char) -> KeyEvent {
```

In `src/dashboard/state.rs`, replace:

```rust
        assert_eq!(state().tabs(), Tab::ALL);
        assert_eq!(state().tab, Tab::Now);
```

with:

```rust
        assert_eq!(ids(&state()), Tab::ALL);
        assert_eq!(state().tab(), Tab::Now);
```

In `src/dashboard/state.rs`, replace:

```rust
            state.tabs(),
```

with:

```rust
            ids(&state),
```

In `src/dashboard/state.rs`, replace:

```rust
        assert_eq!(state.tab, Tab::Sleep, "so it opens on the first one left");
```

with:

```rust
        assert_eq!(state.tab(), Tab::Sleep, "so it opens on the first one left");
```

In `src/dashboard/state.rs`, replace:

```rust
            assert_eq!(state.tab, expected, "{digit}");
        }
        state.apply(press('5'));
        assert_eq!(state.tab, Tab::Log, "there is no fifth tab to go to");
```

with:

```rust
            assert_eq!(state.tab(), expected, "{digit}");
        }
        state.apply(press('5'));
        assert_eq!(state.tab(), Tab::Log, "there is no fifth tab to go to");
```

In `src/dashboard/state.rs`, replace:

```rust
        assert_eq!(state.tab, Tab::Sleep);
        state.apply(press('h'));
        assert_eq!(state.tab, Tab::Log, "back from the first is the last");
        state.apply(press('l'));
        assert_eq!(state.tab, Tab::Sleep, "and on from the last is the first");
```

with:

```rust
        assert_eq!(state.tab(), Tab::Sleep);
        state.apply(press('h'));
        assert_eq!(state.tab(), Tab::Log, "back from the first is the last");
        state.apply(press('l'));
        assert_eq!(state.tab(), Tab::Sleep, "and on from the last is the first");
```

In `src/dashboard/state.rs`, replace:

```rust
            for tab in Tab::ALL {
                for (letter, expected) in [('s', 3), ('S', 3), ('w', 1), ('W', 1)] {
                    let mut state = state();
                    state.in_panel = in_panel;
                    state.tab = tab;
                    state.scroll = 2;
                    assert!(state.apply(press(letter)));
                    assert_eq!(state.tab, tab);
```

with:

```rust
            for tab in ids(&state_where(in_panel)) {
                for (letter, expected) in [('s', 3), ('S', 3), ('w', 1), ('W', 1)] {
                    let mut state = state_where(in_panel);
                    state.tabs.select(&tab);
                    state.scroll = 2;
                    assert!(state.apply(press(letter)));
                    assert_eq!(state.tab(), tab);
```

In `src/dashboard/state.rs`, replace:

```rust
                let mut state = state();
                state.in_panel = in_panel;
                state.tab = Tab::Feeding;
                state.scroll = 2;
                assert!(state.apply(KeyEvent::new(KeyCode::Char(letter), KeyModifiers::CONTROL)));
                assert_eq!(state.tab, Tab::Feeding, "ctrl-{letter}");
```

with:

```rust
                let mut state = state_where(in_panel);
                state.tabs.select(&Tab::Feeding);
                state.scroll = 2;
                assert!(state.apply(KeyEvent::new(KeyCode::Char(letter), KeyModifiers::CONTROL)));
                assert_eq!(state.tab(), Tab::Feeding, "ctrl-{letter}");
```

In `src/dashboard/state.rs`, replace:

```rust
                let mut state = state();
                state.in_panel = in_panel;
                state.tab = tab;
                state.scroll = 2;
                assert!(state.apply(press(letter)));
                assert_eq!(state.tab, expected, "{letter} on {tab:?}");
```

with:

```rust
                let mut state = state_where(in_panel);
                state.tabs.select(&tab);
                state.scroll = 2;
                assert!(state.apply(press(letter)));
                assert_eq!(state.tab(), expected, "{letter} on {tab:?}");
```

In `src/dashboard/state.rs`, replace:

```rust
        let drawn = crate::dashboard::draw::tab_titles(&state().in_panel());
        assert!(!drawn.contains(&"Now"), "{drawn:?}");
        assert_eq!(drawn, ["Sleep", "Feeding", "Diapers", "Log"]);
```

with:

```rust
        for (state, bar) in [
            (state(), " 1 Now │ 2 Sleep │ 3 Feeding │ 4 Diapers │ 5 Log "),
            (
                state().in_panel(),
                " 1 Sleep │ 2 Feeding │ 3 Diapers │ 4 Log ",
            ),
        ] {
            let theme = crate::theme::Theme::dark(false).shared();
            let drawn = state.tabs.to_lines(WidthLimit::Natural, &theme);
            assert_eq!(drawn[0].to_string(), bar);
        }
    }

    #[test]
    fn a_number_without_a_tab_leaves_the_list_where_it_is() {
        let mut state = state().in_panel();
        state.tabs.select(&Tab::Log);
        state.scroll = 2;
        for digit in ['0', '5', '9'] {
            state.apply(press(digit));
            assert_eq!((state.tab(), state.scroll), (Tab::Log, 2), "{digit}");
        }
        state.apply(press('4'));
        assert_eq!(state.scroll, 0, "its own number goes back to the top");
```

In `src/dashboard/draw/mod.rs`, replace:

```rust
    use ratatui::backend::TestBackend;
```

with:

```rust
    use ratatui::backend::TestBackend;
    use ratatui::buffer::Cell;
    use ratatui::style::Modifier;
```

In `src/dashboard/draw/mod.rs`, replace:

```rust
        state.tab = tab;
```

with:

```rust
        state.tabs.select(&tab);
```

In `src/dashboard/draw/mod.rs`, replace:

```rust
                "the {} tab does not name itself",
                tab.title()
            );
        }
    }
```

with:

```rust
                "the {} tab does not name itself",
                tab.title()
            );
        }
    }

    /// The row of tabs with the last one open.
    fn tabs_with_the_log_open(width: u16, theme: Theme) -> Vec<Cell> {
        let calendar = Calendar::new("America/New_York").expect("a real timezone");
        let mut state = State::new(populated(), calendar, 7);
        state.tabs.select(&Tab::Log);
        let mut terminal = Terminal::new(TestBackend::new(width, 30)).expect("a test terminal");
        terminal
            .draw(|frame| draw(frame, &state, Units::Ml, AFTERNOON, theme))
            .expect("a frame");
        let buffer = terminal.backend().buffer();
        (0..width)
            .map(|column| buffer[(column, 0)].clone())
            .collect()
    }

    #[test]
    fn the_open_log_tab_shows_at_every_width_and_without_color() {
        for theme in [Theme::dark(true), Theme::from_background(None, true)] {
            for (width, shown) in [
                (80, " 1 Now │ 2 Sleep │ 3 Feeding │ 4 Diapers │ 5 Log"),
                (40, "… Sleep │ 3 Feeding │ 4 Diapers │ 5 Log"),
                (12, "…rs │ 5 Log"),
                (7, "…5 Log"),
                (5, "…5 L…"),
                (3, "…5…"),
            ] {
                let cells = tabs_with_the_log_open(width, theme);
                let row: String = cells.iter().map(Cell::symbol).collect();
                assert_eq!(row.trim_end(), shown, "{width}");
            }
        }
    }

    #[test]
    fn only_the_name_of_the_open_tab_is_a_heading() {
        let theme = Theme::dark(true);
        let [heading, accent] = [Tone::Heading, Tone::Accent].map(|tone| theme.style(tone));
        for width in [80, 40] {
            let cells = tabs_with_the_log_open(width, theme);
            let mut open: Vec<&Cell> = cells
                .iter()
                .rev()
                .skip_while(|cell| cell.symbol() == " ")
                .collect();
            let others = open.split_off(3);
            for (cells, look) in [(open, heading), (others, accent)] {
                for cell in cells.iter().filter(|cell| cell.symbol() != " ") {
                    let is_bold = look.add_modifier.contains(Modifier::BOLD);
                    assert_eq!(Some(cell.fg), look.fg, "{cell:?}");
                    assert_eq!(cell.modifier.contains(Modifier::BOLD), is_bold);
                }
            }
        }
    }
```

In `src/tui/draw/mod.rs`, replace:

```rust
    use crate::cli::Units;
```

with:

```rust
    use crate::cli::Units;
    use crate::dashboard::Tab;
```

In `src/tui/draw/mod.rs`, replace:

```rust
    #[test]
    fn only_the_now_drawer_shows_freshness_with_any_dashboard_tab_open() {
```

with:

```rust
    #[test]
    fn the_dashboard_tab_that_shows_is_in_view_beside_the_summary() {
        let mut app = loaded();
        app.open_dashboard(7);
        for (tab, name) in Tab::ALL[1..]
            .iter()
            .zip(["1 Sleep", "2 Feeding", "3 Diapers", "4 Log"])
        {
            app.dashboard.as_mut().unwrap().tabs.select(tab);
            for width in [80, 60, 40] {
                let drawn = screen(&mut app, width, 24);
                assert!(drawn.contains(name), "{width}: {drawn}");
            }
        }
    }

    #[test]
    fn only_the_now_drawer_shows_freshness_with_any_dashboard_tab_open() {
```

In `src/tui/draw/mod.rs`, replace:

```rust
        for tab in app.dashboard.as_ref().unwrap().tabs() {
            app.dashboard.as_mut().unwrap().tab = *tab;
```

with:

```rust
        for tab in &Tab::ALL[1..] {
            app.dashboard.as_mut().unwrap().tabs.select(tab);
```

In `src/tui/draw/mod.rs`, replace:

```rust
        for tab in crate::dashboard::Tab::ALL {
            let mut app = loaded();
            app.open_dashboard(7);
            app.dashboard.as_mut().expect("just opened").tab = tab;
```

with:

```rust
        for tab in &Tab::ALL[1..] {
            let mut app = loaded();
            app.open_dashboard(7);
            app.dashboard.as_mut().unwrap().tabs.select(tab);
```

In `src/tui/input.rs`, replace:

```rust
        let tab = |app: &App| app.dashboard.as_ref().expect("just opened").tab;
```

with:

```rust
        let tab = |app: &App| app.dashboard.as_ref().expect("just opened").tab();
```

In `tests/menu_choices.rs`, replace:

```rust
        assert!(
            matches!(
                action_for_tab(key(KeyCode::Char('h')), tab),
                Action::Show(_)
            ),
            "`h` is left, not down, on the {} tab",
            tab.title()
        );
        assert!(matches!(
            action_for_tab(key(KeyCode::Left), tab),
            Action::Show(_)
        ));
        assert!(matches!(
            action_for_tab(key(KeyCode::Char('l')), tab),
            Action::Show(_)
        ));
```

with:

```rust
        for (code, steps) in [
            (KeyCode::Char('h'), -1),
            (KeyCode::Left, -1),
            (KeyCode::Char('l'), 1),
        ] {
            assert_eq!(
                action_for_tab(key(code), tab),
                Action::MoveTabs(steps),
                "{code:?} on the {} tab",
                tab.title()
            );
        }
```

In `tests/mixed_diapers.rs`, replace:

```rust
    state.tab = Tab::Diapers;
```

with:

```rust
    state.tabs.select(&Tab::Diapers);
```

In `tests/volume_units.rs`, replace:

```rust
        state.tab = Tab::Log;
```

with:

```rust
        state.tabs.select(&Tab::Log);
```

- [ ] **Step 2: Run them**

Run: `cargo test --lib dashboard`

Expected: FAIL. It does not compile: `no method named 'tab' found for struct
'dashboard::state::State' in the current scope`.

- [ ] **Step 3: Hold the tabs**

In `src/dashboard/state.rs`, replace:

```rust

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

with:

```rust

use avandar_tui_kit::widgets::layout::{self, TabStripSettings, TabsState};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

In `src/dashboard/state.rs`, delete:

```rust

    /// Where this tab sits on the bar.
    #[must_use]
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|tab| *tab == self).unwrap_or(0)
    }

    /// The next tab, wrapping at the end. Wrapping rather than stopping,
    /// because a person holding tab expects to cycle, not to get stuck.
    #[must_use]
    pub fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % Self::ALL.len()]
    }

    /// The previous tab, wrapping at the start.
    #[must_use]
    pub fn previous(self) -> Self {
        Self::ALL[(self.index() + Self::ALL.len() - 1) % Self::ALL.len()]
    }

    /// The tab a number key selects, counting from one.
    #[must_use]
    pub fn from_digit(digit: char) -> Option<Self> {
        digit
            .to_digit(10)
            .and_then(|number| number.checked_sub(1))
            .and_then(|index| Self::ALL.get(index as usize).copied())
    }
```

In `src/dashboard/state.rs`, replace:

```rust
    /// Go to a tab.
    Show(Tab),
```

with:

```rust
    /// Move this many tabs to the right, or to the left when it is negative.
    MoveTabs(i32),
    /// Go to the tab with this number, counting from one.
    ShowTab(usize),
```

In `src/dashboard/state.rs`, replace:

```rust
        KeyCode::Tab | KeyCode::Right | KeyCode::Char('l' | 'L' | 'd' | 'D') => {
            Action::Show(Tab::Now.next())
        }
        KeyCode::BackTab | KeyCode::Left | KeyCode::Char('h' | 'H' | 'a' | 'A') => {
            Action::Show(Tab::Now.previous())
```

with:

```rust
        KeyCode::Tab | KeyCode::Right | KeyCode::Char('l' | 'L' | 'd' | 'D') => Action::MoveTabs(1),
        KeyCode::BackTab | KeyCode::Left | KeyCode::Char('h' | 'H' | 'a' | 'A') => {
            Action::MoveTabs(-1)
```

In `src/dashboard/state.rs`, replace:

```rust
        KeyCode::Char(digit @ '1'..='9') => {
            Tab::from_digit(digit).map_or(Action::Ignore, Action::Show)
        }
```

with:

```rust
        KeyCode::Char(digit) => digit
            .to_digit(10)
            .map_or(Action::Ignore, |number| Action::ShowTab(number as usize)),
```

In `src/dashboard/state.rs`, replace:

```rust
    /// Which screen is showing.
    pub tab: Tab,
```

with:

```rust
    /// The tabs there are, and which one is showing.
    pub tabs: TabsState<Tab>,
```

In `src/dashboard/state.rs`, replace:

```rust
    pub const fn new(dataset: Dataset, calendar: Calendar, days: usize) -> Self {
```

with:

```rust
    pub fn new(dataset: Dataset, calendar: Calendar, days: usize) -> Self {
        let first_tab = layout::Tab::permanent(Tab::Now, Tab::Now.title());
        let settings = TabStripSettings::default().with_separator(" │ ");
        let mut tabs = TabsState::new(first_tab).with_settings(settings);
        tabs.replace_tabs(create_tabs(&Tab::ALL));
```

In `src/dashboard/state.rs`, replace:

```rust
            tab: Tab::Now,
```

with:

```rust
            tabs,
```

In `src/dashboard/state.rs`, replace:

```rust
    pub const fn in_panel(mut self) -> Self {
        self.in_panel = true;
        self.tab = Tab::Sleep;
```

with:

```rust
    pub fn in_panel(mut self) -> Self {
        self.in_panel = true;
        self.tabs.replace_tabs(create_tabs(&Tab::ALL[1..]));
```

In `src/dashboard/state.rs`, replace:

```rust
    /// The tabs this dashboard has, in the order they appear.
    #[must_use]
    pub const fn tabs(&self) -> &'static [Tab] {
        if self.in_panel {
            // Everything but Now, which is the first.
            Tab::ALL.split_first().expect("five tabs").1
        } else {
            &Tab::ALL
        }
    }

    /// Where the tab showing sits on the bar.
    #[must_use]
    pub fn tab_index(&self) -> usize {
        self.tabs()
            .iter()
            .position(|tab| *tab == self.tab)
            .unwrap_or(0)
    }

    /// The tab a number key selects, counting from one.
    fn tab_from_digit(&self, digit: char) -> Option<Tab> {
        let index = digit.to_digit(10)?.checked_sub(1)? as usize;
        self.tabs().get(index).copied()
    }

    /// The next tab, wrapping at the end of the ones there are.
    fn next_tab(&self) -> Tab {
        let tabs = self.tabs();
        tabs[(self.tab_index() + 1) % tabs.len()]
    }

    /// The previous tab, wrapping at the start.
    fn previous_tab(&self) -> Tab {
        let tabs = self.tabs();
        tabs[(self.tab_index() + tabs.len() - 1) % tabs.len()]
```

with:

```rust
    /// The tab that is showing.
    #[must_use]
    pub fn tab(&self) -> Tab {
        *self.tabs.active_id()
```

In `src/dashboard/state.rs`, replace:

```rust
    ///
    /// Relative movement is resolved here rather than in [`action_for`],
    /// which cannot know which tab is showing.
    pub fn apply(&mut self, key: KeyEvent) -> bool {
        match action_for_tab(key, self.tab) {
```

with:

```rust
    pub fn apply(&mut self, key: KeyEvent) -> bool {
        match action_for_tab(key, self.tab()) {
```

In `src/dashboard/state.rs`, replace:

```rust
            Action::Show(_) => self.move_to(key),
            Action::Ignore => {}
        }
        true
    }

    /// Works out which tab a movement key meant.
    fn move_to(&mut self, key: KeyEvent) {
        self.tab = match key.code {
            KeyCode::Tab | KeyCode::Right | KeyCode::Char('l' | 'L' | 'd' | 'D') => self.next_tab(),
            KeyCode::BackTab | KeyCode::Left | KeyCode::Char('h' | 'H' | 'a' | 'A') => {
                self.previous_tab()
            }
            KeyCode::Char(digit) => self.tab_from_digit(digit).unwrap_or(self.tab),
            _ => self.tab,
        };
        // A tab change starts at the top: carrying a scroll offset from the
        // log onto another screen looks like a bug.
        self.scroll = 0;
```

with:

```rust
            // Another tab starts at the top: carrying a scroll offset from the
            // log onto another screen looks like a bug.
            Action::MoveTabs(steps) => {
                self.tabs.cycle(steps);
                self.scroll = 0;
            }
            Action::ShowTab(number) if (1..=self.tabs.tabs().len()).contains(&number) => {
                self.tabs.select_number(number);
                self.scroll = 0;
            }
            Action::ShowTab(_) | Action::Ignore => {}
        }
        true
```

In `src/dashboard/state.rs`, replace:

```rust
        self.refreshing = false;
    }
}
```

with:

```rust
        self.refreshing = false;
    }
}

/// What the tab bar shows for these tabs.
fn create_tabs(tabs: &[Tab]) -> Vec<layout::Tab<Tab>> {
    let to_labelled = |tab: &Tab| layout::Tab::permanent(*tab, tab.title());
    tabs.iter().map(to_labelled).collect()
}
```

- [ ] **Step 4: Draw their row**

In `src/dashboard/draw/mod.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::line_to_portable;
```

with:

```rust
use avandar_tui_kit::widgets::style::{Role, WidthLimit, line_to_portable};
```

In `src/dashboard/draw/mod.rs`, replace:

```rust
use ratatui::widgets::{Paragraph, Tabs};
```

with:

```rust
use ratatui::widgets::Paragraph;
```

In `src/dashboard/draw/mod.rs`, replace:

```rust
    frame.render_widget(tab_bar(state, theme), areas.header);
    match state.tab {
```

with:

```rust
    frame.render_widget(tab_bar(state, areas.header.width, theme), areas.header);
    match state.tab() {
```

In `src/dashboard/draw/mod.rs`, replace:

```rust
/// What the tab bar names, which is the tabs this dashboard has.
#[must_use]
pub fn tab_titles(state: &State) -> Vec<&'static str> {
    state.tabs().iter().map(|tab| tab.title()).collect()
}

/// The tab bar, with the child's name on it.
fn tab_bar(state: &State, theme: Theme) -> Tabs<'_> {
    let titles: Vec<Line<'_>> = state
        .tabs()
        .iter()
        .enumerate()
        .map(|(index, tab)| {
            Line::from(vec![
                Span::styled(format!("{} ", index + 1), theme.style(Tone::Muted)),
                Span::raw(tab.title()),
            ])
        })
        .collect();
    Tabs::new(titles)
        .select(state.tab_index())
        .style(theme.style(Tone::Accent))
        .highlight_style(theme.style(Tone::Heading))
        .divider(Span::styled("│", theme.style(Tone::Muted)))
```

with:

```rust
/// The tabs on one row, where the one that is showing is always in view.
///
/// A name has the color it always had: the tab that is showing is a heading
/// and the others are something to press.
fn tab_bar(state: &State, width: u16, theme: Theme) -> Paragraph<'static> {
    let look = theme
        .shared()
        .with_role(Role::Accent, theme.style(Tone::Heading))
        .with_role(Role::Muted, theme.style(Tone::Accent));
    Paragraph::new(state.tabs.to_lines(WidthLimit::Cells(width), &look))
```

- [ ] **Step 5: Run the tests**

Run: `cargo test --lib && cargo test --test menu_choices --test mixed_diapers --test volume_units`

Expected: PASS.

- [ ] **Step 6: Commit**

```sh
git add src tests
git commit -m "refactor: hold the dashboard's tabs in the toolkit"
```

### Task 3: Finish

**Files:**

- Change: `docs/architecture.md`, `docs/tui.md`, `docs/dashboards.md`,
  `docs/decisions.md`

- [ ] **Step 1: Docs**

In `docs/architecture.md`, replace:

```markdown
| `tui/draw/mod.rs` | the frame, and where the widgets go in it. |
```

with:

```markdown
| `tui/draw/mod.rs` | the frame, and where the widgets go in it. `avandar-tui-kit` divides the screen; how many rows each part keeps is decided here. |
```

In `docs/architecture.md`, replace:

```markdown
| `avandar-tui-kit` (`charts`, `document`, `tasks`, `term`, `tokio`, `widgets`) | Taking the terminal and giving it back, after a crash too, and waiting for a key or a whole paste. Running one read or check off the event loop, keeping the last good reading, and queuing what is typed ahead. Measuring, cutting and wrapping text in terminal cells. The palettes, and the look of the eleven roles every app has. Bars, sparklines, stripes, columns, line plots, the browsable table and receipt tables. The text of the pager. The table of the shell's keys, and which layer of the screen takes one. Pinned to one commit. |
```

with:

```markdown
| `avandar-tui-kit` (`charts`, `document`, `tasks`, `term`, `tokio`, `widgets`) | Taking the terminal and giving it back, after a crash too, and waiting for a key or a whole paste. Running one read or check off the event loop, keeping the last good reading, and queuing what is typed ahead. Measuring, cutting and wrapping text in terminal cells. The palettes, and the look of the eleven roles every app has. Bars, sparklines, stripes, columns, line plots, the browsable table and receipt tables. The text of the pager. The table of the shell's keys, and which layer of the screen takes one. Dividing the screen, the borders of its panels, and the dashboard's tabs. Pinned to one commit. |
```

In `docs/tui.md`, replace:

```markdown
a thin muted border. Content never dims when focus moves. Focus chords work
```

with:

```markdown
a thin muted border, and each has its hint in the color of its border. A title
or a hint too wide for its panel ends in an ellipsis. Content never dims when
focus moves. Focus chords work
```

In `docs/dashboards.md`, replace:

```markdown
the permanent Now drawer already shows it. Standalone `h dash` retains the timer.

| Key | Does |
```

with:

```markdown
the permanent Now drawer already shows it. Standalone `h dash` retains the timer.

The row of tabs always shows the whole name of the tab that is open. Where the
row is too narrow for every name, it ends or begins with an ellipsis.

| Key | Does |
```

In `docs/decisions.md`, replace:

```markdown
**Revisit when.** A panel is added that takes keys before another one does.
```

with:

```markdown
**Revisit when.** A panel is added that takes keys before another one does.

## The screen is divided by a shared toolkit, and this tool says how

**Decision.** Where the header, the drawer, the two panels, the modals and the
parts of a dashboard tab go is worked out by the layout functions of
`avandar-tui-kit`. The dashboard's tabs are its `TabsState`. The borders are its
`Panel`, with the looks this tool gives a title and a hint, in
`theme/border.rs`. Every number stays here: which rows are given up first, two
fifths for the Menu, how large a modal is.

**Why.** The shell and the dashboard each had their own function for the same
border, and the arithmetic of a centered box is not about a baby. What gives
way on a short terminal is, so that is still said in `tui/draw/mod.rs`.

**Consequences.** Every rectangle is where it was, at every size. A title that
does not fit says so with an ellipsis, and a long name in the header is cut
before the place you are in. The open tab of the dashboard is always in view:
beside the Summary at 80 columns, `Log` used to be outside its panel. The
numbers of the tabs and the lines between them have the color of the names.

**Revisit when.** A third panel shares the bottom of the screen.
```

- [ ] **Step 2: Checks**

Run:

```sh
export RUSTUP_TOOLCHAIN=1.95.0
just check
cargo test --locked
python3 tests/support/piped_output.py "$BEFORE/huckleberry-cli" target/debug/huckleberry-cli
python3 tests/support/interactive_pty.py --scenario all
grep -rnE "tab_titles|tab_index|bordered\(|Borders::|BorderType::|Layout::" src/tui src/dashboard docs
```

Expected: everything passes, with 1,499 tests in all. The comparison ends in
`158 outputs compared, 0 different`, the journeys in `PTY checks passed`, and
the last command prints nothing. Fix what they report, then run all of them
again. The journeys need `CARGO_TARGET_DIR` unset, and reach no account and no
network.

- [ ] **Step 3: Commit and push**

```sh
git add docs
git commit -m "docs: say who divides the screen and what stays here"
git push -u origin HEAD
rm -r "$BEFORE"
```

The app has no checks that run on a branch, so step 2 is what counts. Landing
means that `feat/toolkit` holds these commits. The app's `main` does not move
and nothing is published.
