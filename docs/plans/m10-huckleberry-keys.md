# `m10-huckleberry-keys` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** The keys of huckleberry-cli's shell, and the order in which its
layers take them, are two tables of the toolkit, with every binding kept.

**Architecture:** `src/tui/keys.rs` keeps the app's `Motion` and binds it in a
`MotionTable`. `src/tui/input.rs` lists the layers of the screen from the top
down, asks `find_key_layer` which one takes the key, and hands it over.

**Tech Stack:** Rust edition 2024, ratatui 0.30, crossterm 0.29, and
`avandar-tui-kit` with features `charts`, `document`, `tasks`, `term`, `tokio`
and `widgets`, from one commit.

**Repository:** `jpsyx/huckleberry-cli`, from the branch `feat/toolkit`. Every
path is relative to that repository.

**Specs:** [roadmap, M10](../specs/roadmap.md#m10-widgets-layout-and-command),
[motions](../specs/avandar-tui-widgets.md#motions),
[which layer a key belongs to](../specs/avandar-tui-widgets.md#which-layer-a-key-belongs-to)
and [the adoption](../specs/avandar-tui-widgets.md#huckleberry-cli).

---

## Before you start

| Needs | Command | Expected |
| --- | --- | --- |
| `m9a-huckleberry-pager`, on `feat/toolkit` | `git fetch origin && git show origin/feat/toolkit:src/prompt/pager.rs \| grep -c "DocumentState"` | `1` or more |
| `m10-widget-lab`, on the toolkit's `main` | `curl -fsSL https://raw.githubusercontent.com/AvandarLabs/avandar-tui-kit/main/crates/avandar-tui-widgets/src/command/mod.rs \| grep -E "find_key_layer\|MotionTable"` | Two lines or more |
| The app passes at its base | `git switch -c feat/toolkit-keys origin/feat/toolkit && cargo test --locked` | 1,487 tests pass |
| The build from before the change | `cargo build && mkdir -p "$BEFORE" && cp target/debug/huckleberry-cli "$BEFORE/"`, after `export BEFORE="$(mktemp -d)"` | The copy is there, outside this repository |

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `widgets::command` has the items under [Consumes](#consumes) | `cargo doc -p avandar-tui-widgets --all-features --no-deps` in the toolkit, then its index page | Import from the module that holds it. A missing item is a toolkit change: stop and say so. |
| The app is pinned to a commit that has them | `cargo doc -p avandar-tui-widgets --no-deps`, then the page of `command` | Before Task 1 run the [chart pin check](README.md#checking-a-new-chart-pin), including any newly adopted ATK-56 or ATK-63 changes. Commit the pin with Task 1. |
| `motion_for` and `forces_quit` in `src/tui/keys.rs` take a `KeyEvent` and are the only two functions there that others call | `grep -rnE "motion_for\|forces_quit" src` | Keep the signatures that the callers need. |

## Interfaces

### Consumes

```rust
// avandar_tui_kit::widgets::command
impl KeyChord {
    pub const fn new(code: KeyCode, modifiers: KeyModifiers) -> Self;
    pub const fn plain(code: KeyCode) -> Self;
    pub const fn character(character: char) -> Self;
    pub const fn ctrl(character: char) -> Self;
    pub fn matches(&self, key: &KeyEvent) -> bool;
}

impl<M: Clone> MotionTable<M> {
    pub fn new(bindings: impl IntoIterator<Item = (KeyChord, M)>) -> Self;
    pub fn with_bindings(self, bindings: impl IntoIterator<Item = (KeyChord, M)>) -> Self;
    pub fn with_press_only(self, is_press_only: impl Fn(&M) -> bool) -> Self;
    pub fn motion_for(&self, key: &KeyEvent) -> Option<&M>;
}

pub struct KeyLayer<'a, L> { pub id: L, pub claim: KeyClaim<'a> }

pub enum KeyClaim<'a> { Closed, AllKeys, Keys(&'a dyn Fn(&KeyEvent) -> bool) }

impl KeyClaim<'_> {
    pub const fn when_open(is_open: bool) -> Self;
}

pub fn find_key_layer<L: Copy>(key: &KeyEvent, layers: &[KeyLayer<'_, L>]) -> Option<L>;
pub const fn is_press(key: &KeyEvent) -> bool;
```

### Produces

```rust
// src/tui/keys.rs, as they were
pub enum Motion { Ignore, FocusMenu, FocusSummary, Next, Previous, First, Last, Highlight(usize), Open, Back, Home, Cancel, Refresh, Quit }
pub fn motion_for(key: KeyEvent) -> Motion;
pub fn forces_quit(key: KeyEvent) -> bool;

// src/tui/input.rs, as they were
pub fn route_with_draft(app: &mut App, job: Option<&mut Job>, suspended: &mut Option<Forms>, input: Input, height: usize, now: f64) -> Intent;
pub fn route(app: &mut App, job: Option<&mut Job>, input: Input, height: usize, now: f64) -> Intent;
```

## Files

No file is deleted: the conditions that go leave files that stay.

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/tui/keys.rs` | change | The app's motions, and the table of its keys |
| `src/tui/input.rs` | change | The table of the layers, and what each does with a key |
| `docs/architecture.md`, `docs/tui.md`, `docs/decisions.md` | change | Where a key goes, and why it is a table |

What this slice covers of [the inventory](../inventory/huckleberry-cli.md):

| Entry | Where it goes |
| --- | --- |
| One-handed key map | A `MotionTable` over the app's own `Motion`. The bindings stay here. |
| Focus-aware input router with modal precedence | `find_key_layer`. The layers and what they do stay here. |

## Rules for this slice

- **Every binding stays.** A test holds the whole map: each printable
  character, plain and with Ctrl and Alt, and each named key.
- **One modifier counts.** Ctrl comes before Alt, and Shift never makes
  another key of an arrow, Enter or Escape.
- **`Ctrl-Q` is a layer above every modal.** A bare `q` belongs to whoever has
  the keyboard, because in a question it is a letter.
- **A held key moves again and does everything else once.** Only `Next` and
  `Previous` take a repeat, so a held Enter opens one menu and not the row
  under the cursor in it as well. A key that is let go does nothing, in any
  layer.
- **The other maps stay as they are.** In the summary, in a prompt, in a
  listing and in the dashboard on its own, a letter or a digit means something
  else. Their own slices replace them.
- **Letters that Option types on a Mac are not bound.** The focus chords work
  while a question is answered, where such a letter is text.

---

### Task 1: The table of keys

**Files:**

- Change and test: `src/tui/keys.rs`

- [ ] **Step 1: Write the failing tests**

They replace the tests of single keys that were there.

In `src/tui/keys.rs`, replace:

```rust
        && matches!(key.code, KeyCode::Char('q' | 'Q'))
}
```

with:

```rust
        && matches!(key.code, KeyCode::Char('q' | 'Q'))
}

#[cfg(test)]
mod tests {
    use crossterm::event::KeyEventKind;

    use super::*;

    const fn key(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
        KeyEvent::new(code, modifiers)
    }

    /// The whole map, so that no key is lost or taken without being seen here.
    #[test]
    fn every_binding_is_here_and_nothing_else_is_bound() {
        let bound = [
            (KeyModifiers::NONE, "jJsS", Motion::Next),
            (KeyModifiers::NONE, "kKwW", Motion::Previous),
            (KeyModifiers::NONE, "lLdD ", Motion::Open),
            (KeyModifiers::NONE, "hHaA", Motion::Back),
            (KeyModifiers::NONE, "qQ", Motion::Quit),
            (KeyModifiers::NONE, "rR", Motion::Refresh),
            (KeyModifiers::NONE, "g", Motion::First),
            (KeyModifiers::NONE, "G", Motion::Last),
            (KeyModifiers::CONTROL, "qQ", Motion::Quit),
            (KeyModifiers::CONTROL, "cC", Motion::Cancel),
            (KeyModifiers::CONTROL, "nN", Motion::Next),
            (KeyModifiers::CONTROL, "pP", Motion::Previous),
            (KeyModifiers::ALT, "hHaA", Motion::FocusMenu),
            (KeyModifiers::ALT, "lLdD", Motion::FocusSummary),
        ];
        for modifiers in [KeyModifiers::NONE, KeyModifiers::CONTROL, KeyModifiers::ALT] {
            for character in ' '..='~' {
                let found = bound
                    .iter()
                    .find(|(held, keys, _)| *held == modifiers && keys.contains(character));
                let digit = character.to_digit(10).filter(|digit| *digit > 0);
                let expected = match (found, digit) {
                    (Some((.., motion)), _) => *motion,
                    (None, Some(digit)) if modifiers.is_empty() => {
                        Motion::Highlight(digit as usize - 1)
                    }
                    _ => Motion::Ignore,
                };
                let pressed = key(KeyCode::Char(character), modifiers);
                assert_eq!(motion_for(pressed), expected, "{pressed:?}");
            }
        }
    }

    #[test]
    fn a_named_key_means_the_same_with_shift() {
        for (code, motion) in [
            (KeyCode::Down, Motion::Next),
            (KeyCode::Up, Motion::Previous),
            (KeyCode::Right, Motion::Open),
            (KeyCode::Enter, Motion::Open),
            (KeyCode::Left, Motion::Back),
            (KeyCode::Backspace, Motion::Back),
            (KeyCode::Esc, Motion::Home),
            (KeyCode::Home, Motion::First),
            (KeyCode::End, Motion::Last),
            (KeyCode::Tab, Motion::Ignore),
            (KeyCode::PageDown, Motion::Ignore),
        ] {
            for modifiers in [KeyModifiers::NONE, KeyModifiers::SHIFT] {
                assert_eq!(motion_for(key(code, modifiers)), motion, "{code:?}");
            }
        }
        assert_eq!(
            motion_for(key(KeyCode::Esc, KeyModifiers::CONTROL)),
            Motion::Home
        );
        for (code, motion) in [
            (KeyCode::Left, Motion::FocusMenu),
            (KeyCode::Right, Motion::FocusSummary),
        ] {
            let held = KeyModifiers::ALT.union(KeyModifiers::SHIFT);
            assert_eq!(motion_for(key(code, held)), motion, "{code:?}");
        }
    }

    #[test]
    fn a_held_key_moves_again_and_does_everything_else_once() {
        let of_kind =
            |code, kind| motion_for(KeyEvent::new_with_kind(code, KeyModifiers::NONE, kind));
        for (code, motion) in [
            (KeyCode::Down, Motion::Next),
            (KeyCode::Char('w'), Motion::Previous),
        ] {
            assert_eq!(of_kind(code, KeyEventKind::Repeat), motion, "{code:?}");
            assert_eq!(
                of_kind(code, KeyEventKind::Release),
                Motion::Ignore,
                "{code:?}"
            );
        }
        for code in "ldhaqrg1"
            .chars()
            .map(KeyCode::Char)
            .chain([KeyCode::Enter, KeyCode::Esc])
        {
            for kind in [KeyEventKind::Repeat, KeyEventKind::Release] {
                assert_eq!(of_kind(code, kind), Motion::Ignore, "{code:?} {kind:?}");
            }
        }
    }
}
```

- [ ] **Step 2: Run them**

Run: `cargo test --lib tui::keys`

Expected: FAIL. `every_binding_is_here_and_nothing_else_is_bound` stops at
Ctrl+Shift+C, which some terminals report with a capital, and
`a_held_key_moves_again_and_does_everything_else_once` at a repeated Down. The
third test passes: Shift changed nothing before either.

- [ ] **Step 3: Bind the keys in a table**

In `src/tui/keys.rs`, replace:

```rust

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
```

with:

```rust
//!
//! The map is a [`MotionTable`] of `avandar-tui-kit`, which knows the ways
//! terminals report one key. What each key asks for is this tool's own.

use std::sync::LazyLock;

use avandar_tui_kit::widgets::command::{KeyChord, MotionTable, is_press};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

In `src/tui/keys.rs`, replace:

```rust

/// What a keystroke means.
```

with:

```rust

/// Every key of the shell, and what it asks for.
///
/// A key that is held moves again and again and does everything else once.
static KEYS: LazyLock<MotionTable<Motion>> = LazyLock::new(|| {
    MotionTable::new(NAMED.map(|(code, motion)| (KeyChord::plain(code), motion)))
        .with_bindings(LETTERS.into_iter().flat_map(in_both_cases))
        .with_bindings(SIGNS.map(|(sign, motion)| (KeyChord::character(sign), motion)))
        // Counting from one on the screen, from zero in the code.
        .with_bindings(
            ('1'..='9')
                .zip(0..)
                .map(|(digit, row)| (KeyChord::character(digit), Motion::Highlight(row))),
        )
        .with_bindings(CONTROL.map(|(letter, motion)| (KeyChord::ctrl(letter), motion)))
        .with_bindings([(
            KeyChord::new(KeyCode::Esc, KeyModifiers::CONTROL),
            Motion::Home,
        )])
        .with_bindings(FOCUS.map(|(code, motion)| (KeyChord::new(code, KeyModifiers::ALT), motion)))
        .with_press_only(|motion| !matches!(motion, Motion::Next | Motion::Previous))
});

const NAMED: [(KeyCode, Motion); 9] = [
    (KeyCode::Down, Motion::Next),
    (KeyCode::Up, Motion::Previous),
    (KeyCode::Right, Motion::Open),
    (KeyCode::Enter, Motion::Open),
    (KeyCode::Left, Motion::Back),
    (KeyCode::Backspace, Motion::Back),
    (KeyCode::Esc, Motion::Home),
    (KeyCode::Home, Motion::First),
    (KeyCode::End, Motion::Last),
];

/// Letters that mean the same with Shift and with Caps Lock.
const LETTERS: [(char, Motion); 10] = [
    ('j', Motion::Next),
    ('s', Motion::Next),
    ('k', Motion::Previous),
    ('w', Motion::Previous),
    ('l', Motion::Open),
    ('d', Motion::Open),
    ('h', Motion::Back),
    ('a', Motion::Back),
    ('q', Motion::Quit),
    ('r', Motion::Refresh),
];

const SIGNS: [(char, Motion); 3] = [
    (' ', Motion::Open),
    ('g', Motion::First),
    ('G', Motion::Last),
];

const CONTROL: [(char, Motion); 4] = [
    ('q', Motion::Quit),
    ('c', Motion::Cancel),
    ('n', Motion::Next),
    ('p', Motion::Previous),
];

/// With Alt, in either case.
const FOCUS: [(KeyCode, Motion); 10] = [
    (KeyCode::Left, Motion::FocusMenu),
    (KeyCode::Char('h'), Motion::FocusMenu),
    (KeyCode::Char('H'), Motion::FocusMenu),
    (KeyCode::Char('a'), Motion::FocusMenu),
    (KeyCode::Char('A'), Motion::FocusMenu),
    (KeyCode::Right, Motion::FocusSummary),
    (KeyCode::Char('l'), Motion::FocusSummary),
    (KeyCode::Char('L'), Motion::FocusSummary),
    (KeyCode::Char('d'), Motion::FocusSummary),
    (KeyCode::Char('D'), Motion::FocusSummary),
];

fn in_both_cases((letter, motion): (char, Motion)) -> [(KeyChord, Motion); 2] {
    [letter, letter.to_ascii_uppercase()].map(|letter| (KeyChord::character(letter), motion))
}

/// The key with the one modifier that counts here. Shift never makes another
/// key of an arrow or of Enter: a hand that holds a baby may be resting on it.
const fn with_counting_modifier(key: KeyEvent) -> KeyEvent {
    let modifiers = if key.modifiers.contains(KeyModifiers::CONTROL) {
        KeyModifiers::CONTROL
    } else if key.modifiers.contains(KeyModifiers::ALT) {
        KeyModifiers::ALT
    } else {
        KeyModifiers::NONE
    };
    KeyEvent::new_with_kind(key.code, modifiers, key.kind)
}

/// What a keystroke means.
```

In `src/tui/keys.rs`, replace:

```rust
    // Windows reports press and release; acting on both moves two rows.
    if key.kind != KeyEventKind::Press {
        return Motion::Ignore;
    }
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        return match key.code {
            KeyCode::Esc => Motion::Home,
            KeyCode::Char('q' | 'Q') => Motion::Quit,
            KeyCode::Char('c') => Motion::Cancel,
            KeyCode::Char('n') => Motion::Next,
            KeyCode::Char('p') => Motion::Previous,
            _ => Motion::Ignore,
        };
    }
    if key.modifiers.contains(KeyModifiers::ALT) {
        return match key.code {
            KeyCode::Left | KeyCode::Char('h' | 'H' | 'a' | 'A') => Motion::FocusMenu,
            KeyCode::Right | KeyCode::Char('l' | 'L' | 'd' | 'D') => Motion::FocusSummary,
            _ => Motion::Ignore,
        };
    }
    match key.code {
        KeyCode::Down | KeyCode::Char('j' | 'J' | 's' | 'S') => Motion::Next,
        KeyCode::Up | KeyCode::Char('k' | 'K' | 'w' | 'W') => Motion::Previous,
        KeyCode::Right | KeyCode::Char('l' | 'L' | 'd' | 'D' | ' ') | KeyCode::Enter => {
            Motion::Open
        }
        KeyCode::Left | KeyCode::Char('h' | 'H' | 'a' | 'A') | KeyCode::Backspace => Motion::Back,
        KeyCode::Esc => Motion::Home,
        KeyCode::Char('q' | 'Q') => Motion::Quit,
        KeyCode::Char('r' | 'R') => Motion::Refresh,
        KeyCode::Home | KeyCode::Char('g') => Motion::First,
        KeyCode::End | KeyCode::Char('G') => Motion::Last,
        // Counting from one on the screen, from zero in the code.
        KeyCode::Char(digit @ '1'..='9') => Motion::Highlight(digit as usize - '1' as usize),
        _ => Motion::Ignore,
    }
```

with:

```rust
    let motion = KEYS.motion_for(&with_counting_modifier(key));
    motion.copied().unwrap_or(Motion::Ignore)
```

In `src/tui/keys.rs`, replace:

```rust
    key.kind == KeyEventKind::Press
        && key.modifiers.contains(KeyModifiers::CONTROL)
        && matches!(key.code, KeyCode::Char('q' | 'Q'))
```

with:

```rust
    is_press(&key) && KeyChord::ctrl('q').matches(&with_counting_modifier(key))
```

- [ ] **Step 4: Run the tests**

Run: `cargo test --lib tui::`

Expected: PASS.

- [ ] **Step 5: Commit**

```sh
git add src
git commit -m "refactor: keep the shell's keys in one table"
```

### Task 2: The table of layers

**Files:**

- Change and test: `src/tui/input.rs`

- [ ] **Step 1: Write the failing tests**

In `src/tui/input.rs`, replace:

```rust
    use crate::tui::summary::fixtures::draw_week;
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
```

with:

```rust
    use crate::render::summary::view::ComparedCell;
    use crate::tui::summary::fixtures::draw_week;
    use crossterm::event::{KeyCode, KeyModifiers};

    /// Each layer in the order it is closed, with a key it takes from the ones
    /// below it.
    #[test]
    fn a_key_belongs_to_the_top_layer_that_is_open() {
        let down = KeyEvent::new(KeyCode::Down, KeyModifiers::NONE);
        let focus = KeyEvent::new(KeyCode::Left, KeyModifiers::ALT);
        let mut app = App::new();
        draw_week(&mut app);
        app.open_dashboard(7);
        app.open_version(true);
        app.focus = Panel::Summary;
        app.summary.state.comparison = Some(ComparedCell { row: 0, column: 0 });
        assert_eq!(find_layer(&app, true, &focus), Layer::Comparison);
        app.summary.state.comparison = None;
        assert_eq!(find_layer(&app, true, &focus), Layer::Version);
        app.version = None;
        assert_eq!(find_layer(&app, true, &focus), Layer::PanelFocus);
        assert_eq!(find_layer(&app, true, &down), Layer::Summary);
        app.focus = Panel::Menu;
        assert_eq!(find_layer(&app, true, &down), Layer::Command);
        assert_eq!(find_layer(&app, false, &down), Layer::Dashboard);
        app.dashboard = None;
        assert_eq!(find_layer(&app, false, &down), Layer::Menu);
        assert_eq!(find_layer(&app, false, &focus), Layer::PanelFocus);
    }

    #[test]
    fn the_forced_quit_is_over_every_modal() {
        let mut app = App::new();
        app.open_version(true);
        app.focus = Panel::Summary;
        app.summary.state.comparison = Some(ComparedCell { row: 0, column: 0 });
        assert_eq!(
            press(&mut app, KeyCode::Char('q'), KeyModifiers::CONTROL),
            Intent::Quit
        );
        assert!(app.summary.state.is_comparing() && app.version.is_some());
    }

    /// A held arrow goes on through a menu. A held Enter opens one menu, and not
    /// the row under the cursor in it as well.
    #[test]
    fn a_held_key_moves_on_but_opens_only_once() {
        let mut app = App::new();
        let mut send = |code, kind| {
            let key = KeyEvent::new_with_kind(code, KeyModifiers::NONE, kind);
            let intent = route(&mut app, None, Input::Key(key), 20, 0.0);
            assert_eq!(intent, Intent::Stay, "{key:?}");
            (app.breadcrumb(), app.cursor())
        };
        let at = |place: &str, row| (place.to_owned(), row);
        for (code, kind, row) in [
            (KeyCode::Down, KeyEventKind::Press, 1),
            (KeyCode::Down, KeyEventKind::Repeat, 2),
            (KeyCode::Down, KeyEventKind::Release, 2),
            (KeyCode::Up, KeyEventKind::Repeat, 1),
            (KeyCode::Up, KeyEventKind::Release, 1),
        ] {
            assert_eq!(send(code, kind), at("Home", row), "{code:?} {kind:?}");
        }
        for kind in [
            KeyEventKind::Press,
            KeyEventKind::Repeat,
            KeyEventKind::Repeat,
            KeyEventKind::Release,
        ] {
            let opened = at("Home › Log a feed", 0);
            assert_eq!(send(KeyCode::Enter, kind), opened, "{kind:?}");
        }
    }

    #[test]
    fn letting_a_key_go_turns_no_tab_of_the_dashboard() {
        let mut app = App::new();
        draw_week(&mut app);
        app.open_dashboard(7);
        let tab = |app: &App| app.dashboard.as_ref().expect("just opened").tab;
        let first = tab(&app);
        press(&mut app, KeyCode::Tab, KeyModifiers::NONE);
        let second = tab(&app);
        assert_ne!(second, first);
        let released =
            KeyEvent::new_with_kind(KeyCode::Tab, KeyModifiers::NONE, KeyEventKind::Release);
        route(&mut app, None, Input::Key(released), 20, 0.0);
        assert_eq!(tab(&app), second);
    }
```

In `src/tui/input.rs`, replace:

```rust
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

with:

```rust
    use crossterm::event::{KeyCode, KeyModifiers};
```

- [ ] **Step 2: Run them**

Run: `cargo test --lib tui::input`

Expected: FAIL. It does not compile: `cannot find function 'find_layer' in this
scope`.

- [ ] **Step 3: Ask one table who takes a key**

In `src/tui/input.rs`, replace:

```rust
//! Routes input to the focused panel before a command can consume it.
```

with:

```rust
//! Who a key belongs to: the layers of the shell's keyboard, from the top down.
//!
//! [`find_layer`] is the whole order in one table, and [`route`] gives the key
//! to the layer it names. A paste is text for a question, so it goes to a
//! running command or nowhere.

use avandar_tui_kit::widgets::command::{KeyClaim, KeyLayer, find_key_layer, is_press};
use crossterm::event::{KeyEvent, KeyEventKind};
```

In `src/tui/input.rs`, replace:

```rust
};
```

with:

```rust
};

/// What can have the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layer {
    /// The chord that ends the session from anywhere.
    ForcedQuit,
    /// The comparison over the whole screen.
    Comparison,
    /// The version modal.
    Version,
    /// The chords that move between the two panels.
    PanelFocus,
    /// The focused Summary panel.
    Summary,
    /// The command running in the left panel.
    Command,
    /// The dashboard in the left panel.
    Dashboard,
    /// The menu, when nothing is over it.
    Menu,
}

/// The first layer that takes the key.
fn find_layer(app: &App, is_command_running: bool, key: &KeyEvent) -> Layer {
    let is_forced_quit = |key: &KeyEvent| forces_quit(*key);
    let is_panel_focus =
        |key: &KeyEvent| matches!(motion_for(*key), Motion::FocusMenu | Motion::FocusSummary);
    let open = KeyClaim::when_open;
    let layers = [
        (Layer::ForcedQuit, KeyClaim::Keys(&is_forced_quit)),
        (Layer::Comparison, open(app.summary.state.is_comparing())),
        (Layer::Version, open(app.version.is_some())),
        (Layer::PanelFocus, KeyClaim::Keys(&is_panel_focus)),
        (Layer::Summary, open(app.focus == Panel::Summary)),
        (Layer::Command, open(is_command_running)),
        (Layer::Dashboard, open(app.dashboard.is_some())),
    ]
    .map(|(id, claim)| KeyLayer { id, claim });
    find_key_layer(key, &layers).unwrap_or(Layer::Menu)
}
```

In `src/tui/input.rs`, replace:

```rust
    if let Input::Key(key) = &input {
        if forces_quit(*key) {
            return Intent::Quit;
        }
        if app.summary.state.is_comparing() {
            app.summary.state.apply(*key);
            return Intent::Stay;
        }
        let motion = motion_for(*key);
        if app.version.is_some() || matches!(motion, Motion::FocusMenu | Motion::FocusSummary) {
            return app.apply(motion, height);
        }
    }
    if app.focus == Panel::Summary {
        return summary_input(app, job, &input, height, now);
    }
    if let Some(job) = job {
        job.feed(input, now);
        return Intent::Stay;
    }
    let Input::Key(key) = input else {
        return Intent::Stay;
    };
    if app.dashboard.is_some() {
        return dashboard_key(app, key);
    }
    app.apply(motion_for(key), height)
}

