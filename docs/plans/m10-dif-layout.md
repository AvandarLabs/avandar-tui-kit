# `m10-dif-layout` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** dif's two panes, the tabs of its main view, its status line and the
place of its windows come from the toolkit's `layout` family.

**Architecture:** `App` holds three values of the toolkit instead of its own:
`split` divides the screen and has the focus, `views` has the tabs of the main
view and the active one, and `status` shows a notice or what keys do. `panes.rs`
gives the two panes of the split dif's names. The tab strip says where it drew
its tabs, so a click always meets the tab a person sees.

**Tech Stack:** Rust edition 2024, `avandar-tui-kit` with the features dif has
and from the commit it has.

**Repository:** `AvandarLabs/avandar`. Every path is relative to the
repository's root, and the app is in `apps/difit-wrapper/`.

**Specs:** [roadmap, M10](../specs/roadmap.md#m10-widgets-layout-and-command),
[the adoption](../specs/avandar-tui-widgets.md#dif),
[rectangles](../specs/avandar-tui-widgets.md#rectangles-and-scrolling),
[splits](../specs/avandar-tui-widgets.md#splits),
[tabs](../specs/avandar-tui-widgets.md#tabs),
[status](../specs/avandar-tui-widgets.md#status) and
[mouse areas](../specs/avandar-tui-widgets.md#mouse-areas).

---

## Before you start

Work on a branch from `develop`, for example `feat/dif-layout`. While the pull
request of `m10-dif-commands` is open, start from its branch instead, and rebase
when it is merged.

| Needs | Command | Expected |
| --- | --- | --- |
| `m10-widget-lab`, in the toolkit commit dif has | `git clone --quiet https://github.com/AvandarLabs/avandar-tui-kit "$TOOLKIT" && git -C "$TOOLKIT" checkout --quiet "$(grep -m 1 -oE '[0-9a-f]{40}' apps/difit-wrapper/Cargo.toml)" && grep -rn 'pub enum TabsTarget' "$TOOLKIT/crates/avandar-tui-widgets/src/layout"`, after `export TOOLKIT="$(mktemp -d)/avandar-tui-kit"` | One line |
| `m10-dif-commands` | `grep -n 'fn draw_statusline' apps/difit-wrapper/src/tui/draw.rs && ls apps/difit-wrapper/src/tui/overlays.rs` | One line each |
| dif at its base passes | `cargo test --lib` in `apps/difit-wrapper` | PASS, 612 tests |

Tests that run a program in a pane start `$SHELL -ic` and wait up to 10 seconds.
A slow shell profile fails them. With zsh, `export ZDOTDIR="$(mktemp -d)"` gives
the tests an empty profile.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| The items under [Consumes](#consumes) exist with these signatures | Read `$TOOLKIT/crates/avandar-tui-widgets/src/layout/mod.rs` and the files it names | Use the name the crate has. A missing item or another meaning is a toolkit change: stop and say so. |
| dif has the features `mouse` and `widgets` of the toolkit, which together give the tabs their hit areas | `grep -A 12 'avandar-tui-kit = ' apps/difit-wrapper/Cargo.toml` | Add the missing one |
| The dif files have the shape `m10-dif-commands` left | Every edit below finds its text once | Apply the edit by its meaning |

## Interfaces

### Consumes

```rust
// avandar_tui_kit::widgets::layout
pub fn centered_rect(area: Rect, size: Size) -> Rect;
pub fn inset_rect(area: Rect, horizontal: u16, vertical: u16) -> Rect;

pub enum SplitPane { Primary, Secondary }
pub struct SplitAreas { pub primary: Rect, pub secondary: Rect }
impl Default for SplitSettings; // side by side, half each, nothing between
impl SplitState {
    pub const fn new(settings: SplitSettings) -> Self;
    pub fn areas(&self, area: Rect) -> SplitAreas;
    pub const fn focused_pane(&self) -> SplitPane;
    pub fn focus(&mut self, pane: SplitPane) -> bool;
}

impl<I> Tab<I> { pub fn permanent(id: I, label: impl Into<String>) -> Self; }
impl TabStripSettings {
    pub const fn with_numbers(self, is_numbered: bool) -> Self;
    pub fn with_separator(self, separator: impl Into<String>) -> Self;
    pub fn with_prefix(self, prefix: impl Into<String>) -> Self;
}
#[non_exhaustive]
pub enum TabsTarget<I> { Tab(I) } // Clone, PartialEq and Eq, not Copy
impl<I: Clone + Eq> TabsState<I> {
    pub fn new(first_tab: Tab<I>) -> Self;
    pub fn with_settings(self, settings: TabStripSettings) -> Self;
    pub fn active_id(&self) -> &I;
    pub fn insert(&mut self, tab: Tab<I>) -> bool;
    pub fn select(&mut self, id: &I) -> bool;
    pub fn cycle(&mut self, steps: i32) -> bool;
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a;
    pub fn register_hit_areas<T>(
        &self,
        hit_areas: &mut HitAreas<T>,
        to_target: impl FnMut(TabsTarget<I>) -> T,
    );
}

pub enum StatusTier { Flash, Background, Warning, Hint }
pub enum FlashEnd { NextKey, At(Instant) }
impl StatusLine {
    pub fn new() -> Self;
    pub fn flash(&mut self, message: Line<'static>, end: FlashEnd);
    pub fn set_hint(&mut self, message: Option<Line<'static>>);
    pub fn set_pinned(&mut self, message: Option<Line<'static>>);
    pub fn visible_tier(&self) -> Option<StatusTier>;
    pub fn tick(&mut self, now: Instant) -> StatusOutcome;
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget<'a>(&'a self, theme: &'a Theme) -> impl Widget + 'a;
}
```

### Produces

```rust
// src/tui/panes.rs
pub const DIFF_PANE: SplitPane;
pub const LLM_PANE: SplitPane;
pub fn create_split() -> SplitState;
// src/tui/main_diff_view.rs
pub fn create_view_tabs() -> TabsState<MainDiffView>;
// src/tui/mouse.rs
pub enum Target { Main(MainDiffView), Agent, Tabs(TabsTarget<MainDiffView>) }
// src/tui/app
pub struct App {
    pub split: SplitState, // was `focus: Panel`
    pub views: TabsState<MainDiffView>, // was `active_diff_view: MainDiffView`
    pub status: StatusLine, // was `notice: Option<(String, Instant)>`
    /* and what it had */
}
impl App {
    pub fn active_diff_view(&self) -> MainDiffView;
    pub fn cycle_main_view(&mut self, num_views: i32);
    pub fn show_notice(&mut self, notice: String, now: Instant);
}
```

## Files

| File, under `apps/difit-wrapper/` | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/tui/panes.rs` | Create | The two panes by name, and how they divide the screen |
| `src/tui/main_diff_view.rs` | Change, all of it | The views and their tabs |
| `src/tui/modal_layout.rs` | Delete | The toolkit centers a rectangle |
| `src/tui/draw.rs` | Change | The panes, the tabs with their key, and the status line from the toolkit |
| `src/tui/overlays.rs`, `src/tui/start_review/draw.rs` | Change | `centered_rect` of the toolkit |
| `src/tui/mouse.rs`, `src/tui/app/select.rs` | Change | The strip's own targets, and what a click on a tab does |
| `src/tui/app/mod.rs`, `src/tui/startup/mod.rs`, `src/tui/mod.rs` | Change | The three values and what changes them |
| `src/tui/app/scroll.rs`, `app/prompts.rs`, `src/tui/keys.rs`, `src/tui/event_loop.rs` | Change | The new names, and the end of a notice |
| `src/tui/app/layout_tests.rs` | Create | The tabs, the panes and the status line, by click and screen |
| `src/tui/app/command_tests.rs` | Change | The person at the screen can click, for the new tests |
| `src/tui/app/color_tests.rs`, `app/forward_tests.rs`, `app/prompts_tests.rs`, `app/retry_tests.rs`, `app/select_tests.rs`, `app/typing_tests.rs` | Change | The new names |
| `docs/architecture.md`, `docs/features.md`, `docs/testing.md` | Change | The three values, and a strip in a narrow pane |

What becomes of the tests that go: going around at the ends of the tabs and
keeping a window inside a small screen are tests of the toolkit. The labels and
their order are one test of the whole strip. The focus at launch is tested in
`panes.rs`.

## Rules for this slice

- The rules are in the repository's `AGENTS.md` and in
  `apps/difit-wrapper/AGENTS.md`. Comments never mention a plan or an earlier
  version of the code.
- Nothing moves on a screen where the tabs fit: the panes, their borders and
  titles, the `(Tab)` beside the strip, the windows and the status line look as
  they do today.
- Where they do not fit, the active name is whole and `…` stands at each cut end.
  A name wider than the whole strip is shown from its start.
- A click on a tab opens it today, and keeps doing so at every width, also after
  the screen changed its size. The hit areas are only where a name is drawn.
- One fact has one place. The focus is only in `split`, the open view only in
  `views`, a notice only in `status`.
- A key changes neither the end of a notice nor its text. It stays three
  seconds.
- The buttons and keys of the start-review question are `m12-dif-confirm`'s.

## Tasks

Commands run in `apps/difit-wrapper` unless a step says otherwise.

### Task 1: The tabs of the main view

**Files:** `src/tui/app/command_tests.rs`, `src/tui/app/layout_tests.rs`,
`src/tui/app/mod.rs`, `src/tui/main_diff_view.rs`, `src/tui/mouse.rs`,
`src/tui/draw.rs`, `src/tui/keys.rs`, `src/tui/app/scroll.rs`,
`src/tui/app/select.rs`, `src/tui/startup/mod.rs`,
`src/tui/app/color_tests.rs`, `src/tui/app/forward_tests.rs`,
`src/tui/app/select_tests.rs`

- [ ] **Step 1: Write the tests of the tabs, with a person who clicks**

In `apps/difit-wrapper/src/tui/app/command_tests.rs`, replace:

```rust
use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
```

with:

```rust
use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
```

In `apps/difit-wrapper/src/tui/app/command_tests.rs`, replace:

```rust
struct Person {
    _dir: TempDir,
    app: App,
```

with:

```rust
pub(super) struct Person {
    _dir: TempDir,
    pub(super) app: App,
```

In `apps/difit-wrapper/src/tui/app/command_tests.rs`, replace:

```rust
    fn at(width: u16, height: u16) -> Self {
```

with:

```rust
    pub(super) fn at(width: u16, height: u16) -> Self {
```

In `apps/difit-wrapper/src/tui/app/command_tests.rs`, replace:

```rust
    fn press(&mut self, code: KeyCode, modifiers: KeyModifiers) {
```

with:

```rust
    pub(super) fn press(&mut self, code: KeyCode, modifiers: KeyModifiers) {
```

In `apps/difit-wrapper/src/tui/app/command_tests.rs`, replace:

```rust
    fn screen(&mut self) -> Vec<String> {
```

with:

```rust
    pub(super) fn screen(&mut self) -> Vec<String> {
```

In `apps/difit-wrapper/src/tui/app/command_tests.rs`, replace:

```rust
    fn shows(&mut self, text: &str) -> bool {
```

with:

```rust
    pub(super) fn shows(&mut self, text: &str) -> bool {
```

In `apps/difit-wrapper/src/tui/app/command_tests.rs`, replace:

```rust
    /// Where `text` starts on the screen.
    fn find(&mut self, text: &str) -> Option<Position> {
```

with:

```rust
    /// Give the screen another size, as a terminal does while dif runs.
    pub(super) fn resize(&mut self, width: u16, height: u16) {
        self.terminal.backend_mut().resize(width, height);
    }

    /// Click the first cell of `text`, which is on the screen.
    pub(super) fn click(&mut self, text: &str) {
        let cell = self.find(text).unwrap();
        for kind in [MouseEventKind::Down, MouseEventKind::Up] {
            let event = Event::Mouse(MouseEvent {
                kind: kind(MouseButton::Left),
                column: cell.x,
                row: cell.y,
                modifiers: KeyModifiers::NONE,
            });
            dispatch_input(&mut self.app, &event, Instant::now(), &mut |_| {
                panic!("no click here copies")
            });
        }
    }

    /// Where `text` starts on the screen.
    pub(super) fn find(&mut self, text: &str) -> Option<Position> {
```

Create `apps/difit-wrapper/src/tui/app/layout_tests.rs`:

```rust
//! The two panes, the tabs of the left one and the status line, as a person
//! sees and clicks them.

use crossterm::event::{KeyCode, KeyModifiers};

use super::command_tests::Person;
use crate::tui::main_diff_view::MainDiffView;

#[test]
fn every_tab_is_on_the_screen_where_they_fit() {
    // The left half of 78 columns has 37 inside its border.
    for (width, strip) in [
        (78, "│ view · Logs · Test plan · Diff guide│"),
        (100, "│ view · Logs · Test plan · Diff guide (Tab)"),
    ] {
        let mut person = Person::at(width, 12);
        assert!(person.shows(strip), "{:#?}", person.screen());
    }
}

#[test]
fn the_tab_of_the_open_view_is_whole_before_and_after_a_resize() {
    let mut person = Person::at(100, 12);
    person.press(KeyCode::Char('h'), KeyModifiers::ALT);
    for (width, is_cut) in [(100, false), (60, true), (30, true), (78, false)] {
        person.resize(width, 12);
        for _ in 0..3 {
            let label = person.app.active_diff_view.label();
            let strip = person.screen().remove(1);
            assert!(strip.contains(label), "{label} on {width}: {strip}");
            assert_eq!(strip.contains('…'), is_cut, "on {width}: {strip}");
            person.press(KeyCode::Tab, KeyModifiers::NONE);
        }
    }
}

#[test]
fn a_name_wider_than_the_strip_is_shown_from_its_start() {
    let mut person = Person::at(60, 12);
    person.press(KeyCode::Char('h'), KeyModifiers::ALT);
    person.resize(22, 12);
    assert!(person.shows("…Diff g…"), "{:#?}", person.screen());
    person.click("Diff g");
    assert_eq!(person.app.active_diff_view, MainDiffView::Guide);

    person.press(KeyCode::Tab, KeyModifiers::NONE);
    assert!(person.shows("…Logs"), "{:#?}", person.screen());
}

#[test]
fn a_click_opens_the_tab_under_the_pointer_before_and_after_a_resize() {
    let mut person = Person::at(100, 12);
    for (width, label, view) in [
        (100, "Test plan", MainDiffView::TestPlan),
        (60, "Logs", MainDiffView::Log),
        (100, "Diff guide", MainDiffView::Guide),
        // The end of a name that the strip cuts is still its tab.
        (60, "s ·", MainDiffView::Log),
        (100, "Test plan", MainDiffView::TestPlan),
    ] {
        person.resize(width, 12);
        person.click(label);
        assert_eq!(person.app.active_diff_view, view, "{label} on {width}");
    }
}
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
mod command_tests;
```

with:

```rust
mod command_tests;
#[cfg(test)]
mod layout_tests;
```

- [ ] **Step 2: Run the tests**

Run:

```sh
cargo test --lib layout_tests
```

Expected: FAIL. Two of the four fail at an assertion, at 60 columns and at 22: the
strip ends in `Test plan · D`, then in `view · L`. The other two pass: a strip
that fits must not change, and a click already opens the tab under the pointer,
before and after a resize.

- [ ] **Step 3: Make the views tabs**

Replace all of `apps/difit-wrapper/src/tui/main_diff_view.rs` with:

```rust
//! Which view is showing in the main diff pane (the left half of the shell).
//!
//! The shell is split into the **main view** (the left "diff view") and the
//! agent pane (the right). The main view itself shows one of three things at a
//! time: the **log view** (difit's server console), the **test plan view**, or
//! the **diff guide view** (the rendered review guide). `Tab` / `Shift+Tab`
//! cycle between them, and a click on a tab opens its view.

use avandar_tui_kit::widgets::layout::{Tab, TabStripSettings, TabsState};

/// The view currently shown in the main diff pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MainDiffView {
    /// The difit server console (URL, requests, status, `dif` alerts).
    Log,
    /// The manual test plan markdown.
    TestPlan,
    /// The rendered diff guide markdown.
    Guide,
}

impl MainDiffView {
    /// The label shown in the main view's tab strip.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Log => "Logs",
            Self::TestPlan => "Test plan",
            Self::Guide => "Diff guide",
        }
    }
}

/// The main view's tabs in the order `Tab` goes through them, at the log view.
#[must_use]
pub fn create_view_tabs() -> TabsState<MainDiffView> {
    let to_tab = |view: MainDiffView| Tab::permanent(view, view.label());
    let settings = TabStripSettings::default()
        .with_prefix("view")
        .with_numbers(false)
        .with_separator(" · ");
    let mut tabs = TabsState::new(to_tab(MainDiffView::Log)).with_settings(settings);
    tabs.insert(to_tab(MainDiffView::TestPlan));
    tabs.insert(to_tab(MainDiffView::Guide));
    tabs
}

#[cfg(test)]
mod tests {
    use avandar_tui_kit::widgets::style::theme::{Palette, Theme};
    use avandar_tui_kit::widgets::style::width::WidthLimit;

    use super::create_view_tabs;

    #[test]
    fn the_strip_names_the_views_in_the_order_tab_goes_through_them() {
        let theme = Theme::from_palette(Palette::Dark);
        let strip = create_view_tabs().to_lines(WidthLimit::Natural, &theme);
        assert_eq!(strip[0].to_string(), "view · Logs · Test plan · Diff guide");
    }
}
```

- [ ] **Step 4: Draw them, and let the strip say where they are**

`TabsTarget` may get more variants, so `Target` holds it whole.

In `apps/difit-wrapper/src/tui/mouse.rs`, replace:

```rust
use avandar_tui_kit::mouse::{MouseController, MouseSettings};
```

with:

```rust
use avandar_tui_kit::mouse::{MouseController, MouseSettings};
use avandar_tui_kit::widgets::layout::TabsTarget;
```

In `apps/difit-wrapper/src/tui/mouse.rs`, replace:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
```

with:

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
```

In `apps/difit-wrapper/src/tui/mouse.rs`, replace:

```rust
    /// A tab in the main pane's view strip.
    Tab(MainDiffView),
```

with:

```rust
    /// The main pane's view strip.
    Tabs(TabsTarget<MainDiffView>),
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::width::cell_width;
```

with:

```rust
use avandar_tui_kit::widgets::style::width::{WidthLimit, cell_width};
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
    register_tabs(&mut app.hit_areas, rows[0]);
    let strip = tab_strip(app.active_diff_view, rows[0].width, &app.theme);
    f.render_widget(Paragraph::new(strip), rows[0]);
```

with:

```rust
    draw_tabs(f, rows[0], app);
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
    app.hit_areas
        .push(rows[2], Target::Main(app.active_diff_view));
```

with:

```rust
    let view = app.active_diff_view();
    app.hit_areas.push(rows[2], Target::Main(view));
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
        .filter(|target| **target == Target::Main(app.active_diff_view))
```

with:

```rust
        .filter(|target| **target == Target::Main(view))
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
    match app.active_diff_view {
```

with:

```rust
    match view {
```

In `apps/difit-wrapper/src/tui/draw.rs`, delete:

```rust
    }
}

fn register_tabs(areas: &mut avandar_tui_kit::mouse::HitAreas<Target>, strip: Rect) {
    let mut x = strip.x.saturating_add(8); // " view · "
    for view in MainDiffView::CYCLE {
        let width = u16::try_from(cell_width(view.label())).unwrap_or_default();
        let tab = Rect::new(x, strip.y, width, strip.height).intersection(strip);
        areas.push(tab, Target::Tab(view));
        x = x.saturating_add(width + 3); // " · "
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
/// The `view · Logs · Diff guide` strip, active view bold. Mirrors `tasks`.
fn tab_strip(active: MainDiffView, width: u16, theme: &Theme) -> Line<'static> {
    let dim = theme.style(Role::Muted);
    let mut spans = vec![Span::raw(" "), Span::styled("view · ", dim)];
    for (i, v) in MainDiffView::CYCLE.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled(" · ", dim));
        }
        let style = if *v == active { emphasis(theme) } else { dim };
        spans.push(Span::styled(v.label(), style));
    }
    let mut strip = Line::from(spans);
    push_keys(&mut strip, &["   (Tab)"], width, dim);
    strip
```

with:

```rust
/// Draw the `view · Logs · Diff guide` strip and make its tabs clickable. The
/// key that goes through the views stands beside it where there is room.
fn draw_tabs(f: &mut Frame, area: Rect, app: &mut App) {
    let strip = app.views.to_lines(WidthLimit::Natural, &app.theme);
    let strip_cells = strip.iter().map(Line::width).sum::<usize>();
    let strip_width = u16::try_from(strip_cells).unwrap_or(u16::MAX);
    let [_, row] = Layout::horizontal([Constraint::Length(1), Constraint::Min(0)]).areas(area);
    let [tabs, hint] =
        Layout::horizontal([Constraint::Length(strip_width), Constraint::Min(0)]).areas(row);
    f.render_widget(app.views.to_widget_mut(&app.theme), tabs);
    let mut key = Line::default();
    push_keys(
        &mut key,
        &["   (Tab)"],
        hint.width,
        app.theme.style(Role::Muted),
    );
    f.render_widget(key, hint);
    app.views
        .register_hit_areas(&mut app.hit_areas, Target::Tabs);
```

- [ ] **Step 5: Open a view by key and click**

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
use avandar_tui_kit::widgets::command::{HelpState, PaletteState, VimGrammar};
```

with:

```rust
use avandar_tui_kit::widgets::command::{HelpState, PaletteState, VimGrammar};
use avandar_tui_kit::widgets::layout::TabsState;
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
    /// Which view the main diff pane is showing (log view or diff guide view).
    pub active_diff_view: MainDiffView,
```

with:

```rust
    /// The views of the main diff pane, one of them showing.
    pub views: TabsState<MainDiffView>,
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
    /// Cycle the main diff pane to the next view (`Tab`), focusing the pane so
    /// the change is visible and its scroll keys apply.
    pub fn cycle_main_view_next(&mut self) {
        self.set_main_view(self.active_diff_view.next());
    }

    /// Cycle the main diff pane to the previous view (`Shift+Tab`).
    pub fn cycle_main_view_prev(&mut self) {
        self.set_main_view(self.active_diff_view.prev());
    }

    /// Set the active main view and focus the (left) diff pane, clearing any
    /// half-typed vim count so it never carries across a view switch.
    pub(super) const fn set_main_view(&mut self, view: MainDiffView) {
        self.active_diff_view = view;
```

with:

```rust
    /// The view the main diff pane is showing.
    #[must_use]
    pub fn active_diff_view(&self) -> MainDiffView {
        *self.views.active_id()
    }

    /// Go `num_views` views on in the main diff pane (`Tab`), or back when it is
    /// negative (`Shift+Tab`), around at the ends.
    pub fn cycle_main_view(&mut self, num_views: i32) {
        self.views.cycle(num_views);
        self.enter_main_view();
    }

    /// Show `view` in the main diff pane.
    pub(super) fn set_main_view(&mut self, view: MainDiffView) {
        self.views.select(&view);
        self.enter_main_view();
    }

    /// Focus the (left) diff pane, so the change of view is visible and its
    /// scroll keys apply, and clear any half-typed vim count so it never carries
    /// across a view switch.
    const fn enter_main_view(&mut self) {
```

In `apps/difit-wrapper/src/tui/app/select.rs`, replace:

```rust
use avandar_tui_kit::term::clipboard::CopyDelivery;
```

with:

```rust
use avandar_tui_kit::term::clipboard::CopyDelivery;
use avandar_tui_kit::widgets::layout::TabsTarget;
```

In `apps/difit-wrapper/src/tui/app/select.rs`, replace:

```rust
            Panel::Difit => Target::Main(self.active_diff_view),
```

with:

```rust
            Panel::Difit => Target::Main(self.active_diff_view()),
```

In `apps/difit-wrapper/src/tui/app/select.rs`, replace:

```rust
                target: Target::Tab(view),
```

with:

```rust
                target: Target::Tabs(TabsTarget::Tab(view)),
```

In `apps/difit-wrapper/src/tui/app/select.rs`, replace:

```rust
                    Target::Main(view) if view == self.active_diff_view => Panel::Difit,
```

with:

```rust
                    Target::Main(view) if view == self.active_diff_view() => Panel::Difit,
```

In `apps/difit-wrapper/src/tui/app/select.rs`, replace:

```rust
        let is_log_shown = self.active_diff_view == MainDiffView::Log;
        let guide = match self.active_diff_view {
```

with:

```rust
        let view = self.active_diff_view();
        let is_log_shown = view == MainDiffView::Log;
        let guide = match view {
```

In `apps/difit-wrapper/src/tui/app/select.rs`, replace:

```rust
            view: self.active_diff_view,
```

with:

```rust
            view,
```

In `apps/difit-wrapper/src/tui/app/scroll.rs`, replace:

```rust
                self.active_diff_view,
```

with:

```rust
                self.active_diff_view(),
```

In `apps/difit-wrapper/src/tui/app/scroll.rs`, replace:

```rust
    const fn active_markdown(&self) -> &Guide {
        match self.active_diff_view {
```

with:

```rust
    fn active_markdown(&self) -> &Guide {
        match self.active_diff_view() {
```

In `apps/difit-wrapper/src/tui/app/scroll.rs`, replace:

```rust
        let guide = match self.active_diff_view {
```

with:

```rust
        let guide = match self.active_diff_view() {
```

In `apps/difit-wrapper/src/tui/keys.rs`, replace:

```rust
        KeyCode::Tab => app.cycle_main_view_next(),
        KeyCode::BackTab => app.cycle_main_view_prev(),
```

with:

```rust
        KeyCode::Tab => app.cycle_main_view(1),
        KeyCode::BackTab => app.cycle_main_view(-1),
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
use super::main_diff_view::MainDiffView;
```

with:

```rust
use super::main_diff_view::create_view_tabs;
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
        active_diff_view: MainDiffView::Log,
```

with:

```rust
        views: create_view_tabs(),
```

- [ ] **Step 6: Use the new names in the tests**

In `apps/difit-wrapper/src/tui/app/color_tests.rs`, replace:

```rust
    app.active_diff_view = MainDiffView::Log;
```

with:

```rust
    app.views.select(&MainDiffView::Log);
```

In `apps/difit-wrapper/src/tui/app/forward_tests.rs`, replace:

```rust
    app.active_diff_view = MainDiffView::Log;
```

with:

```rust
    app.views.select(&MainDiffView::Log);
```

In `apps/difit-wrapper/src/tui/app/layout_tests.rs`, replace:

```rust
            let label = person.app.active_diff_view.label();
```

with:

```rust
            let label = person.app.active_diff_view().label();
```

In `apps/difit-wrapper/src/tui/app/layout_tests.rs`, replace:

```rust
    assert_eq!(person.app.active_diff_view, MainDiffView::Guide);
```

with:

```rust
    assert_eq!(person.app.active_diff_view(), MainDiffView::Guide);
```

In `apps/difit-wrapper/src/tui/app/layout_tests.rs`, replace:

```rust
        assert_eq!(person.app.active_diff_view, view, "{label} on {width}");
```

with:

```rust
        assert_eq!(person.app.active_diff_view(), view, "{label} on {width}");
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
    draw::draw, event_loop::dispatch_input, guide::Guide, keys::create_document_grammar,
    main_diff_view::MainDiffView,
```

with:

```rust
    draw::draw,
    event_loop::dispatch_input,
    guide::Guide,
    keys::create_document_grammar,
    main_diff_view::{MainDiffView, create_view_tabs},
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
    let mut test_plan = Guide::new(markdown);
```

with:

```rust
    let mut test_plan = Guide::new(markdown);
    let mut views = create_view_tabs();
    views.select(&MainDiffView::Guide);
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
        active_diff_view: MainDiffView::Guide,
```

with:

```rust
        views,
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust

    app.cycle_main_view_prev();
```

with:

```rust

    app.cycle_main_view(-1);
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
    assert!(app.selection_highlight().is_some());
    app.cycle_main_view_prev();
```

with:

```rust
    assert!(app.selection_highlight().is_some());
    app.cycle_main_view(-1);
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
    app.active_diff_view = MainDiffView::Log;
```

with:

```rust
    app.views.select(&MainDiffView::Log);
```

- [ ] **Step 7: Run the tests**

Run:

```sh
cargo test --lib tui::
```

Expected: PASS.

- [ ] **Step 8: Commit**

```sh
git add src
git commit -m "feat(difit-wrapper): keep the active tab whole in a narrow pane"
```

### Task 2: The two panes and the place of the windows

**Files:** `src/tui/app/layout_tests.rs`, `src/tui/panes.rs`,
`src/tui/mod.rs`, `src/tui/modal_layout.rs`, `src/tui/draw.rs`,
`src/tui/overlays.rs`, `src/tui/start_review/draw.rs`, `src/tui/app/mod.rs`,
`src/tui/app/scroll.rs`, `src/tui/app/select.rs`, `src/tui/keys.rs`,
`src/tui/event_loop.rs`, `src/tui/startup/mod.rs`,
`src/tui/app/forward_tests.rs`, `src/tui/app/select_tests.rs`,
`src/tui/app/typing_tests.rs`

- [ ] **Step 1: Pin down how wide the panes are**

In `apps/difit-wrapper/src/tui/app/layout_tests.rs`, replace:

```rust
        assert_eq!(person.app.active_diff_view(), view, "{label} on {width}");
    }
}
```

with:

```rust
        assert_eq!(person.app.active_diff_view(), view, "{label} on {width}");
    }
}

#[test]
fn each_pane_has_half_the_screen_and_the_left_one_the_odd_column() {
    for (width, num_left_columns) in [(80, 40), (81, 41)] {
        let mut person = Person::at(width, 12);
        let llm_pane = person.find("┌ Claude").unwrap();
        assert_eq!(llm_pane.x, num_left_columns, "on {width} columns");
    }
}
```

- [ ] **Step 2: Run the test**

Run:

```sh
cargo test --lib each_pane_has
```

Expected: PASS. This task changes nothing a person sees, and the test says so
for a screen with an odd number of columns.

- [ ] **Step 3: Name the panes**

Create `apps/difit-wrapper/src/tui/panes.rs`:

```rust
//! The two panes of the shell: the diff on the left, the LLM on the right.
//!
//! The toolkit divides the screen and holds the focus. It calls the panes
//! primary and secondary, and dif calls them by what is in them.

use avandar_tui_kit::widgets::layout::{SplitPane, SplitSettings, SplitState};

/// The main diff pane, with difit's log, the test plan and the diff guide.
pub const DIFF_PANE: SplitPane = SplitPane::Primary;

/// The pane the LLM session runs in.
pub const LLM_PANE: SplitPane = SplitPane::Secondary;

/// Both panes at the same width, with the focus where a review starts: on the
/// LLM.
#[must_use]
pub fn create_split() -> SplitState {
    let mut split = SplitState::new(SplitSettings::default());
    split.focus(LLM_PANE);
    split
}

#[cfg(test)]
mod tests {
    use super::{LLM_PANE, create_split};

    #[test]
    fn the_llm_pane_has_the_focus_at_launch() {
        assert_eq!(create_split().focused_pane(), LLM_PANE);
    }
}
```

In `apps/difit-wrapper/src/tui/mod.rs`, delete:

```rust
pub mod modal_layout;
```

In `apps/difit-wrapper/src/tui/mod.rs`, replace:

```rust
pub mod overlays;
```

with:

```rust
pub mod overlays;
pub mod panes;
```

Delete `apps/difit-wrapper/src/tui/modal_layout.rs`.

- [ ] **Step 4: Place the panes and the windows with the toolkit**

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
use super::app::{App, Panel};
```

with:

```rust
use super::app::App;
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
use super::overlays::{draw_help, draw_palette};
```

with:

```rust
use super::overlays::{draw_help, draw_palette};
use super::panes::{DIFF_PANE, LLM_PANE};
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
    let cols =
        Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).split(root[0]);
    let theme = app.theme;
    app.hit_areas.clear();
    draw_main_diff(f, cols[0], app);
    draw_llm(f, cols[1], app);
```

with:

```rust
    let panes = app.split.areas(root[0]);
    let theme = app.theme;
    app.hit_areas.clear();
    draw_main_diff(f, panes.primary, app);
    draw_llm(f, panes.secondary, app);
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
    let focused = app.focus == Panel::Difit;
```

with:

```rust
    let focused = app.split.focused_pane() == DIFF_PANE;
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
    let focused = app.focus == Panel::Llm;
```

with:

```rust
    let focused = app.split.focused_pane() == LLM_PANE;
```

In `apps/difit-wrapper/src/tui/overlays.rs`, replace:

```rust
use avandar_tui_kit::widgets::layout::inset_rect;
```

with:

```rust
use avandar_tui_kit::widgets::layout::{centered_rect, inset_rect};
```

In `apps/difit-wrapper/src/tui/overlays.rs`, delete:

```rust
use super::modal_layout::centered_rect;
```

In `apps/difit-wrapper/src/tui/overlays.rs`, replace:

```rust
    let window = centered_rect(size.width, size.height, f.area());
```

with:

```rust
    let window = centered_rect(f.area(), size);
```

In `apps/difit-wrapper/src/tui/start_review/draw.rs`, replace:

```rust

use avandar_tui_kit::widgets::style::theme::{Role, Theme};
```

with:

```rust

use avandar_tui_kit::widgets::layout::centered_rect;
use avandar_tui_kit::widgets::style::theme::{Role, Theme};
```

In `apps/difit-wrapper/src/tui/start_review/draw.rs`, replace:

```rust
    layout::Rect,
```

with:

```rust
    layout::{Rect, Size},
```

In `apps/difit-wrapper/src/tui/start_review/draw.rs`, delete:

```rust
use crate::tui::modal_layout::centered_rect;
```

In `apps/difit-wrapper/src/tui/start_review/draw.rs`, replace:

```rust
    let modal_area = centered_rect(WIDTH, height, area);
```

with:

```rust
    let modal_area = centered_rect(area, Size::new(WIDTH, height));
```

- [ ] **Step 5: Keep the focus in the split**

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
use avandar_tui_kit::widgets::layout::TabsState;
```

with:

```rust
use avandar_tui_kit::widgets::layout::{SplitState, TabsState};
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
use super::open_target::{self, SharedOpener};
```

with:

```rust
use super::open_target::{self, SharedOpener};
use super::panes::{DIFF_PANE, LLM_PANE};
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, delete:

```rust
/// Which pane currently receives input / scroll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    /// The left difit server-log pane (read-only; scroll only).
    Difit,
    /// The right LLM conversation pane.
    Llm,
}

```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
    /// Which pane has focus.
    pub focus: Panel,
```

with:

```rust
    /// Where the two panes are, and which has the focus.
    pub split: SplitState,
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
    pub const fn focus_difit(&mut self) {
        self.focus = Panel::Difit;
```

with:

```rust
    pub fn focus_difit(&mut self) {
        self.split.focus(DIFF_PANE);
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
    const fn enter_main_view(&mut self) {
        self.focus = Panel::Difit;
```

with:

```rust
    fn enter_main_view(&mut self) {
        self.focus_difit();
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
    pub const fn focus_llm(&mut self) {
        self.focus = Panel::Llm;
```

with:

```rust
    pub fn focus_llm(&mut self) {
        self.split.focus(LLM_PANE);
```

In `apps/difit-wrapper/src/tui/app/scroll.rs`, replace:

```rust
use avandar_tui_kit::widgets::command::{Motion, VimOutcome};
```

with:

```rust
use avandar_tui_kit::widgets::command::{Motion, VimOutcome};
use avandar_tui_kit::widgets::layout::SplitPane;
```

In `apps/difit-wrapper/src/tui/app/scroll.rs`, replace:

```rust

use super::{App, Panel, half_page_step};
```

with:

```rust
use crate::tui::panes::{DIFF_PANE, LLM_PANE};

use super::{App, half_page_step};
```

In `apps/difit-wrapper/src/tui/app/scroll.rs`, replace:

```rust
        self.markdown_view_for(self.focus)
```

with:

```rust
        self.markdown_view_for(self.split.focused_pane())
```

In `apps/difit-wrapper/src/tui/app/scroll.rs`, replace:

```rust
    pub fn markdown_view_for(&self, panel: Panel) -> bool {
        panel == Panel::Difit
```

with:

```rust
    pub fn markdown_view_for(&self, panel: SplitPane) -> bool {
        panel == DIFF_PANE
```

In `apps/difit-wrapper/src/tui/app/scroll.rs`, replace:

```rust
    pub(super) const fn pane_for(&mut self, panel: Panel) -> &mut Pane {
        match panel {
            Panel::Difit => &mut self.difit,
            Panel::Llm => self.llm_pane_mut(),
```

with:

```rust
    pub(super) const fn pane_for(&mut self, panel: SplitPane) -> &mut Pane {
        match panel {
            DIFF_PANE => &mut self.difit,
            LLM_PANE => self.llm_pane_mut(),
```

In `apps/difit-wrapper/src/tui/app/scroll.rs`, replace:

```rust
    pub fn scroll_panel_up(&mut self, panel: Panel, num_rows: usize) {
```

with:

```rust
    pub fn scroll_panel_up(&mut self, panel: SplitPane, num_rows: usize) {
```

In `apps/difit-wrapper/src/tui/app/scroll.rs`, replace:

```rust
    pub fn scroll_panel_down(&mut self, panel: Panel, num_rows: usize) {
```

with:

```rust
    pub fn scroll_panel_down(&mut self, panel: SplitPane, num_rows: usize) {
```

In `apps/difit-wrapper/src/tui/app/scroll.rs`, replace:

```rust
        self.scroll_panel_up(self.focus, num_rows);
```

with:

```rust
        self.scroll_panel_up(self.split.focused_pane(), num_rows);
```

In `apps/difit-wrapper/src/tui/app/scroll.rs`, replace:

```rust
        self.scroll_panel_down(self.focus, num_rows);
```

with:

```rust
        self.scroll_panel_down(self.split.focused_pane(), num_rows);
```

In `apps/difit-wrapper/src/tui/app/scroll.rs`, replace:

```rust
            let step = half_page_step(self.pane_for(self.focus).size().height);
```

with:

```rust
            let step = half_page_step(self.pane_for(self.split.focused_pane()).size().height);
```

In `apps/difit-wrapper/src/tui/app/select.rs`, replace:

```rust
use crate::tui::{guide::Guide, main_diff_view::MainDiffView, mouse::Target};

use super::{App, Panel};
```

with:

```rust
use crate::tui::panes::{DIFF_PANE, LLM_PANE};
use crate::tui::{guide::Guide, main_diff_view::MainDiffView, mouse::Target};

use super::App;
```

In `apps/difit-wrapper/src/tui/app/select.rs`, replace:

```rust
        let target = match self.focus {
            Panel::Difit => Target::Main(self.active_diff_view()),
            Panel::Llm => Target::Agent,
```

with:

```rust
        let target = match self.split.focused_pane() {
            DIFF_PANE => Target::Main(self.active_diff_view()),
            LLM_PANE => Target::Agent,
```

In `apps/difit-wrapper/src/tui/app/select.rs`, replace:

```rust
                    Target::Main(view) if view == self.active_diff_view() => Panel::Difit,
                    Target::Agent => Panel::Llm,
```

with:

```rust
                    Target::Main(view) if view == self.active_diff_view() => DIFF_PANE,
                    Target::Agent => LLM_PANE,
```

In `apps/difit-wrapper/src/tui/keys.rs`, replace:

```rust
use super::app::{App, Panel};
use super::commands::Command;
```

with:

```rust
use super::app::App;
use super::commands::Command;
use super::panes::{DIFF_PANE, LLM_PANE};
```

In `apps/difit-wrapper/src/tui/keys.rs`, replace:

```rust
        Layer::FocusedPane => match app.focus {
            Panel::Difit => handle_left_pane_key(app, key),
            // Once the session has ended there is nobody to type to.
            Panel::Llm => drop(app.llm_pane_mut().write_key(key)),
```

with:

```rust
        Layer::FocusedPane => match app.split.focused_pane() {
            DIFF_PANE => handle_left_pane_key(app, key),
            // Once the session has ended there is nobody to type to.
            LLM_PANE => drop(app.llm_pane_mut().write_key(key)),
```

In `apps/difit-wrapper/src/tui/event_loop.rs`, replace:

```rust
use super::app::{App, Panel};
use super::draw::draw;
use super::keys::handle_key;
```

with:

```rust
use super::app::App;
use super::draw::draw;
use super::keys::handle_key;
use super::panes::LLM_PANE;
```

In `apps/difit-wrapper/src/tui/event_loop.rs`, replace:

```rust
    } else if app.focus == Panel::Llm
```

with:

```rust
    } else if app.split.focused_pane() == LLM_PANE
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
use super::app::{App, Panel, create_change_debouncer};
```

with:

```rust
use super::app::{App, create_change_debouncer};
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
use super::open_target::ReviewOpener;
```

with:

```rust
use super::open_target::ReviewOpener;
use super::panes::create_split;
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
        focus: initial_focus(),
```

with:

```rust
        split: create_split(),
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, delete:

```rust
}

/// The initial keyboard focus for a new TUI launch.
const fn initial_focus() -> Panel {
    Panel::Llm
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, delete:

```rust
    }

    #[test]
    fn initial_focus_starts_on_llm_panel() {
        assert_eq!(initial_focus(), Panel::Llm);
```

- [ ] **Step 6: Use the new names in the tests**

In `apps/difit-wrapper/src/tui/app/forward_tests.rs`, replace:

```rust
use crate::tui::{event_loop::dispatch_input, main_diff_view::MainDiffView, mouse::Target};

use super::{App, Panel, fixture, frame, run_agent};
```

with:

```rust
use crate::tui::panes::{DIFF_PANE, LLM_PANE};
use crate::tui::{event_loop::dispatch_input, main_diff_view::MainDiffView, mouse::Target};

use super::{App, fixture, frame, run_agent};
```

In `apps/difit-wrapper/src/tui/app/forward_tests.rs`, replace:

```rust
    assert_eq!(app.focus, Panel::Llm);
```

with:

```rust
    assert_eq!(app.split.focused_pane(), LLM_PANE);
```

In `apps/difit-wrapper/src/tui/app/forward_tests.rs`, replace:

```rust
        assert_eq!(app.focus, Panel::Llm);
```

with:

```rust
        assert_eq!(app.split.focused_pane(), LLM_PANE);
```

In `apps/difit-wrapper/src/tui/app/forward_tests.rs`, replace:

```rust
    assert_eq!(app.focus, Panel::Difit);
```

with:

```rust
    assert_eq!(app.split.focused_pane(), DIFF_PANE);
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
use crate::tui::app::{App, Panel, create_change_debouncer, session::tests::run_agent};
```

with:

```rust
use crate::tui::app::{App, create_change_debouncer, session::tests::run_agent};
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
    main_diff_view::{MainDiffView, create_view_tabs},
```

with:

```rust
    main_diff_view::{MainDiffView, create_view_tabs},
    panes::{DIFF_PANE, LLM_PANE, create_split},
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
        focus: Panel::Llm,
```

with:

```rust
        split: create_split(),
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
    assert_eq!(app.focus, Panel::Difit);
```

with:

```rust
    assert_eq!(app.split.focused_pane(), DIFF_PANE);
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
    assert_eq!(app.focus, Panel::Llm);
```

with:

```rust
    assert_eq!(app.split.focused_pane(), LLM_PANE);
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
        (crate::tui::mouse::Target::Agent, Panel::Llm),
        (
            crate::tui::mouse::Target::Main(MainDiffView::Log),
            Panel::Difit,
```

with:

```rust
        (crate::tui::mouse::Target::Agent, LLM_PANE),
        (
            crate::tui::mouse::Target::Main(MainDiffView::Log),
            DIFF_PANE,
```

In `apps/difit-wrapper/src/tui/app/typing_tests.rs`, replace:

```rust
use super::{App, Panel, frame};
```

with:

```rust
use super::{App, frame};
```

In `apps/difit-wrapper/src/tui/app/typing_tests.rs`, replace:

```rust
use crate::tui::main_diff_view::MainDiffView;
```

with:

```rust
use crate::tui::main_diff_view::MainDiffView;
use crate::tui::panes::{DIFF_PANE, LLM_PANE};
```

In `apps/difit-wrapper/src/tui/app/typing_tests.rs`, replace:

```rust
    for panel in [Panel::Llm, Panel::Difit] {
        app.focus = panel;
```

with:

```rust
    for pane in [LLM_PANE, DIFF_PANE] {
        app.split.focus(pane);
```

In `apps/difit-wrapper/src/tui/app/typing_tests.rs`, replace:

```rust
    assert_eq!(app.focus, Panel::Difit);
```

with:

```rust
    assert_eq!(app.split.focused_pane(), DIFF_PANE);
```

- [ ] **Step 7: Run the tests**

Run:

```sh
cargo test --lib tui::
```

Expected: PASS.

- [ ] **Step 8: Commit**

```sh
git add src
git commit -m "refactor(difit-wrapper): divide the screen with the toolkit"
```

### Task 3: The status line

**Files:** `src/tui/app/layout_tests.rs`, `src/tui/app/select_tests.rs`,
`src/tui/app/forward_tests.rs`, `src/tui/app/prompts_tests.rs`,
`src/tui/app/retry_tests.rs`, `src/tui/app/mod.rs`, `src/tui/app/select.rs`,
`src/tui/app/prompts.rs`, `src/tui/event_loop.rs`, `src/tui/startup/mod.rs`,
`src/tui/draw.rs`

- [ ] **Step 1: Write the test of a notice, and read the others from the status line**

In `apps/difit-wrapper/src/tui/app/layout_tests.rs`, replace:

```rust
//! sees and clicks them.
```

with:

```rust
//! sees and clicks them.

use std::time::{Duration, Instant};
```

In `apps/difit-wrapper/src/tui/app/layout_tests.rs`, replace:

```rust
        assert_eq!(llm_pane.x, num_left_columns, "on {width} columns");
    }
}
```

with:

```rust
        assert_eq!(llm_pane.x, num_left_columns, "on {width} columns");
    }
}

#[test]
fn a_notice_covers_the_shortcuts_for_three_seconds_whatever_is_typed() {
    let mut person = Person::at(80, 24);
    let now = Instant::now();
    person.app.show_notice("Copied 10 characters".into(), now);
    person.press(KeyCode::Char('h'), KeyModifiers::ALT);

    let mut status_after = |millis| {
        let _ = person.app.status.tick(now + Duration::from_millis(millis));
        person.screen().pop().unwrap()
    };
    assert_eq!(status_after(2999), "Copied 10 characters Alt+S shortcuts");
    assert!(status_after(3000).starts_with("Alt+U/Alt+D scroll"));
}
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::theme::{Palette, Theme};
```

with:

```rust
use avandar_tui_kit::widgets::layout::{StatusLine, StatusTier};
use avandar_tui_kit::widgets::style::theme::{Palette, Theme};
use avandar_tui_kit::widgets::style::width::WidthLimit;
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
        notice: None,
```

with:

```rust
        status: StatusLine::new(),
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
    terminal
```

with:

```rust
    terminal
}

/// The notice in the status line, without the key beside it.
pub(in crate::tui::app) fn notice(app: &App) -> Option<String> {
    let mut status = app.status.clone();
    status.set_pinned(None);
    (status.visible_tier() == Some(StatusTier::Flash))
        .then(|| status.to_lines(WidthLimit::Natural, &app.theme)[0].to_string())
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
    assert_eq!(app.notice.as_ref().unwrap().0, "Copied 10 characters");
```

with:

```rust
    assert_eq!(notice(&app).unwrap(), "Copied 10 characters");
```

In `apps/difit-wrapper/src/tui/app/select_tests.rs`, replace:

```rust
        assert_eq!(app.notice.as_ref().unwrap().0, "Copied 10 characters");
```

with:

```rust
        assert_eq!(notice(&app).unwrap(), "Copied 10 characters");
```

In `apps/difit-wrapper/src/tui/app/forward_tests.rs`, replace:

```rust
        app.notice.as_mut().unwrap().1 -= Duration::from_secs(3);
```

with:

```rust
        let _ = app.status.tick(Instant::now() + Duration::from_secs(3));
```

In `apps/difit-wrapper/src/tui/app/prompts_tests.rs`, replace:

```rust
use super::super::select::tests::fixture;
use super::super::select::tests::forwarding::{take_agent_input, with_recording_agent};
use super::super::select::tests::typing::PASTE_MODE;
```

with:

```rust
use super::super::select::tests::forwarding::{take_agent_input, with_recording_agent};
use super::super::select::tests::typing::PASTE_MODE;
use super::super::select::tests::{fixture, notice};
```

In `apps/difit-wrapper/src/tui/app/prompts_tests.rs`, replace:

```rust
        app.notice.is_some()
    });

    let notice = app.notice.take().unwrap().0;
```

with:

```rust
        notice(&app).is_some()
    });

    let notice = notice(&app).unwrap();
```

In `apps/difit-wrapper/src/tui/app/retry_tests.rs`, replace:

```rust

    let notice = app.notice.take().unwrap().0;
    let expected = "Claude may have only part of 1 review comment(s): \"Send all\" can retry";
```

with:

```rust

    let notice = notice(&app).unwrap();
    let expected = "Claude may have only part of 1 review comment(s): \"Send all\" can retry";
```

In `apps/difit-wrapper/src/tui/app/retry_tests.rs`, replace:

```rust
    app.inject_pending(Instant::now());
    assert!(app.notice.is_none(), "it is said once");
```

with:

```rust
    let _ = app.status.tick(Instant::now() + Duration::from_secs(3));
    app.inject_pending(Instant::now());
    assert_eq!(super::notice(&app), None, "it is said once");
```

In `apps/difit-wrapper/src/tui/app/retry_tests.rs`, replace:

```rust
    assert!(!app.llm_alive());
    let notice = app.notice.take().unwrap().0;
```

with:

```rust
    assert!(!app.llm_alive());
    let notice = notice(&app).unwrap();
```

In `apps/difit-wrapper/src/tui/app/retry_tests.rs`, replace:

```rust

    let notice = app.notice.take().unwrap().0;
    assert_eq!(notice, "\"Send all\" can no longer retry");
```

with:

```rust

    let notice = notice(&app).unwrap();
    assert_eq!(notice, "\"Send all\" can no longer retry");
```

- [ ] **Step 2: Run them**

Run:

```sh
cargo test --lib layout_tests
```

Expected: FAIL to compile, with ``no method named `show_notice` `` and
``no field `status` ``.

- [ ] **Step 3: Hold the status line in the app, and end a notice in the loop**

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
use avandar_tui_kit::widgets::layout::{SplitState, TabsState};
```

with:

```rust
use avandar_tui_kit::widgets::layout::{FlashEnd, SplitState, StatusLine, TabsState};
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
const CODE_CHANGE_SETTLE: Duration = Duration::from_secs(3);
```

with:

```rust
const CODE_CHANGE_SETTLE: Duration = Duration::from_secs(3);

/// How long a notice stays in the status line.
const NOTICE_TTL: Duration = Duration::from_secs(3);
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
    /// A short status message (e.g. "Copied 42 characters") and when it was
    /// raised; the statusline shows it briefly in place of the shortcut chips.
    pub notice: Option<(String, Instant)>,
```

with:

```rust
    /// The row at the bottom: a brief notice (e.g. "Copied 42 characters"), or
    /// what keys do.
    pub status: StatusLine,
```

In `apps/difit-wrapper/src/tui/app/mod.rs`, replace:

```rust
        self.split.focus(LLM_PANE);
```

with:

```rust
        self.split.focus(LLM_PANE);
    }

    /// Say `notice` in the status line for a moment, whatever is typed.
    pub fn show_notice(&mut self, notice: String, now: Instant) {
        self.status
            .flash(notice.into(), FlashEnd::At(now + NOTICE_TTL));
```

In `apps/difit-wrapper/src/tui/app/select.rs`, replace:

```rust
                self.notice = Some((copy_notice(&text, &result), now));
```

with:

```rust
                self.show_notice(copy_notice(&text, &result), now);
```

In `apps/difit-wrapper/src/tui/app/prompts.rs`, replace:

```rust
        self.notice = Some((notice, now));
```

with:

```rust
        self.show_notice(notice, now);
```

In `apps/difit-wrapper/src/tui/event_loop.rs`, replace:

```rust
            app.notice = Some((notice, Instant::now()));
```

with:

```rust
            app.show_notice(notice, Instant::now());
```

In `apps/difit-wrapper/src/tui/event_loop.rs`, replace:

```rust
        app.tick_mouse(Instant::now());
```

with:

```rust
        let now = Instant::now();
        app.tick_mouse(now);
        let _ = app.status.tick(now);
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
use avandar_tui_kit::tasks::Watch;
```

with:

```rust
use avandar_tui_kit::tasks::Watch;
use avandar_tui_kit::widgets::layout::StatusLine;
```

In `apps/difit-wrapper/src/tui/startup/mod.rs`, replace:

```rust
        notice: None,
```

with:

```rust
        status: StatusLine::new(),
```

- [ ] **Step 4: Draw it**

The shortcuts leave room for the key of the help window, which is pinned.

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
use std::time::Duration;

use avandar_tui_kit::pty::{Pane, PaneView, PaneViewState};
use avandar_tui_kit::widgets::layout::inset_rect;
use avandar_tui_kit::widgets::style::fit::join_to_width;
```

with:

```rust
use avandar_tui_kit::pty::{Pane, PaneView, PaneViewState};
use avandar_tui_kit::widgets::layout::inset_rect;
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
/// How long a statusline notice (e.g. "Copied 42 characters") stays up.
const NOTICE_TTL: Duration = Duration::from_secs(3);
```

with:

```rust
/// What keys do while text is selected with the keyboard.
const SELECT_HINT: &str = "Select text  v cell · W word · V line · y copy · Esc cancel";

/// The blanks between the shortcuts and the pinned one beside them.
const PINNED_GAP: usize = 2;
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
    let hint = (!app.modal_open() && app.mouse.select_mode_target().is_some())
        .then_some("Select text  v cell · W word · V line · y copy · Esc cancel");
    let status = app
        .notice
        .as_ref()
        .filter(|(_, at)| at.elapsed() < NOTICE_TTL)
        .map(|(text, _)| text.as_str())
        .or(hint);
    draw_statusline(f, root[1], status, &theme);
```

with:

```rust
    draw_status(f, root[1], app);
```

In `apps/difit-wrapper/src/tui/draw.rs`, replace:

```rust
/// The status line at the bottom: a brief `notice`, or the shortcuts there is
/// room for. The key of the help window is always at the right end.
fn draw_statusline(f: &mut Frame, area: Rect, notice: Option<&str>, theme: &Theme) {
    let row = inset_rect(area, 1, 0);
    let pinned = help_hint(theme);
    let line = notice.map_or_else(
        || SHORTCUTS.footer_line(row.width, &pinned, theme),
        |text| {
            let message = Line::styled(text.to_owned(), theme.style(Role::Value));
            join_to_width(&message, &pinned, row.width)
        },
    );
    f.render_widget(line, row);
```

with:

```rust
/// The status line at the bottom: a notice, what keys do while text is
/// selected, or the shortcuts there is room for. The key of the help window is
/// always at the right end.
fn draw_status(f: &mut Frame, area: Rect, app: &mut App) {
    let row = inset_rect(area, 1, 0);
    let pinned = help_hint(&app.theme);
    let hint = if !app.modal_open() && app.mouse.select_mode_target().is_some() {
        Line::styled(SELECT_HINT, app.theme.style(Role::Value))
    } else {
        let pinned_width = u16::try_from(pinned.width() + PINNED_GAP).unwrap_or(u16::MAX);
        let room = row.width.saturating_sub(pinned_width);
        SHORTCUTS.footer_line(room, &Line::default(), &app.theme)
    };
    app.status.set_hint(Some(hint));
    app.status.set_pinned(Some(pinned));
    f.render_widget(app.status.to_widget(&app.theme), row);
```

- [ ] **Step 5: Run the tests**

Run:

```sh
cargo test --lib tui::
```

Expected: PASS.

- [ ] **Step 6: Commit**

```sh
git add src
git commit -m "refactor(difit-wrapper): show notices in the toolkit's status line"
```

### Task 4: Finish

**Files:** `docs/architecture.md`, `docs/features.md`, `docs/testing.md`

- [ ] **Step 1: Update the app's docs**

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
    │   ├── mod.rs     App state + focus + main-view switching + running a command
```

with:

```markdown
    │   ├── mod.rs     App state + focus + main-view switching + running a command + the status line's notices
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
    ├── draw.rs        two-half layout, main-view tab strip + log/test-plan/guide routing, status line
```

with:

```markdown
    ├── draw.rs        what is in the two panes, the main view's tabs, and the status line
    ├── panes.rs       the two panes by name, and how they divide the screen (DIFF_PANE, LLM_PANE)
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
    ├── modal_layout.rs  shared centred-rect geometry for every modal overlay
    ├── commands.rs    what a person can ask for by name (COMMANDS), and the palette over it
    ├── shortcuts.rs   every key and gesture as a table, for the status line, the help window and the palette
    ├── main_diff_view.rs  the MainDiffView cycle (log view ↔ test plan ↔ diff guide)
```

with:

```markdown
    ├── commands.rs    what a person can ask for by name (COMMANDS), and the palette over it
    ├── shortcuts.rs   every key and gesture as a table, for the status line, the help window and the palette
    ├── main_diff_view.rs  the MainDiffView tabs (log view ↔ test plan ↔ diff guide)
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
view** (the markdown of a `Guide`, drawn by the toolkit). `dif` starts focused on
this pane (in the log view). The LLM pane starts **idle**: nothing is typed into
it at launch. When no prepared review exists, the start-review modal offers
```

with:

```markdown
view** (the markdown of a `Guide`, drawn by the toolkit). `dif` starts with the
log view in this pane and the focus on the LLM pane, which starts **idle**:
nothing is typed into it at launch. When no prepared review exists, the start-review modal offers
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
comparison (see [integrations.md](integrations.md)).
```

with:

```markdown
comparison (see [integrations.md](integrations.md)).

Three values of the toolkit in `App` hold what the panes and the row below them
show, and dif keeps no copy of it. `App.split` divides the screen and has the
focus. `App.views` has the tabs of the main view and which one is active: a strip
wider than its pane keeps the active tab whole and marks what is cut. `App.status`
is the status line, where a notice stays for three seconds above the hints.
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
edge-scroll timing. dif registers the drawn panes and tabs as hit areas and
owns the focus, clipboard, and notices. The main pane's target includes its
```

with:

```markdown
edge-scroll timing. dif registers the drawn panes as hit areas, the tab strip
registers its tabs where it drew them, and dif owns the clipboard and what a
click does. The main pane's target includes its
```

In `apps/difit-wrapper/docs/architecture.md`, replace:

```markdown
  theme and measures text in terminal cells. `tasks` runs the watchers and hands requests
```

with:

```markdown
  theme, the split, the tabs, the status line, the palette and the shortcuts, and
  measures text in terminal cells. `tasks` runs the watchers and hands requests
```

In `apps/difit-wrapper/docs/features.md`, replace:

```markdown
  `Shift+Tab` cycle them in order: Logs, Test plan, Diff guide.
```

with:

```markdown
  `Shift+Tab` cycle them in order: Logs, Test plan, Diff guide. A click on a tab
  opens it. In a narrow pane the strip keeps the active tab whole and shows `…`
  where it is cut. A name wider than the strip is shown from its start.
```

In `apps/difit-wrapper/docs/testing.md`, replace:

```markdown
- `tui::main_diff_view`: `Tab` / `Shift+Tab` cycle wrapping and the view labels.
```

with:

```markdown
- `tui::app::layout_tests`: the tabs, the panes and the status line on a screen.
  While the screen changes its size, the active tab stays whole, a name wider
  than the strip shows from its start, and a click opens the tab under the
  pointer, also one that is cut. Each pane has half the screen, and a notice
  stays three seconds.
- `tui::main_diff_view`: the tabs, in the order `Tab` goes through them.
- `tui::panes`: the LLM pane has the focus at launch.
```

- [ ] **Step 2: Run every check of the app, once**

Run:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Expected: no output from the first, no warning from the second, and every suite
passes. The library has 613 tests. If `tests/web_shell.rs` fails on macOS with
`Address already in use`, run it alone with `-- --test-threads=1`: its tests
pick free ports, and two of them can pick the same one.

- [ ] **Step 3: Check what is gone**

Run:

```sh
grep -rnE 'modal_layout|Panel::|initial_focus|register_tabs|tab_strip|draw_statusline|MainDiffView::CYCLE|app\.(notice|focus)\b' src tests docs AGENTS.md
ls src/tui/modal_layout.rs
```

Expected: no line from the first command, and `No such file or directory` from
the second.

- [ ] **Step 4: Commit and push the branch**

```sh
git add docs
git commit -m "docs(difit-wrapper): describe the panes, the tabs and the status line"
git push -u origin HEAD
```

- [ ] **Step 5: Hand over the pull request's text**

Whoever owns the slice opens the pull request into `develop`, or into the branch
of `m10-dif-commands` while that one is open. Merging needs the maintainer's
approval, and the next dif slice may build on this branch until then.

Title: `feat(difit-wrapper): take panes, tabs and the status line from avandar-tui-kit`

```markdown
The two panes with their focus, the tabs of the main view, the status line and
the place of the windows come from `avandar-tui-kit`. dif keeps the names of its
panes and views, and what is in them.

What a person sees:

- In a pane too narrow for every tab, the strip keeps the active tab whole and
  shows `…` where it is cut. Before, the last tabs ran out of the pane, also the
  active one. A name wider than the strip is shown from its start.


The rest looks and acts the same: the halves of the screen, clicks on tabs, and
a notice that stays three seconds.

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