fn summary_input(
    app: &mut App,
    job: Option<&mut Job>,
    input: &Input,
```

with:

```rust
    let key = match input {
        // Windows reports press and release; acting on both moves two rows.
        Input::Key(key) if key.kind == KeyEventKind::Release => return Intent::Stay,
        Input::Key(key) => key,
        Input::Pasted(_) => {
            if let Some(job) = job.filter(|_| app.focus == Panel::Menu) {
                job.feed(input, now);
            }
            return Intent::Stay;
        }
    };
    match find_layer(app, job.is_some(), &key) {
        Layer::ForcedQuit => return Intent::Quit,
        Layer::Comparison => {
            app.summary.state.apply(key);
        }
        Layer::Summary => return summary_key(app, job, key, height, now),
        Layer::Command => {
            if let Some(job) = job {
                job.feed(input, now);
            }
        }
        Layer::Dashboard => return dashboard_key(app, key),
        Layer::Version | Layer::PanelFocus | Layer::Menu => {
            return app.apply(motion_for(key), height);
        }
    }
    Intent::Stay
}

fn summary_key(
    app: &mut App,
    job: Option<&mut Job>,
    key: KeyEvent,
```

In `src/tui/input.rs`, replace:

```rust
    let Input::Key(key) = *input else {
        return Intent::Stay;
    };
    if key.kind != crossterm::event::KeyEventKind::Press {
```

with:

```rust
    if !is_press(&key) {
```

In `src/tui/input.rs`, replace:

```rust
        Motion::Quit => Intent::Quit,
        Motion::Refresh => Intent::Refresh,
        Motion::Home => {
            app.focus = Panel::Menu;
            job.map_or_else(
                || app.apply(Motion::Home, height),
                |job| {
                    job.feed(Input::Key(key), now);
                    Intent::Stay
                },
            )
        }
        Motion::Cancel => {
            app.focus = Panel::Menu;
            Intent::Stay
        }
```

with:

```rust
        Motion::Quit => return Intent::Quit,
        Motion::Refresh => return Intent::Refresh,
        Motion::Home => {
            app.focus = Panel::Menu;
            match job {
                Some(job) => job.feed(Input::Key(key), now),
                None => return app.apply(Motion::Home, height),
            }
        }
        Motion::Cancel => app.focus = Panel::Menu,
```

In `src/tui/input.rs`, replace:

```rust
            Intent::Stay
        }
    }
```

with:

```rust
        }
    }
    Intent::Stay
```

In `src/tui/input.rs`, replace:

```rust
fn dashboard_key(app: &mut App, key: crossterm::event::KeyEvent) -> Intent {
```

with:

```rust
fn dashboard_key(app: &mut App, key: KeyEvent) -> Intent {
```

- [ ] **Step 4: Run the tests**

Run: `cargo test --lib tui::`

Expected: PASS.

- [ ] **Step 5: Commit**

```sh
git add src
git commit -m "refactor: decide in one table which layer takes a key"
```

### Task 3: Finish

**Files:**

- Change: `docs/architecture.md`, `docs/tui.md`, `docs/decisions.md`

- [ ] **Step 1: Docs**

In `docs/architecture.md`, replace:

```markdown
| `tui/keys.rs` | what a keystroke means, including panel focus, as a `Motion`. Pure. |
| `tui/input.rs` | routes keys and pastes to the focused panel, with modal and forced-quit priority. |
```

with:

```markdown
| `tui/keys.rs` | what a keystroke means, including panel focus, as a `Motion`. One table of `avandar-tui-kit`. Pure. |
| `tui/input.rs` | who a key belongs to: one table of layers, from the forced quit down to the menu, and what each does with it. |
```

In `docs/architecture.md`, replace:

```markdown
| `avandar-tui-kit` (`charts`, `document`, `tasks`, `term`, `tokio`, `widgets`) | Taking the terminal and giving it back, after a crash too, and waiting for a key or a whole paste. Running one read or check off the event loop, keeping the last good reading, and queuing what is typed ahead. Measuring, cutting and wrapping text in terminal cells. The palettes, and the look of the eleven roles every app has. Bars, sparklines, stripes, columns, line plots, the browsable table and receipt tables. The text of the pager. Pinned to one commit. |
```

with:

```markdown
| `avandar-tui-kit` (`charts`, `document`, `tasks`, `term`, `tokio`, `widgets`) | Taking the terminal and giving it back, after a crash too, and waiting for a key or a whole paste. Running one read or check off the event loop, keeping the last good reading, and queuing what is typed ahead. Measuring, cutting and wrapping text in terminal cells. The palettes, and the look of the eleven roles every app has. Bars, sparklines, stripes, columns, line plots, the browsable table and receipt tables. The text of the pager. The table of the shell's keys, and which layer of the screen takes one. Pinned to one commit. |
```

In `docs/tui.md`, replace:

```markdown
Version modal retains its own keys until it closes.
```

with:

```markdown
Version modal retains its own keys until it closes.

A key goes to the first of these that is there: `Ctrl-Q`, the comparison, the
Version modal, a focus chord, the focused Summary, the running command, the
Dashboard, and the Menu. A key that is held moves the cursor again and again,
and does everything else once.
```

In `docs/decisions.md`, replace:

```markdown
**Revisit when.** Nothing paints text for a host any more.
```

with:

```markdown
**Revisit when.** Nothing paints text for a host any more.

## The keys of the shell are a table, and so is their order

**Decision.** What each key asks for is one `MotionTable` of `avandar-tui-kit`
in `tui/keys.rs`, and who gets a key is one table of layers in `tui/input.rs`.
The motions, the one-handed bindings and the order of the layers stay here.

**Why.** Both were nested conditions. A binding could be read only by following
every branch, and the order in which a modal, a focus chord and a command take
a key only by reading four returns in a row. A test now holds the whole map.

**Consequences.** Every binding is kept. Terminals that report a held key as a
repeat move the cursor with it, as the others always did, and Windows no longer
turns two tabs of the Dashboard for one key. The summary, the prompts, the
listings and the Dashboard on its own keep their own small maps, because there
a letter or a digit means something else.

**Revisit when.** A panel is added that takes keys before another one does.
```

- [ ] **Step 2: Checks**

Run:

```sh
export RUSTUP_TOOLCHAIN=1.95.0
just check
cargo test --locked
python3 tests/support/piped_output.py "$BEFORE/huckleberry-cli" target/debug/huckleberry-cli
python3 tests/support/interactive_pty.py --scenario all
grep -nE "match key.code" src/tui/keys.rs src/tui/input.rs
```

Expected: everything passes, with 1,494 tests in all. The comparison ends in
`158 outputs compared, 0 different`, the journeys in `PTY checks passed`, and
the last command prints nothing. Fix what they report, then run all of them
again. The journeys need `CARGO_TARGET_DIR` unset, and reach no account and no
network.

- [ ] **Step 3: Commit and push**

```sh
git add docs
git commit -m "docs: say where a key of the shell goes"
git push -u origin HEAD
rm -r "$BEFORE"
```

The app has no checks that run on a branch, so step 2 is what counts. Landing
means that `feat/toolkit` holds these commits. The app's `main` does not move
and nothing is published.
