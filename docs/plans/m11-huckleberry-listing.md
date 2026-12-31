# `m11-huckleberry-listing` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every searchable list of huckleberry-cli is the toolkit's `Listing`,
browsed as its `ListingState`, whether it fills the screen, is hosted by the
shell, is a question of a form or goes to a pipe.

**Architecture:** A command still hands `src/listing/` its rows. `part.rs` gives
them to the toolkit, `browser.rs` adds this tool's keys and the words at the
foot, `paint.rs` adds the two looks the part does not have, `screen.rs` takes the
terminal for a list on its own, and `mod.rs` holds the two loops. The form's
picker holds the same browser.

**Tech Stack:** Rust edition 2024, ratatui 0.30, crossterm 0.29, and
`avandar-tui-kit` with features `charts`, `clap`, `document`, `tasks`, `term`,
`tokio` and `widgets`, from one commit.

**Repository:** `jpsyx/huckleberry-cli`, from the branch `feat/toolkit`. Every
path is relative to that repository.

**Specs:** [roadmap, M11](../specs/roadmap.md#m11-widgets-pick-and-tree),
[the listing](../specs/avandar-tui-widgets.md#the-listing) and
[the adoption](../specs/avandar-tui-widgets.md#huckleberry-cli).

---

## Before you start

| Needs | Command | Expected |
| --- | --- | --- |
| `m11-huckleberry-select`, on `feat/toolkit` | `git fetch origin && git show origin/feat/toolkit:src/prompt/select/control.rs \| grep -c "pub fn question_keys"` | `1` |
| `ListingState`, in the toolkit commit the app names | `cargo doc -p avandar-tui-widgets --no-deps && ls target/doc/avandar_tui_widgets/pick/struct.ListingState.html` | The file is there |
| The app passes at its base | `git switch -c feat/toolkit-listing origin/feat/toolkit && cargo test --locked` | 1,510 tests pass |
| The build from before the change | `cargo build && mkdir -p "$BEFORE" && cp target/debug/huckleberry-cli "$BEFORE/"`, after `export BEFORE="$(mktemp -d)"` | The copy is there, outside this repository |

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `widgets::pick` has the items under [Consumes](#consumes) | The page of `pick` in the documentation built above | Import from the module that holds it. A missing item is a toolkit change: stop and say so. |
| `question_keys` in `src/prompt/select/control.rs` is the one-handed table without the keys that go forward and without Backspace | `grep -n -B2 -A3 "pub fn question_keys" src/prompt/select/control.rs` | It comes with `m11-huckleberry-select`. A listing needs the same keys: take them out in `src/listing/browser.rs`. |
| `Theme::paint_line` in `src/theme.rs` paints a line over its own style | `grep -n -A8 "pub fn paint_line" src/theme.rs` | It comes with `m11-huckleberry-select`. |
| The shell takes the terminal with `TerminalGuard`, and a paste comes as `Input::Pasted` | `grep -n "TerminalSettings::full_screen\|from_key_or_paste" src/tui/shell.rs src/prompt/host.rs` | It comes with `m3-huckleberry-term`. A list on its own does the same here. |
| `prompt::pager::page` shows lines until somebody goes back | `grep -n "pub fn page" src/prompt/pager.rs` | It comes with `m9a-huckleberry-pager`: open the details with what is there. |

## Interfaces

### Consumes

```rust
// avandar_tui_kit::widgets::pick
pub struct ListingColumn { pub header: String, pub paint: Paint }
pub struct ListingGroup { pub label: String, pub paint: Paint }
pub enum ListingAnswer { Chosen, Refused(String), Nothing }
pub struct ListingRow<K> {
    pub key: K, pub cells: Vec<String>, pub group: Option<ListingGroup>,
    pub note: Option<String>, pub paint: Option<Paint>, pub answer: ListingAnswer,
}
pub struct Listing<K> {
    pub title: String, pub columns: Vec<ListingColumn>, pub rows: Vec<ListingRow<K>>,
    pub query: String, pub words: ListingWords,
}
pub enum ListingOutcome<K> { Ignored, Consumed, Chosen(K), Cancelled }

impl<K> Listing<K> {
    pub fn new(title: impl Into<String>, columns: Vec<ListingColumn>, rows: Vec<ListingRow<K>>) -> Self;
    pub fn matching_rows(&self) -> Vec<usize>;
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
}

impl<K: Clone + PartialEq> ListingState<K> {
    pub fn new(listing: Listing<K>) -> Self;
    pub fn default_settings() -> ListSettings;
    pub fn with_settings(self, settings: ListSettings) -> Self;
    pub const fn listing(&self) -> &Listing<K>;
    pub const fn is_searching(&self) -> bool;
    pub fn query(&self) -> &str;
    pub fn replace_rows(&mut self, rows: Vec<ListingRow<K>>);
    pub fn refuse(&mut self, reason: impl Into<String>);
    pub fn highlighted_row(&self) -> Option<usize>;
    pub fn highlight_row(&mut self, row: usize) -> bool;
    pub fn handle_key(&mut self, key: &KeyEvent) -> ListingOutcome<K>;
    pub fn handle_paste(&mut self, text: &str) -> ListingOutcome<K>;
    pub fn apply(&mut self, motion: Motion) -> ListingOutcome<K>;
    pub fn record_size(&mut self, size: Size);
    pub fn cursor_position(&self, area: Rect) -> Option<Position>;
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
}

impl ListingWords {
    pub fn with_one(self, one: impl Into<String>) -> Self;
    pub fn with_many(self, many: impl Into<String>) -> Self;
    pub fn with_empty(self, empty: impl Into<String>) -> Self;
}

// avandar_tui_kit::term
impl TerminalGuard {
    pub fn enter(choice: ScreenChoice, settings: &TerminalSettings) -> Result<Self, TermError>;
    pub fn restore(&mut self) -> Result<(), TermError>;
}
impl TerminalSettings { pub fn full_screen() -> Self; }
impl InputReader {
    pub fn new() -> Self;
    pub fn next_input(&mut self, wait: Duration) -> Result<Option<KeyOrPaste>, TermError>;
}
pub fn install_panic_hook();

// avandar_tui_kit::widgets::command
impl<M: Clone> MotionTable<M> {
    pub fn new(bindings: impl IntoIterator<Item = (KeyChord, M)>) -> Self;
    pub fn with_bindings(self, bindings: impl IntoIterator<Item = (KeyChord, M)>) -> Self;
    pub fn motion_for(&self, key: &KeyEvent) -> Option<&M>;
}
```

### Produces

```rust
// src/listing/mod.rs
impl Listing<'_> {
    pub fn lines(&self, theme: Theme) -> Vec<String>;
    pub(crate) fn browser(&self, today: Style, is_choosing: bool, hints: Hints) -> Browser;
}
pub use row::{Column, Role, Row};

// src/listing/browser.rs, inside the crate
pub struct Hints {
    pub moving: &'static str, pub searching: &'static str, pub filtered: &'static str,
}
impl Browser {
    pub fn highlighted_row(&self) -> Option<usize>;
    pub fn highlight_row(&mut self, row: usize);
    pub const fn is_searching(&self) -> bool;
    pub fn replace_rows(&mut self, fresh: Self);
    pub fn refuse(&mut self, reason: &str);
    pub fn end_search(&mut self);
    pub fn clear_filter(&mut self) -> bool;
    pub fn handle_key(&mut self, key: &KeyEvent) -> ListingOutcome<String>;
    pub fn handle_paste(&mut self, text: &str) -> ListingOutcome<String>;
    pub fn fit_size(&self, room: (u16, u16)) -> Size;
    pub fn record_size(&mut self, size: Size);
    pub fn to_lines(&self, size: Size, theme: Theme) -> Vec<Line<'static>>;
}

// src/listing/screen.rs, inside the module
pub struct Screen { /* the guard, the reader and the screen */ }
impl Screen {
    pub fn enter() -> Result<Self>;
    pub fn draw(&mut self, browser: &mut Browser, theme: Theme) -> Result<()>;
    pub fn next_input(&mut self) -> Result<Option<Input>>;
    pub fn leave(&mut self) -> Result<()>;
}

// src/prompt/flow/listing.rs
impl ListingControl { pub fn refresh(&mut self, fresh: Self); }

// src/tui/forms.rs
impl Forms { pub const fn cancel_home(&mut self); }

// src/render/now/piece.rs, exported by render::now
pub struct Piece { pub text: String, pub tone: Tone }

// src/theme.rs
impl Theme { pub fn without_bold(self) -> Self; }
```

`Listing::{new, rows, today, empty, query, verb, show, show_with_outcome,
choose}` and `ListingControl::{create_listing, value, apply, render}` keep their
signatures. Gone: `listing::{layout, model, state}` with everything in them,
`listing::{Line, Piece, State, Flow, Key}`, `Listing::group_heading`, whose one
caller handed the heading back as it was, `Row::selectable`, which said again
whether there is a `refusal`, and `ListingControl::refresh_rows`.

## Files

Three files are deleted: `src/listing/layout.rs`, `src/listing/model.rs` and
`src/listing/state.rs`.

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/render/now/piece.rs` | create | A text in one look, which only `h now` still has |
| `src/render/now.rs`, `src/render/now/layout.rs` | change | Where it comes from |
| `src/theme.rs` | change | The looks of a list that fills the screen |
| `src/listing/row.rs` | create | What a command lists |
| `src/listing/part.rs` | create | The same as the toolkit takes it |
| `src/listing/paint.rs` | create | The color of a kind, and the cursor of a search |
| `src/listing/browser.rs` | create | Somebody looking through a listing |
| `src/listing/screen.rs` | create | The terminal of a list on its own |
| `src/listing/mod.rs` | change | The listing on the terminal, in the shell and in a pipe |
| `src/listing/layout.rs`, `src/listing/model.rs`, `src/listing/state.rs` | delete | |
| `src/prompt/flow/listing.rs`, `src/prompt/flow/view.rs` | change | A listing as a question of a form |
| `src/tui/job.rs`, `src/tui/forms.rs` | change | An Escape that a list used does not lead Home later |
| `src/commands/foods.rs` | change | Without its own heading |
| `tests/listing_search.rs` | create | A search in the shell and in a form |
| `src/commands/edit/mod.rs`, `src/render/log.rs`, `tests/form_entries.rs`, `tests/interactive_options.rs`, `tests/menu_choices.rs`, `tests/pump_edit.rs`, `tests/support/interactive_pty.py` | change | Their tests |
| `docs/architecture.md`, `docs/dashboards.md`, `docs/decisions.md`, `docs/tui.md` | change | Whose the listing is, and its keys |

What this slice covers of [the inventory](../inventory/huckleberry-cli.md):

| Entry | Where it goes |
| --- | --- |
| Searchable, grouped, column-aligned list view | `Listing` and `ListingState`, with this tool's keys, words and colors |
| Column-width allocator | Inside the toolkit's listing |
| Pluralizer for status counts (marginal) | `ListingWords`. The singular of what a command lists stays in `src/listing/part.rs`. |
| Form control adapters | The searchable list. The others follow in `m12-huckleberry-fields` and `m12-huckleberry-forms`. |

## Rules for this slice

- **A pipe gets every byte it got before.** `Listing::lines` prints at the
  natural width, with each text as it was typed.
- **The words stay:** the marker `› `, every hint there is, what an empty list
  says and why a row cannot be chosen. One hint is new, for a search that was
  kept. It begins with `Esc clears filter`, because the panels cut its end.
- **A row keeps its number** while a search leaves others out. The numbers end
  in one column, and the column headings stand over their cells.
- **Enter chooses also while a search is typed, and ends the typing.** When it
  chose nothing, the filter stays with its text, its count and the reason, and
  `/` goes on typing it.
- **The first Escape drops a filter that somebody typed and kept, and the second
  leaves**: a list on its own closes, the shell and a form go Home. A filter that
  came with the command is not dropped: Escape leaves at once, as today. While a
  search is typed, Left drops it, and Escape drops it in a list on its own and
  goes Home in the shell and in a form, as their hints say. Ctrl+C and Ctrl+D
  leave at once.
- **Outside a search, a digit highlights the shown row with that number.** A
  number that is not shown does nothing, and a digit never chooses. In a search
  it is text.
- **A paste is text in a search and nothing anywhere else.** The shell and a form
  get a paste as one text today. A list on its own does not, so it takes the
  terminal as the shell does, on standard output as today.
- **Right, Space, `l`, `d` and Backspace do nothing in a listing.**
- **A held key moves on and does everything else once.** An arrow that is held
  after it dropped a search does not leave the list too.
- **The highlighted row has the band of the shared palette**, from its marker to
  the edge: bold and bright white on a dark background, as today, shaded on a
  light one, and reversed where the terminal did not say or where there is no
  color. Only the first is bold. The app assumes a dark background until
  `m4-huckleberry-background`, so the tests make the other themes themselves,
  and one changes the theme under an open list as a late answer will.
- **A list that fills the screen has no other bold text**, as today. In the
  shell a heading is bold, also as today.
- **An entry that is gone is never swapped for its neighbor.** A form says so,
  and takes the next choice only after somebody moved.
- **Two looks are added to the part's lines**, in `src/listing/paint.rs` and
  nowhere else: a kind has the color of its row, and a search has a drawn
  cursor, because the shell's host takes lines and no cursor.

---

### Task 1: What `h now` is made of

**Files:**

- Create: `src/render/now/piece.rs`
- Change: `src/render/now.rs`, `src/render/now/layout.rs`

The listing's own lines go in Task 3. `h now` borrowed one type from them. This
step moves code and changes nothing that runs, so the tests that are there say
whether it is right.

- [ ] **Step 1: Give `h now` its own pieces**

Create `src/render/now/piece.rs`:

```rust
//! A piece of the lines `h now` is made of.

use crate::theme::Tone;

/// A text in one look.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    /// The text.
    pub text: String,
    /// What to paint it.
    pub tone: Tone,
}

impl Piece {
    /// A piece of text in one tone.
    #[must_use]
    pub fn new(text: impl Into<String>, tone: Tone) -> Self {
        Self {
            text: text.into(),
            tone,
        }
    }
}
```

In `src/render/now.rs`, delete:

```rust
use crate::listing::Piece;
```

In `src/render/now.rs`, replace:

```rust
mod layout;
```

with:

```rust
mod layout;
mod piece;
```

In `src/render/now.rs`, replace:

```rust
mod layout_tests;
```

with:

```rust
mod layout_tests;

pub use piece::Piece;
```

In `src/render/now/layout.rs`, replace:

```rust
use super::{GAP, LABEL, Row};
use crate::listing::Piece;
```

with:

```rust
use super::Piece;
use super::{GAP, LABEL, Row};
```

- [ ] **Step 2: Run the tests**

Run: `cargo test --lib render::now`

Expected: PASS.

- [ ] **Step 3: Commit**

```sh
git add src/render
git commit -m "refactor: keep the pieces of h now beside it"
```

### Task 2: A list that fills the screen

**Files:**

- Change and test: `src/theme.rs`

- [ ] **Step 1: Write the failing test**

In `src/theme.rs`, replace:

```rust
    #[test]
    fn a_line_a_part_drew_is_painted_span_by_span() {
```

with:

```rust
    #[test]
    fn a_list_that_fills_the_screen_is_bold_only_under_the_cursor() {
        let is_bold = |theme: Theme, tone| {
            let style = theme.without_bold().style(tone);
            style.add_modifier.contains(Modifier::BOLD)
        };
        let [dark, light, unknown, no_color] = every_theme();
        for theme in [dark, light, unknown] {
            for tone in [Tone::Heading, Tone::Accent, Tone::Value, Tone::Muted] {
                assert!(!is_bold(theme, tone), "{tone:?}");
            }
        }
        assert!(is_bold(dark, Tone::Selected));
        assert!(is_bold(no_color, Tone::Heading), "all that sets it apart");
    }

    #[test]
    fn a_line_a_part_drew_is_painted_span_by_span() {
```

- [ ] **Step 2: Run it**

Run: `cargo test --lib theme`

Expected: FAIL. It does not compile: `no method named 'without_bold' found for
struct 'theme::Theme' in the current scope`.

- [ ] **Step 3: Leave bold to the cursor**

In `src/theme.rs`, replace:

```rust
        style
```

with:

```rust
        style
    }

    /// This theme with the roles of a list as [`Self::regular_style`] has
    /// them, for a list that fills the screen.
    #[must_use]
    pub fn without_bold(self) -> Self {
        let mut shared = self.shared;
        for tone in [Tone::Heading, Tone::Accent, Tone::Value, Tone::Muted] {
            if let Some(role) = tone.shared() {
                shared = shared.with_role(role, self.regular_style(tone));
            }
        }
        Self { shared, ..self }
```

- [ ] **Step 4: Run it again**

Run: `cargo test --lib theme`

Expected: PASS.

- [ ] **Step 5: Commit**

```sh
git add src/theme.rs
git commit -m "feat: give a full-screen list a theme without bold"
```

### Task 3: The listing

**Files:**

- Create and test: `src/listing/browser.rs`, `src/listing/paint.rs`,
  `src/listing/part.rs`
- Create: `src/listing/row.rs`, `src/listing/screen.rs`
- Delete: `src/listing/layout.rs`, `src/listing/model.rs`,
  `src/listing/state.rs`
- Change and test: `src/listing/mod.rs`
- Change: `src/prompt/flow/listing.rs`, `src/prompt/flow/view.rs`,
  `src/commands/foods.rs`
- Test: `src/commands/edit/mod.rs`, `src/render/log.rs`,
  `tests/form_entries.rs`, `tests/interactive_options.rs`,
  `tests/listing_search.rs`, `tests/menu_choices.rs`, `tests/pump_edit.rs`,
  `tests/support/interactive_pty.py`

- [ ] **Step 1: Take out the test of a heading that a caller words**

Run:

```sh
perl -0pi -e 's/\n    #\[test\]\n    fn a_group_heading_is_rendered_from_its_key.*?\n    \}\n//s' src/listing/mod.rs
```

Expected: no output, and `git diff --stat` names one file with seven lines gone.

- [ ] **Step 2: Write the failing tests**

The tests of the keys move from `tests/menu_choices.rs` to the browser. What
the toolkit's own tests hold goes with the code: sharing out the width,
grouping, matching, and the first line of the window. `tests/listing_search.rs`
takes the same steps in the shell and in a form, and the journeys take them in a
real terminal, where a paste comes between the marks of a bracketed paste.

Create `src/listing/browser.rs`:

```rust
//! Somebody looking through a listing.
//!
//! The part of `avandar-tui-kit` holds the highlight, the search and the
//! scrolling. Here are the keys this tool adds to it, and what the line at the
//! foot says.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::listing::{Column, Listing, Role};
    use crossterm::event::{KeyEventKind, KeyModifiers};
    use ratatui::style::{Color, Modifier, Style};

    const COLUMNS: [Column; 2] = [
        Column::new("name", Role::Key),
        Column::new("kind", Role::Kind),
    ];

    const HINTS: Hints = Hints {
        moving: "keys that move",
        searching: "keys that search",
        filtered: "keys that move in a filter",
    };

    fn rows(num_rows: usize) -> Vec<Row> {
        let to_row = |row: usize| Row::new(row.to_string(), [format!("food {row}"), "mine".into()]);
        (0..num_rows).map(to_row).collect()
    }

    /// Twelve foods in a window that shows six of them.
    fn browse() -> Browser {
        let listing = Listing::new("Foods", "foods", &COLUMNS).rows(rows(12));
        let mut browser = listing.browser(Style::new(), true, HINTS);
        browser.record_size(Size::new(40, 10));
        browser
    }

    fn press(browser: &mut Browser, code: KeyCode) -> ListingOutcome<String> {
        browser.handle_key(&KeyEvent::from(code))
    }

    fn hold_control(browser: &mut Browser, letter: char) -> ListingOutcome<String> {
        let key = KeyEvent::new(KeyCode::Char(letter), KeyModifiers::CONTROL);
        browser.handle_key(&key)
    }

    fn type_text(browser: &mut Browser, text: &str) {
        for letter in text.chars() {
            assert_eq!(
                press(browser, KeyCode::Char(letter)),
                ListingOutcome::Consumed
            );
        }
    }

    fn drawn(browser: &Browser, (width, height): (u16, u16)) -> Vec<String> {
        let lines = browser.to_lines(Size::new(width, height), Theme::dark(false));
        lines.iter().map(ToString::to_string).collect()
    }

    /// The row each key leads to from the third one.
    #[track_caller]
    fn assert_moves(keys: &[KeyCode], row: usize) {
        for key in keys {
            let mut browser = browse();
            browser.highlight_row(2);
            let _ = press(&mut browser, *key);
            assert_eq!(browser.highlighted_row(), Some(row), "{key:?}");
        }
    }

    #[test]
    fn a_listing_moves_with_vim_and_wasd_and_by_half_a_screen() {
        let letters = |letters: &str| letters.chars().map(KeyCode::Char).collect::<Vec<_>>();
        assert_moves(&letters("jJsS"), 3);
        assert_moves(&letters("kKwW"), 1);
        assert_moves(&letters("pPlLdD "), 2);
        assert_moves(&[KeyCode::Right, KeyCode::Backspace], 2);
        assert_moves(&[KeyCode::PageDown], 5);
        assert_moves(&letters("uU"), 0);
        assert_moves(&letters("G"), 11);
        assert_moves(&letters("g"), 0);
        assert_moves(&letters("7"), 6);
    }

    #[test]
    fn back_leaves_a_listing_and_control_c_leaves_it_from_a_search_too() {
        for code in ['h', 'H', 'a', 'A', 'q'].map(KeyCode::Char) {
            assert_eq!(
                press(&mut browse(), code),
                ListingOutcome::Cancelled,
                "{code:?}"
            );
        }
        for code in [KeyCode::Left, KeyCode::Esc] {
            assert_eq!(
                press(&mut browse(), code),
                ListingOutcome::Cancelled,
                "{code:?}"
            );
        }
        for letter in ['c', 'd'] {
            let mut browser = browse();
            type_text(&mut browser, "/tea");
            assert_eq!(
                hold_control(&mut browser, letter),
                ListingOutcome::Cancelled
            );
        }
    }

    #[test]
    fn letters_are_text_while_a_listing_is_searched() {
        let mut browser = browse();
        type_text(&mut browser, "/hush wasd WASD 12");
        assert!(browser.is_searching());
        let title = &drawn(&browser, (60, 10))[0];
        assert!(
            title.starts_with("Foods /hush wasd WASD 12\u{258c}"),
            "{title}"
        );
    }

    #[test]
    fn a_paste_is_typed_into_a_search_and_does_nothing_elsewhere() {
        let mut browser = browse();
        assert_eq!(browser.handle_paste("jq/\n"), ListingOutcome::Ignored);
        assert!(!browser.is_searching());
        assert_eq!(browser.highlighted_row(), Some(0));
        assert_eq!(drawn(&browser, (40, 10))[0], "Foods 12 foods");
        type_text(&mut browser, "/");
        assert_eq!(browser.handle_paste("food\n11"), ListingOutcome::Consumed);
        let title = &drawn(&browser, (40, 10))[0];
        assert!(title.starts_with("Foods /food 11\u{258c}"), "{title}");
    }

    #[test]
    fn a_row_keeps_its_number_while_a_search_leaves_others_out() {
        let mut browser = browse();
        type_text(&mut browser, "/food 1");
        let rows = drawn(&browser, (30, 10));
        let shown: Vec<&str> = rows[3..6].iter().map(|row| row.trim_end()).collect();
        let expected = [
            "›  2. food 1   mine",
            "  11. food 10  mine",
            "  12. food 11  mine",
        ];
        assert_eq!(shown, expected);
    }

    #[test]
    fn enter_chooses_from_a_search_and_the_arrows_still_move() {
        let mut browser = browse();
        type_text(&mut browser, "/food 1");
        let _ = press(&mut browser, KeyCode::Down);
        let _ = hold_control(&mut browser, 'j');
        let _ = hold_control(&mut browser, 'k');
        let chosen = ListingOutcome::Chosen("10".to_owned());
        assert_eq!(press(&mut browser, KeyCode::Enter), chosen);
        let _ = press(&mut browser, KeyCode::PageDown);
        assert_eq!(browser.highlighted_row(), Some(11));
    }

    #[test]
    fn escape_and_the_left_arrow_drop_a_search_before_they_leave() {
        for code in [KeyCode::Esc, KeyCode::Left] {
            let mut browser = browse();
            type_text(&mut browser, "/11");
            assert_eq!(press(&mut browser, code), ListingOutcome::Consumed);
            assert!(!browser.is_searching());
            assert!(drawn(&browser, (40, 10))[0].contains("12 foods"));
            assert_eq!(press(&mut browser, code), ListingOutcome::Cancelled);
        }
    }

    /// Foods with nothing to look at, so Enter opens none of them.
    fn browse_without_details(query: Option<&str>) -> Browser {
        let listing = Listing::new("Foods", "foods", &COLUMNS).rows(rows(12));
        listing.query(query).browser(Style::new(), false, HINTS)
    }

    #[test]
    fn a_search_that_opened_nothing_stays_as_a_filter_that_escape_drops_first() {
        let mut browser = browse_without_details(None);
        type_text(&mut browser, "/food 1");
        assert_eq!(
            press(&mut browser, KeyCode::Enter),
            ListingOutcome::Consumed
        );
        assert!(!browser.is_searching());
        let screen = drawn(&browser, (40, 8));
        assert_eq!(screen[0], "Foods filter: food 1   3 of 12");
        assert_eq!(screen[7], "keys that move in a filter");
        assert_eq!(press(&mut browser, KeyCode::Esc), ListingOutcome::Consumed);
        let screen = drawn(&browser, (40, 8));
        assert_eq!(screen[0], "Foods 12 foods");
        assert_eq!(screen[7], "keys that move");
        assert_eq!(press(&mut browser, KeyCode::Esc), ListingOutcome::Cancelled);
    }

    #[test]
    fn only_the_first_and_the_last_match_and_a_shown_number_can_be_reached() {
        let mut browser = browse_without_details(None);
        type_text(&mut browser, "/food 1");
        let _ = press(&mut browser, KeyCode::Enter);
        for (code, row) in [
            (KeyCode::End, 11),
            (KeyCode::Home, 1),
            (KeyCode::Char('G'), 11),
            (KeyCode::Char('2'), 1),
            (KeyCode::Char('g'), 1),
        ] {
            assert_eq!(press(&mut browser, code), ListingOutcome::Consumed);
            assert_eq!(browser.highlighted_row(), Some(row), "{code:?}");
        }
        for digit in ['1', '3', '9', '0'] {
            let outcome = press(&mut browser, KeyCode::Char(digit));
            assert_eq!(outcome, ListingOutcome::Ignored, "{digit}");
            assert_eq!(browser.highlighted_row(), Some(1), "{digit}");
        }
    }

    #[test]
    fn escape_leaves_a_listing_that_was_opened_with_a_filter() {
        let mut browser = browse_without_details(Some("11"));
        let _ = press(&mut browser, KeyCode::Enter);
        assert_eq!(press(&mut browser, KeyCode::Esc), ListingOutcome::Cancelled);
        let mut browser = browse_without_details(Some("1"));
        type_text(&mut browser, "/1");
        let _ = press(&mut browser, KeyCode::Enter);
        assert_eq!(press(&mut browser, KeyCode::Esc), ListingOutcome::Consumed);
    }

    #[test]
    fn a_released_key_does_nothing() {
        for code in [
            KeyCode::Enter,
            KeyCode::Esc,
            KeyCode::Down,
            KeyCode::Char('q'),
        ] {
            let mut browser = browse();
            let kind = KeyEventKind::Release;
            let key = KeyEvent::new_with_kind(code, KeyModifiers::NONE, kind);
            assert_eq!(
                browser.handle_key(&key),
                ListingOutcome::Ignored,
                "{code:?}"
            );
            assert_eq!(browser.highlighted_row(), Some(0));
        }
    }

    #[test]
    fn a_held_key_moves_on_and_chooses_or_leaves_only_once() {
        let hold = |browser: &mut Browser, code| {
            let kind = KeyEventKind::Repeat;
            browser.handle_key(&KeyEvent::new_with_kind(code, KeyModifiers::NONE, kind))
        };
        let mut browser = browse();
        let _ = press(&mut browser, KeyCode::Down);
        assert_eq!(hold(&mut browser, KeyCode::Down), ListingOutcome::Consumed);
        assert_eq!(browser.highlighted_row(), Some(2));
        for code in [KeyCode::Enter, KeyCode::Esc, KeyCode::Left] {
            let mut browser = browse();
            type_text(&mut browser, "/food");
            if code != KeyCode::Enter {
                let _ = press(&mut browser, code);
            }
            for _ in 0..3 {
                let outcome = hold(&mut browser, code);
                let is_over = matches!(
                    outcome,
                    ListingOutcome::Cancelled | ListingOutcome::Chosen(_)
                );
                assert!(!is_over, "{code:?}");
            }
            assert_eq!(browser.is_searching(), code == KeyCode::Enter);
        }
    }

    /// Dark, light, unknown, and no color.
    fn every_theme() -> [Theme; 4] {
        [
            Theme::dark(true),
            Theme::from_background(Some(Color::Rgb(255, 255, 255)), false),
            Theme::from_background(None, false),
            Theme::from_background(None, true),
        ]
    }

    /// Checks the highlighted row, from its number to the last cell: bold and
    /// bright on a dark background, the shared shade on a light one, and
    /// reversed where neither is known or there is no color.
    #[track_caller]
    fn assert_highlight(theme: Theme, row: &Line<'_>) {
        let [dark, light, ..] = every_theme();
        let shade = light.style(Tone::Selected).bg;
        let look = match theme {
            _ if theme == dark => (None, Modifier::BOLD),
            _ if theme == light => (shade, Modifier::empty()),
            _ => (None, Modifier::REVERSED),
        };
        assert!(shade.is_some() && row.to_string().starts_with("›  1. food 0"));
        assert_eq!(row.width(), 40);
        for cell in row.styled_graphemes(row.style).skip(2) {
            let watched = Modifier::BOLD.union(Modifier::REVERSED);
            let modifiers = cell.style.add_modifier.intersection(watched);
            assert_eq!((cell.style.bg, modifiers), look, "{cell:?}");
            assert!(theme != dark || cell.style.fg == Some(Color::White));
        }
    }

    /// The theme changes under an open list when a terminal says late that its
    /// background is light.
    #[test]
    fn the_highlighted_row_has_the_band_of_its_palette_also_when_it_changes() {
        let [dark, light, unknown, no_color] = every_theme();
        let browser = browse();
        for theme in [dark, unknown, light, no_color] {
            for drawn_with in [theme, theme.without_bold()] {
                let lines = browser.to_lines(Size::new(40, 10), drawn_with);
                assert_highlight(theme, &lines[3]);
            }
        }
    }

    #[test]
    fn a_refused_row_says_why_until_the_next_key_and_ends_a_search() {
        let refused = Row::new("b", ["bread".into(), "theirs".into()]).refused("not yours");
        let listing = Listing::new("Foods", "foods", &COLUMNS).rows(vec![refused]);
        let mut browser = listing.browser(Style::new(), true, HINTS);
        let foot = |browser: &Browser| drawn(browser, (40, 8)).pop().unwrap_or_default();
        assert_eq!(foot(&browser), "keys that move");
        type_text(&mut browser, "/br");
        assert_eq!(foot(&browser), "keys that search");
        assert_eq!(
            press(&mut browser, KeyCode::Enter),
            ListingOutcome::Consumed
        );
        assert_eq!(foot(&browser), "not yours");
        assert_eq!(
            press(&mut browser, KeyCode::Char('j')),
            ListingOutcome::Consumed
        );
        assert_eq!(foot(&browser), "keys that move in a filter");
        type_text(&mut browser, "/e");
        assert_eq!(foot(&browser), "keys that search");
    }

    /// Half of a screen of eight lines. The foods with a note take two lines,
    /// and a group has a heading and a blank line above it, so fewer of them
    /// are passed and none goes by unseen.
    #[test]
    fn half_a_screen_is_counted_in_lines_and_passes_no_row_unseen() {
        let mut rows = rows(12);
        for (row, group) in rows.iter_mut().zip([["Mine"; 6], ["Theirs"; 6]].concat()) {
            let note = (group == "Mine").then(|| "ripe".to_owned());
            *row = row.clone().group(group).note(note);
        }
        let listing = Listing::new("Foods", "foods", &COLUMNS).rows(rows);
        let mut browser = listing.browser(Style::new(), true, HINTS);
        let size = Size::new(40, 12);
        browser.record_size(size);
        let shows = |browser: &Browser, row: usize| {
            let lines = drawn(browser, (size.width, size.height));
            lines
                .iter()
                .any(|line| line.contains(&format!(" food {row} ")))
        };
        let mut reached = vec![0];
        while browser.highlighted_row() != Some(11) {
            let before = browser.highlighted_row().expect("a row");
            let seen: Vec<usize> = (0..12).filter(|row| shows(&browser, *row)).collect();
            let _ = press(&mut browser, KeyCode::PageDown);
            let after = browser.highlighted_row().expect("a row");
            assert!(after > before, "{reached:?}");
            let is_shown = |row: &usize| seen.contains(row) || shows(&browser, *row);
            assert!(
                (before..=after).all(|row| is_shown(&row)),
                "{before} {after}"
            );
            reached.push(after);
        }
        assert_eq!(reached, [0, 2, 4, 5, 6, 10, 11]);
    }

    #[test]
    fn rows_are_numbered_and_headings_and_notes_are_not() {
        let mut rows = rows(2);
        rows[0] = rows[0].clone().group("Mine").note(Some("ripe".to_owned()));
        rows[1] = rows[1].clone().group("Theirs");
        let listing = Listing::new("Foods", "foods", &COLUMNS).rows(rows);
        let browser = listing.browser(Style::new(), true, HINTS);
        assert_eq!(browser.fit_size((30, 40)), Size::new(30, 10));
        assert_eq!(
            drawn(&browser, (30, 10)),
            [
                "Foods 2 foods",
                "",
                "     name    kind",
                "Mine",
                "› 1. food 0  mine             ",
                "       ripe",
                "",
                "Theirs",
                "  2. food 1  mine",
                "keys that move",
            ]
        );
    }
}
```

Create `src/listing/paint.rs`:

```rust
//! Two looks a listing of this tool has and the toolkit's part does not: the
//! kind of a row in a colour of its own, and the block that is the cursor of a
//! search.

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::style::Color;

    fn muted(theme: Theme) -> Style {
        theme.style(Tone::Muted)
    }

    #[test]
    fn a_kind_has_the_colour_of_its_row_or_the_accent() {
        let theme = Theme::dark(true);
        let to_line = |number: &'static str, kind: &'static str| {
            let number = Span::styled(number, muted(theme));
            Line::from(vec![number, Span::styled(kind, KIND)])
        };
        let note = Line::from(Span::styled("a note", muted(theme)));
        let mut lines = [to_line("  1. ", "Diaper"), to_line("  2. ", "Note"), note];
        let tones = [Some(Tone::Diaper), None];
        paint_kinds(&mut lines, theme, |line| tones[find_row(line).unwrap_or(1)]);
        assert_eq!(lines[0].spans[1].style, theme.style(Tone::Diaper));
        assert_eq!(lines[1].spans[1].style, theme.style(Tone::Accent));
        assert_eq!(lines[2].spans[0].style, muted(theme));
    }

    #[test]
    fn the_highlight_lies_over_the_colour_of_a_kind() {
        let light = Theme::from_background(Some(Color::Rgb(255, 255, 255)), false);
        for theme in [Theme::dark(true), light] {
            let band = theme.style(Tone::Selected);
            let mut lines = [Line::from(Span::styled("Sleep", KIND.patch(band)))];
            paint_kinds(&mut lines, theme, |_| Some(Tone::Sleep));
            let expected = theme.style(Tone::Sleep).patch(band);
            assert_eq!(lines[0].spans[0].style, expected);
        }
    }

    #[test]
    fn a_row_is_known_by_its_number() {
        let rows = [
            ("  12. 10:32 pm", Some(11)),
            ("    pee. big", None),
            ("Sun 27 Sep", None),
        ];
        for (text, row) in rows {
            assert_eq!(find_row(&Line::raw(text)), row, "{text}");
        }
    }

    #[test]
    fn the_cursor_hides_no_letter_and_stays_in_its_line() {
        let theme = Theme::dark(false);
        let line = Line::from(vec![
            Span::raw("Foods /"),
            Span::raw("りん"),
            Span::raw("   3 of 12"),
        ]);
        let shown = |column, width| insert_cursor(&line, column, width, theme).to_string();
        assert_eq!(shown(11, 40), "Foods /りん\u{258c}  3 of 12");
        assert_eq!(shown(9, 40), "Foods /り\u{258c}ん   3 of 12");
        assert_eq!(shown(9, 20), "Foods /り\u{258c}ん   3 of…");
        assert_eq!(shown(60, 40), "Foods /りん   3 of 12\u{258c}");
    }
}
```

Create `src/listing/part.rs`:

```rust
//! A listing of this tool, as the part of `avandar-tui-kit` takes it.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_of_something_is_named_in_the_singular() {
        assert_eq!(singular("entries"), "entry");
        assert_eq!(singular("foods"), "food");
        assert_eq!(singular("sleep"), "sleep", "a word that is already one");
    }

    #[test]
    fn a_row_that_cannot_be_chosen_is_drawn_back_and_says_why() {
        let columns = [Column::new("what", Role::Kind)];
        let row = Row::new("a", ["Pumping".to_owned()]).refused("not this one");
        let listing = Listing::new("Entries", "entries", &columns).rows(vec![row]);
        let part = listing.to_part(Style::new(), Row::answer_to_choose);
        assert_eq!(part.rows[0].paint, Some(Paint::Role(SharedRole::Muted)));
        let refused = ListingAnswer::Refused("not this one".to_owned());
        assert_eq!(part.rows[0].answer, refused);
    }
}
```

In `src/listing/mod.rs`, replace:

```rust
    use super::*;
```

with:

```rust
    use super::*;
    use ratatui::layout::Size;
    use ratatui::text::Text;

    const HINTS: Hints = Hints {
        moving: "keys",
        searching: "letters",
        filtered: "keys of a filter",
    };
```

In `src/listing/mod.rs`, delete:

```rust
        use ratatui::text::Text;
```

In `src/listing/mod.rs`, replace:

```rust
        let lines = listing().lines(Theme::dark(false), None);
```

with:

```rust
        let lines = listing().lines(Theme::dark(false));
```

In `src/listing/mod.rs`, replace:

```rust

    /// A listing whose title, cells and note hold a picture that some
```

with:

```rust

    const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";

    /// A listing whose title, cells and note hold a picture that some
```

In `src/listing/mod.rs`, delete:

```rust
        const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
```

In `src/listing/mod.rs`, replace:

```rust
        let piped = listing.lines(Theme::dark(false), None).join("\n");
        assert_eq!(piped.matches('\u{200D}').count(), 8, "{piped:?}");
        let drawn = listing.lines(Theme::dark(false), Some(60)).join("\n");
```

with:

```rust
        let piped = listing.lines(Theme::dark(false)).join("\n");
        assert_eq!(piped.matches('\u{200D}').count(), 8, "{piped:?}");
        let browser = listing.browser(Style::new(), true, HINTS);
        let size = Size::new(60, 12);
        let drawn = Text::from(browser.to_lines(size, Theme::dark(false))).to_string();
```

In `src/listing/mod.rs`, replace:

```rust
    }

    #[test]
    fn an_empty_listing_says_so_in_its_own_words() {
```

with:

```rust
    }

    /// A script that reads a list gets each text byte for byte: a picture that
    /// is joined from several, an accent that is a character of its own, and
    /// plain text with spaces of its own. Only the spaces after a text depend
    /// on its width.
    #[test]
    fn a_pipe_is_padded_by_cells_and_keeps_every_text_byte_for_byte() {
        let accented = "Cafe\u{301}";
        let rows = [
            ["りんご", "custom", " two  spaces "],
            [accented, "custom", accented],
            [FAMILY, "custom", FAMILY],
            ["oat  milk ", "curated", "plain"],
        ];
        let listed = rows.map(|cells| Row::new(cells[0], cells.map(str::to_owned)));
        let listing = Listing::new("Foods", "foods", &COLUMNS).rows(listed.to_vec());
        let spaces_after = [(6, 3), (8, 3), (10, 3), (2, 2)];
        let lines = listing.lines(Theme::dark(false));
        assert_eq!(lines.len(), 3 + rows.len());
        for ((line, [name, kind, detail]), (first, second)) in
            lines[3..].iter().zip(rows).zip(spaces_after)
        {
            let (first, second) = (" ".repeat(first), " ".repeat(second));
            assert_eq!(*line, format!("  {name}{first}{kind}{second}{detail}"));
        }
    }

    #[test]
    fn a_kind_has_its_own_colour_in_the_order_the_rows_are_listed() {
        let theme = Theme::dark(true);
        let row = |what: &str, group: &str, tone| {
            let row = Row::new(what, ["7:00 pm", what, "text"].map(str::to_owned));
            row.group(group).tone(tone)
        };
        let listing = Listing::new("Entries", "entries", &COLUMNS).rows(vec![
            row("Bottle", "Sunday", Tone::Feeding),
            row("Sleep", "Monday", Tone::Sleep),
            row("Diaper", "Sunday", Tone::Diaper).refused("not this one"),
            row("Pump", "Sunday", Tone::Pumping),
        ]);
        let text = listing.lines(theme).join("\n");
        for (what, tone) in [
            ("Bottle", Tone::Feeding),
            ("Sleep", Tone::Sleep),
            ("Diaper", Tone::Muted),
            ("Pump", Tone::Pumping),
        ] {
            let painted = format!("{}m{what}", theme.sgr(tone));
            assert!(text.contains(&painted), "{what}: {text:?}");
        }
    }

    #[test]
    fn an_empty_listing_says_so_in_its_own_words() {
```

In `src/listing/mod.rs`, replace:

```rust
            listing.lines(Theme::dark(false), None),
```

with:

```rust
            listing.lines(Theme::dark(false)),
```

In `src/listing/mod.rs`, replace:

```rust
        let listing = listing().query(Some("badger"));
        let text = listing.lines(Theme::dark(false), None).join("\n");
```

with:

```rust
        let listing = listing().query(Some("badger"));
        let text = listing.lines(Theme::dark(false)).join("\n");
```

In `src/listing/mod.rs`, replace:

```rust
        let listing = listing().query(Some("diaper"));
        let text = listing.lines(Theme::dark(false), None).join("\n");
```

with:

```rust
        let listing = listing().query(Some("diaper"));
        let text = listing.lines(Theme::dark(false)).join("\n");
```

In `src/render/log.rs`, replace:

```rust
    use crate::domain::log;
```

with:

```rust
    use crate::domain::log;
    use crate::listing::Listing;
```

In `src/render/log.rs`, replace:

```rust
        assert!(rows[0].selectable);
```

with:

```rust
        assert_eq!(rows[0].refusal, None);
```

In `src/render/log.rs`, delete:

```rust
        use crate::listing::{layout, model};
```

In `src/render/log.rs`, replace:

```rust
        let filtered = model::filter(&rows, "");
        let widths = layout::widths(&COLUMNS, &filtered, None);
        let drawn = layout::body_lines(
            &COLUMNS,
            &model::grouped(&filtered),
            &widths,
            &str::to_owned,
            &|_| false,
        );
        let plain: Vec<String> = drawn.iter().map(layout::Line::plain).collect();
```

with:

```rust
        let listing = Listing::new("Entries", "entries", &COLUMNS).rows(rows);
        let plain = listing.lines(Theme::dark(false));
```

In `src/render/log.rs`, delete:

```rust
        assert!(!rows[0].selectable);
```

In `src/commands/edit/mod.rs`, replace:

```rust
        assert!(rows[0].selectable);
```

with:

```rust
        assert_eq!(rows[0].refusal, None);
```

In `tests/form_entries.rs`, replace:

```rust
    listing.refresh_rows(vec![Row::new("sleep/b", ["B".into()])]);
```

with:

```rust
    let rows = vec![Row::new("sleep/b", ["B".into()])];
    listing.refresh(ListingControl::create_listing(
        "Entries", COLUMNS, rows, None,
    ));
```

In `tests/interactive_options.rs`, replace:

```rust
    assert!(shown[0].selectable);
```

with:

```rust
    assert_eq!(shown[0].refusal, None);
```

Create `tests/listing_search.rs`:

```rust
//! A search in a listing: what ends it, what a number and a paste do, and how
//! one leaves. Every journey runs in the shell and as a question of a form.
//! A list that a command opens on its own is in `support/interactive_pty.py`.
use app::{
    listing::{Column, Listing, Role, Row},
    prompt::{
        self,
        flow::{FormEvent, FormModel, FormState, FormValue, View, ViewId, listing::ListingControl},
        host::{self, Input, Reply, Request},
    },
    theme::{Theme, painted_to_lines},
};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::text::Text;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

const THEME: Theme = Theme::dark(false);
const SIZE: (u16, u16) = (76, 24);
const COLUMNS: &[Column] = &[Column::new("Food", Role::Value)];

/// Three teas among nine foods, as 2, 5 and 8. The first cannot be chosen.
fn foods() -> Vec<Row> {
    let names = [
        "apple",
        "tea green",
        "bread",
        "milk",
        "tea black",
        "rice",
        "plum",
        "tea mint",
        "oats",
    ];
    let mut rows = names.map(|name| Row::new(name, [name.to_owned()]));
    rows[1] = rows[1].clone().refused("not this one");
    rows.to_vec()
}

/// How a journey ended.
#[derive(Debug, Clone, PartialEq, Eq)]
enum End {
    /// It is still open.
    Open,
    Chosen(String),
    Back,
    Home,
}

/// What was on the screen before each input and after the last one.
#[derive(Debug)]
struct Journey {
    screens: Vec<String>,
    end: End,
}

impl Journey {
    /// The last screen, which has each of these texts.
    #[track_caller]
    fn assert_shows(&self, texts: &[&str]) {
        let screen = self.screens.last().expect("a screen");
        for text in texts {
            assert!(screen.contains(text), "{text}: {screen}");
        }
    }
}

/// Keys as they are typed, or one paste.
enum Step {
    Keys(&'static str),
    Paste(&'static str),
}
use Step::{Keys, Paste};

/// `\r` is Enter and `\u{1b}` is Escape.
fn to_inputs(steps: &[Step]) -> Vec<Input> {
    let to_key = |letter| {
        Input::Key(KeyEvent::from(match letter {
            '\r' => KeyCode::Enter,
            '\u{1b}' => KeyCode::Esc,
            letter => KeyCode::Char(letter),
        }))
    };
    let to_inputs = |step: &Step| match step {
        Keys(keys) => keys.chars().map(to_key).collect(),
        Paste(text) => vec![Input::Pasted((*text).to_owned())],
    };
    steps.iter().flat_map(to_inputs).collect()
}

/// The listing in the shell, opened with the filter of a command or without. It
/// is closed when there is no input left.
fn in_the_shell(filter: Option<&'static str>, inputs: Vec<Input>) -> Journey {
    static SERIAL: Mutex<()> = Mutex::new(());
    let _serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    let channel = host::install();
    host::set_size(SIZE.0, SIZE.1);
    let (mut inputs, mut screens, mut is_open) = (inputs.into_iter(), Vec::new(), false);
    let result = std::thread::scope(|scope| {
        let listing = || Listing::new("Foods", "foods", COLUMNS).rows(foods());
        let worker = scope.spawn(move || listing().query(filter).choose(THEME));
        while !worker.is_finished() {
            let wait = Duration::from_millis(20);
            let Ok((request, reply)) = channel.requests.recv_timeout(wait) else {
                continue;
            };
            let Request::Frame(lines) = request else {
                panic!("a listing only draws and asks");
            };
            screens.push(Text::from(lines).to_string());
            // Without an answer the listing ends as if its host had gone.
            match inputs.next() {
                Some(input) => reply.send(Reply::Input(input)).unwrap(),
                None => is_open = true,
            }
        }
        worker.join().unwrap()
    });
    host::remove();
    let end = match result {
        _ if is_open => End::Open,
        Ok(chosen) => End::Chosen(chosen.expect("a row")),
        Err(error) if prompt::is_home(&error) => End::Home,
        Err(error) if prompt::is_cancelled(&error) => End::Back,
        Err(error) => panic!("{error:#}"),
    };
    Journey { screens, end }
}

/// A form that asks for one food.
struct FoodForm(Option<String>);

impl FormModel for FoodForm {
    type Output = String;

    fn route(&self) -> Vec<ViewId> {
        let (field, owner) = ("food", None);
        vec![ViewId { field, owner }]
    }

    fn create_view(&self, _: &ViewId, _: f64) -> anyhow::Result<View> {
        let listing = ListingControl::create_listing("Foods", COLUMNS, foods(), None);
        Ok(View::create_listing(listing))
    }

    fn accept(&mut self, _: &ViewId, value: FormValue, _: f64) -> anyhow::Result<()> {
        if let FormValue::Picked(food) = value {
            self.0 = Some(food);
        }
        Ok(())
    }

    fn complete(&self) -> anyhow::Result<String> {
        Ok(self.0.clone().expect("a food"))
    }
}

/// The same listing as the question of a form.
fn in_a_form(inputs: Vec<Input>) -> Journey {
    let mut form = FormState::create_form(FoodForm(None), 0.0).unwrap();
    let draw = |form: &FormState<FoodForm>| {
        Text::from(painted_to_lines(&form.render(0.0, SIZE, THEME))).to_string()
    };
    let (mut screens, mut end) = (vec![draw(&form)], End::Open);
    for input in inputs {
        assert_eq!(end, End::Open, "nobody takes {input:?}");
        end = match form.apply(input, 0.0, SIZE) {
            FormEvent::Stay => End::Open,
            FormEvent::Ready => End::Chosen(form.complete().unwrap()),
            FormEvent::Home => End::Home,
            FormEvent::Suspend | FormEvent::Cancel => End::Back,
        };
        screens.push(draw(&form));
    }
    Journey { screens, end }
}

/// The same steps on both routes.
fn journeys(steps: &[Step]) -> [Journey; 2] {
    [
        in_the_shell(None, to_inputs(steps)),
        in_a_form(to_inputs(steps)),
    ]
}

/// The rows with a food, from their number on.
fn shown_rows(screen: &str) -> Vec<&str> {
    let rows = screen.lines().filter(|line| line.contains(". "));
    rows.map(str::trim_end).collect()
}

#[test]
fn enter_that_chooses_nothing_ends_the_typing_and_keeps_the_filter() {
    for journey in journeys(&[Keys("/tea\r")]) {
        assert_eq!(journey.end, End::Open);
        let texts = ["filter: tea", "3 of 9", "not this one"];
        journey.assert_shows(&texts);
        assert!(!journey.screens.last().unwrap().contains('\u{258c}'));
    }
    for journey in journeys(&[Keys("/zzz\r")]) {
        assert_eq!(journey.end, End::Open);
        let texts = ["filter: zzz", "0 of 9", "nothing matches `zzz`"];
        journey.assert_shows(&texts);
    }
}

#[test]
fn a_digit_goes_to_the_shown_row_with_that_number_and_chooses_nothing() {
    for journey in journeys(&[Keys("/tea\r5")]) {
        assert_eq!(journey.end, End::Open);
        let rows = shown_rows(journey.screens.last().unwrap());
        assert_eq!(rows, ["  2. tea green", "› 5. tea black", "  8. tea mint"]);
    }
    for journey in journeys(&[Keys("/tea\r8391")]) {
        let rows = shown_rows(journey.screens.last().unwrap());
        assert_eq!(rows, ["  2. tea green", "  5. tea black", "› 8. tea mint"]);
    }
    for journey in journeys(&[Keys("/tea\r8\r")]) {
        assert_eq!(journey.end, End::Chosen("tea mint".to_owned()));
    }
}

#[test]
fn a_digit_is_text_while_a_search_is_typed() {
    for journey in journeys(&[Keys("/tea 5")]) {
        assert_eq!(journey.end, End::Open);
        journey.assert_shows(&["Foods /tea 5\u{258c}", "0 of 9"]);
    }
}

#[test]
fn the_first_escape_drops_a_kept_filter_and_the_second_goes_home() {
    for keys in ["/tea\r\u{1b}", "/zzz\r\u{1b}"] {
        for journey in journeys(&[Keys(keys)]) {
            assert_eq!(journey.end, End::Open);
            journey.assert_shows(&["Foods 9 ", "Esc home"]);
            assert_eq!(shown_rows(journey.screens.last().unwrap()).len(), 9);
        }
    }
    for journey in journeys(&[Keys("/zzz\r")]) {
        journey.assert_shows(&["Esc clears filter"]);
    }
    for journey in journeys(&[Keys("/tea\r\u{1b}\u{1b}")]) {
        assert_eq!(journey.end, End::Home);
    }
    for journey in journeys(&[Keys("/tea\rh")]) {
        assert_eq!(journey.end, End::Back);
    }
}

#[test]
fn escape_goes_home_while_a_search_is_typed_as_the_foot_says() {
    for journey in journeys(&[Keys("/tea\u{1b}")]) {
        let typed = &journey.screens[4];
        assert!(typed.contains("Esc home"), "{typed}");
        assert_eq!(journey.end, End::Home);
    }
}

#[test]
fn a_slash_goes_on_with_the_filter_that_was_kept() {
    for journey in journeys(&[Keys("/tea\r/ m")]) {
        journey.assert_shows(&["Foods /tea m\u{258c}", "1 of 9", "tea mint"]);
    }
    for journey in journeys(&[Keys("/tea\r/ m\r")]) {
        assert_eq!(journey.end, End::Chosen("tea mint".to_owned()));
    }
}

/// A paste brings what commands are made of: a letter that leaves, a slash that
/// searches, a line break that chooses.
#[test]
fn a_paste_is_text_in_a_search_and_nothing_anywhere_else() {
    for journey in journeys(&[Paste("q/tea\n5\r\n")]) {
        assert_eq!(journey.end, End::Open);
        assert_eq!(journey.screens[0], journey.screens[1]);
    }
    for journey in journeys(&[Keys("/zzz\r"), Paste("q/\n")]) {
        assert_eq!(journey.end, End::Open);
        let [.., before, after] = &journey.screens[..] else {
            panic!("too few screens");
        };
        assert!(before.contains("0 of 9") && after.contains("filter: zzz"));
    }
    for journey in journeys(&[Keys("/"), Paste("q/\ntea")]) {
        assert_eq!(journey.end, End::Open);
        journey.assert_shows(&["Foods /q/ tea\u{258c}", "0 of 9"]);
    }
    for journey in journeys(&[Keys("/"), Paste("tea\nmint"), Keys("\r")]) {
        assert_eq!(journey.end, End::Chosen("tea mint".to_owned()));
    }
}

#[test]
fn a_filter_of_the_command_is_not_dropped_first() {
    let journey = in_the_shell(Some("tea"), to_inputs(&[Keys("\r\u{1b}")]));
    let [opened, refused] = &journey.screens[..] else {
        panic!("one Escape is enough: {journey:?}");
    };
    assert!(opened.contains("filter: tea") && opened.contains("Esc home"));
    assert!(refused.contains("filter: tea") && refused.contains("not this one"));
    assert_eq!(journey.end, End::Home);
    // Once somebody edits it, it is theirs.
    let journey = in_the_shell(Some("tea"), to_inputs(&[Keys("/ g\r\u{1b}")]));
    journey.assert_shows(&["Foods 9 foods"]);
    assert_eq!(journey.end, End::Open);
}

#[test]
fn a_form_keeps_the_filter_and_the_row_of_a_choice() {
    let journey = in_a_form(to_inputs(&[Keys("/tea\r8\r")]));
    assert_eq!(journey.end, End::Chosen("tea mint".to_owned()));
    journey.assert_shows(&["filter: tea", "› 8. tea mint"]);
}
```

In `tests/menu_choices.rs`, delete:

```rust
/// Navigation has the same aliases in lists as in menus.
#[test]
fn listings_support_vim_and_wasd_movement_and_back() {
    use app::listing::state::{Flow, State, apply, key_for};

    for letter in ['h', 'H', 'a', 'A', 'p', 'P', 'l', 'L', 'd', 'D'] {
        let mut state = State::new(String::new());
        apply(&mut state, key_for(key(KeyCode::Char(letter))), 5, 2);
        assert_eq!(state.cursor, 0, "`{letter}` must not move the cursor");
    }
    for code in ['h', 'H', 'a', 'A']
        .map(KeyCode::Char)
        .into_iter()
        .chain([KeyCode::Left])
    {
        let mut state = State::new(String::new());
        assert_eq!(
            apply(&mut state, key_for(key(code)), 5, 2),
            Flow::Quit,
            "{code:?} leaves the list, as Escape does"
        );
    }
    for (letter, cursor) in [
        ('j', 2),
        ('J', 2),
        ('s', 2),
        ('S', 2),
        ('k', 0),
        ('K', 0),
        ('w', 0),
        ('W', 0),
    ] {
        let mut state = State::new(String::new());
        state.cursor = 1;
        assert_eq!(
            apply(&mut state, key_for(key(KeyCode::Char(letter))), 5, 2),
            Flow::Stay
        );
        assert_eq!(state.cursor, cursor, "{letter}");
    }
}

/// A list being searched is typing, so every letter is text there.
#[test]
fn navigation_letters_are_text_while_a_listing_is_being_searched() {
    use app::listing::state::{State, apply, key_for};

    let mut state = State::new(String::new());
    state.searching = true;
    for letter in "hush wasd WASD".chars() {
        apply(&mut state, key_for(key(KeyCode::Char(letter))), 5, 2);
    }
    assert_eq!(state.query, "hush wasd WASD");
}

```

In `tests/menu_choices.rs`, delete:

```rust
#[test]
fn lists_move_a_half_screen_and_jump_to_either_end() {
    use app::listing::state::{State, apply, key_for};
    let mut state = State::new(String::new());
    apply(&mut state, key_for(key(KeyCode::Char('G'))), 5, 2);
    assert_eq!(state.cursor, 4, "`G` is the last row");
    apply(&mut state, key_for(key(KeyCode::Char('u'))), 5, 2);
    assert_eq!(state.cursor, 2, "`u` is half a screen back");
    apply(&mut state, key_for(key(KeyCode::Char('g'))), 5, 2);
    assert_eq!(state.cursor, 0, "`g` is the first row");
}

```

In `tests/menu_choices.rs`, delete:

```rust
}

#[test]
fn list_numbering_preserves_row_keys_and_leaves_headings_unnumbered() {
    use app::listing::{Line, Piece};
    let mut lines = vec![
        Line::text(vec![Piece::new("Today", app::theme::Tone::Heading)]),
        Line {
            pieces: vec![Piece::new("meal", app::theme::Tone::Value)],
            row: Some(0),
        },
    ];
    app::listing::layout::number_rows(&mut lines);
    assert_eq!(lines[0].pieces[0].text, "Today");
    assert!(
        lines[1]
            .pieces
            .iter()
            .any(|piece| piece.text.contains("1."))
    );
    assert_eq!(lines[1].row, Some(0));
```

In `tests/pump_edit.rs`, replace:

```rust
    assert!(rows[0].selectable);
```

with:

```rust
    assert_eq!(rows[0].refusal, None);
```

In `tests/support/interactive_pty.py`, replace:

```python
                    terminal.expect("\x1b[4m› ")
                    terminal.send("j" * 35)
                    terminal.send("/Food 79\r\r")
```

with:

```python
                    terminal.expect("\x1b[7m› ")
                    ui(terminal, "› 36. Food 35", "j" * 35)
                    search_and_paste(terminal, "Synthetic foods", "80 foods", "› 36. Food 35")
                    terminal.send("/Food 79\r")
```

In `tests/support/interactive_pty.py`, replace:

```python

def session():
```

with:

```python

def search_and_paste(terminal, title, count, marked):
    """A paste is text in a search and nothing elsewhere. The first Escape only drops a kept search."""
    ui(terminal, marked, "\x1b[200~q/\r\n2\x1b[201~")
    ui(terminal, f"{title} /▌", "/")
    ui(terminal, f"{title} /q/ 2▌", "\x1b[200~q/\r\n2\x1b[201~")
    ui(terminal, f"{title} filter: q/ 2  0 of", "\r")
    ui(terminal, f"{title} filter: q/ 2  0 of", "\x1b[200~q/\r\n2\x1b[201~")
    ui(terminal, f"{title} {count}", "\x1b")


def session():
```

In `tests/support/interactive_pty.py`, replace:

```python
        snapshot = pathlib.Path(directory) / "snapshot.json"
```

with:

```python
        snapshot = pathlib.Path(directory) / "snapshot.json"
        pumps = [{"id": f"pump-{hours}", "start": time.time() - hours * 3600, "left_ml": 40.0, "right_ml": 35.0,
                  "total_ml": 75.0, "duration_seconds": 900.0, "notes": None} for hours in (3, 2, 1)]
```

In `tests/support/interactive_pty.py`, replace:

```python
            "growth": None, "sleep": [], "feeds": [], "diapers": [], "pumps": [], "milestones": [], "live": {}, "notes": [],
```

with:

```python
            "growth": None, "sleep": [], "feeds": [], "diapers": [], "pumps": pumps, "milestones": [], "live": {}, "notes": [],
```

In `tests/support/interactive_pty.py`, replace:

```python
            ui(terminal, "Nursing", "h")
```

with:

```python
            ui(terminal, "Nursing", "h")
            ui(terminal, "What would you like to do?", "\x1b")
            ui(terminal, "PTY Baby 3 entries", "6\r")
            search_and_paste(terminal, "PTY Baby", "3 entries", "› 1.")
```

- [ ] **Step 3: Run them**

Run: `cargo test --lib listing`

Expected: FAIL. It does not compile: `cannot find type 'Hints' in this scope`
and `no method named 'browser' found for struct 'listing::Listing<'a>'` among
the errors.

Run: `cargo test --test listing_search`

Expected: FAIL. 7 of 9 tests fail, `a_paste_is_text_in_a_search_and_nothing_anywhere_else`
and `the_first_escape_drops_a_kept_filter_and_the_second_goes_home` among them.

- [ ] **Step 4: Say what is listed, and hand it over**

Create `src/listing/row.rs`:

```rust
//! What a listing is made of.
//!
//! Every list this tool shows is the same shape: titled, column-aligned rows,
//! sometimes grouped under headings, always worth searching. A command hands
//! over [`Row`]s and never works out a column width, a colour or a scroll
//! offset for itself.

use crate::theme::Tone;

/// What a cell is for, which is what decides how it is painted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// The thing being listed: a time, a name, an id.
    Key,
    /// What kind of thing it is, painted in the row's own colour.
    Kind,
    /// The answer the reader came for.
    Value,
    /// Secondary: a hint, a unit, a note.
    Muted,
}

/// One column of a listing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Column {
    /// The heading.
    pub header: &'static str,
    /// What the cells under it are for.
    pub role: Role,
}

impl Column {
    /// A column with a heading and a role.
    #[must_use]
    pub const fn new(header: &'static str, role: Role) -> Self {
        Self { header, role }
    }
}

/// One listed record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// What the caller knows this row by, handed back when it is chosen.
    pub key: String,
    /// The heading this row sits under. Empty means none.
    pub group: String,
    /// One cell per column.
    pub cells: Vec<String>,
    /// The row's own colour, for the cell in the [`Role::Kind`] column.
    pub tone: Option<Tone>,
    /// A second line under the row: a note somebody typed.
    pub note: Option<String>,
    /// Why this row cannot be chosen, when it cannot. It is still listed, and
    /// still says why when somebody tries.
    pub refusal: Option<String>,
    /// What to show when it is chosen and the caller only wants to look.
    pub detail: Vec<(String, String)>,
}

impl Row {
    /// A row with a key and its cells, ungrouped, that can be chosen.
    #[must_use]
    pub fn new(key: impl Into<String>, cells: impl IntoIterator<Item = String>) -> Self {
        Self {
            key: key.into(),
            group: String::new(),
            cells: cells.into_iter().collect(),
            tone: None,
            note: None,
            refusal: None,
            detail: Vec::new(),
        }
    }

    /// Puts the row under a heading.
    #[must_use]
    pub fn group(mut self, heading: impl Into<String>) -> Self {
        self.group = heading.into();
        self
    }

    /// Paints the row's kind cell in its own colour.
    #[must_use]
    pub const fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Adds the second line under the row.
    #[must_use]
    pub fn note(mut self, note: Option<String>) -> Self {
        self.note = note;
        self
    }

    /// Says this row cannot be chosen, and why.
    #[must_use]
    pub fn refused(mut self, why: impl Into<String>) -> Self {
        self.refusal = Some(why.into());
        self
    }

    /// What to show about this row when it is looked at rather than acted on.
    #[must_use]
    pub fn detail(mut self, pairs: Vec<(String, String)>) -> Self {
        self.detail = pairs;
        self
    }
}
```

In `src/listing/part.rs`, replace:

```rust
//! A listing of this tool, as the part of `avandar-tui-kit` takes it.
```

with:

```rust
//! A listing of this tool, as the part of `avandar-tui-kit` takes it.

use avandar_tui_kit::widgets::{
    pick::{self, ListingAnswer, ListingColumn, ListingGroup, ListingRow, ListingWords},
    style::{Paint, Role as SharedRole, Theme as SharedTheme},
};
use ratatui::style::Style;

use super::{Column, Listing, Role, Row, paint::KIND};
use crate::theme::{Theme, Tone};

impl Listing<'_> {
    /// The rows with their headings and looks. `today` is the look of today's
    /// heading, and `answer` says what Enter does on a row.
    pub(crate) fn to_part(
        &self,
        today: Style,
        answer: impl Fn(&Row) -> ListingAnswer,
    ) -> pick::Listing<String> {
        let columns = self.columns.iter().map(to_column).collect();
        let rows = self.rows.iter().map(|row| {
            let mut part = ListingRow::new(row.key.clone(), row.cells.clone());
            part.group = (!row.group.is_empty()).then(|| self.group(&row.group, today));
            part.note.clone_from(&row.note);
            // A row nothing can be done with is drawn back rather than left
            // out: the stream is the stream.
            part.paint = row
                .refusal
                .is_some()
                .then_some(Paint::Role(SharedRole::Muted));
            part.answer = answer(row);
            part
        });
        let mut listing = pick::Listing::new(&self.title, columns, rows.collect());
        listing.query.clone_from(&self.query);
        listing.words = ListingWords::default()
            .with_one(singular(self.noun))
            .with_many(self.noun)
            .with_empty(&self.empty);
        listing
    }

    fn group(&self, heading: &str, today: Style) -> ListingGroup {
        let paint = if (self.today)(heading) {
            Paint::Style(today)
        } else {
            Paint::Role(SharedRole::Heading)
        };
        ListingGroup {
            label: heading.to_owned(),
            paint,
        }
    }
}

fn to_column(column: &Column) -> ListingColumn {
    let paint = match column.role {
        // The colour of a kind is its row's, which no column can say.
        Role::Kind => Paint::Style(KIND),
        Role::Value => Paint::Role(SharedRole::Value),
        // The same grey, and not the same thing: a key is what the reader
        // scans down (a time, a name) and reads as structure, while muted is
        // text they may skip.
        Role::Key | Role::Muted => Paint::Role(SharedRole::Muted),
    };
    ListingColumn {
        header: column.header.to_owned(),
        paint,
    }
}

impl Row {
    /// What Enter does for somebody who picks a row.
    pub(crate) fn answer_to_choose(&self) -> ListingAnswer {
        let refusal = self.refusal.clone();
        refusal.map_or(ListingAnswer::Chosen, ListingAnswer::Refused)
    }

    /// What Enter does for somebody who only looks: a row with nothing more to
    /// say does nothing.
    pub(crate) const fn answer_to_look(&self) -> ListingAnswer {
        if self.detail.is_empty() {
            ListingAnswer::Nothing
        } else {
            ListingAnswer::Chosen
        }
    }
}

/// The theme a listing is drawn with. What it warns of is this tool's
/// `Attention`: nobody did anything wrong.
pub const fn shared_theme(theme: Theme) -> SharedTheme {
    let attention = theme.style(Tone::Attention);
    theme.shared().with_role(SharedRole::Warning, attention)
}

/// One of whatever the plural names.
///
/// "1 entries" is the kind of thing a person reads twice, and English is
/// regular enough here to be worth the dozen lines: a listing only ever names
/// what it holds.
fn singular(plural: &str) -> String {
    if let Some(stem) = plural.strip_suffix("ies") {
        return format!("{stem}y");
    }
    plural.strip_suffix('s').unwrap_or(plural).to_owned()
}
```

In `src/listing/paint.rs`, replace:

```rust
//! search.
```

with:

```rust
//! search.

use avandar_tui_kit::widgets::style::{cell_width, truncate_line};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span, StyledGrapheme};

use crate::theme::{Theme, Tone};

/// Marks the cells of a [`Role::Kind`](super::Role::Kind) column until
/// [`paint_kinds`] gives them their colour. No role hides its text.
pub const KIND: Style = Style::new().add_modifier(Modifier::HIDDEN);

/// The cursor of a search.
const CURSOR: &str = "\u{258c}";

/// Gives every marked cell the colour of its row, which `find_tone` says for
/// a line. A row without one gets the accent, and the highlighted row has the
/// look of its band over it.
pub fn paint_kinds(
    lines: &mut [Line<'_>],
    theme: Theme,
    mut find_tone: impl FnMut(&Line<'_>) -> Option<Tone>,
) {
    let is_marked = |span: &Span<'_>| span.style.add_modifier.contains(Modifier::HIDDEN);
    for line in lines {
        let Some(cell) = line.spans.iter().position(is_marked) else {
            continue;
        };
        let tone = find_tone(line).unwrap_or(Tone::Accent);
        let mut band = line.spans[cell].style;
        band.add_modifier.remove(Modifier::HIDDEN);
        line.spans[cell].style = theme.style(tone).patch(band);
    }
}

/// The row whose number `line` starts with, counted from zero.
pub fn find_row(line: &Line<'_>) -> Option<usize> {
    let mut starts = line.spans.iter().filter_map(|span| {
        let (number, _) = span.content.trim_start().split_once(". ")?;
        number.parse::<usize>().ok()
    });
    starts.next()?.checked_sub(1)
}

/// `line` with the cursor at cell `column`, still no wider than `width`. It
/// takes the place of a space, and moves a letter over.
pub fn insert_cursor(line: &Line<'_>, column: usize, width: usize, theme: Theme) -> Line<'static> {
    let mut num_cells = 0;
    let mut graphemes: Vec<StyledGrapheme<'_>> = line.styled_graphemes(Style::new()).collect();
    let num_before = graphemes
        .iter()
        .take_while(|grapheme| {
            num_cells += cell_width(grapheme.symbol);
            num_cells <= column
        })
        .count();
    let cursor = StyledGrapheme::new(CURSOR, theme.style(Tone::Muted));
    match graphemes.get_mut(num_before) {
        Some(blank) if blank.symbol == " " => *blank = cursor,
        _ => graphemes.insert(num_before, cursor),
    }
    let to_span =
        |grapheme: &StyledGrapheme<'_>| Span::styled(grapheme.symbol.to_owned(), grapheme.style);
    truncate_line(&graphemes.iter().map(to_span).collect(), width)
}
```

Delete `src/listing/layout.rs`.

Delete `src/listing/model.rs`.

- [ ] **Step 5: Look through it**

In `src/listing/browser.rs`, replace:

```rust
//! foot says.
```

with:

```rust
//! foot says.

use std::collections::HashSet;

use avandar_tui_kit::widgets::{
    command::{KeyChord, Motion, MotionTable, is_press},
    pick::{self, ListingOutcome, ListingState},
};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Rect, Size};
use ratatui::text::Line;

use super::{Row, paint, part::shared_theme};
use crate::prompt::select::question_keys;
use crate::theme::{Theme, Tone};

/// The title, the row below it and the column headings, and the keys.
const NUM_ROWS_AROUND: usize = 4;

/// Leaves at once, also while a search is typed.
const QUIT_KEYS: [KeyChord; 2] = [KeyChord::ctrl('c'), KeyChord::ctrl('d')];

/// What moves by half a screen, also while a search is typed.
const HALF_SCREENS: [(KeyChord, Motion); 5] = [
    (KeyChord::plain(KeyCode::PageUp), Motion::HalfPageUp(1)),
    (KeyChord::ctrl('b'), Motion::HalfPageUp(1)),
    (KeyChord::ctrl('u'), Motion::HalfPageUp(1)),
    (KeyChord::plain(KeyCode::PageDown), Motion::HalfPageDown(1)),
    (KeyChord::ctrl('f'), Motion::HalfPageDown(1)),
];

/// What the keys do, for the line at the foot.
#[derive(Debug, Clone, Copy)]
pub struct Hints {
    /// While somebody moves.
    pub moving: &'static str,
    /// While somebody types a search.
    pub searching: &'static str,
    /// While somebody moves in what their search left.
    pub filtered: &'static str,
}

/// A listing somebody is looking through.
pub struct Browser {
    state: ListingState<String>,
    /// The colour of the kind of each row.
    tones: Vec<Option<Tone>>,
    hints: Hints,
    /// The filter is somebody's own, and not the one of the command.
    is_filter_typed: bool,
}

impl Browser {
    /// Starts on the first row. `rows` are the ones `part` was made from.
    pub fn new(part: pick::Listing<String>, rows: &[Row], hints: Hints) -> Self {
        let mut browser = Self {
            state: ListingState::new(part),
            tones: rows.iter().map(|row| row.tone).collect(),
            hints,
            is_filter_typed: false,
        };
        browser.show_hint();
        browser
    }

    /// The row under the cursor, as a position in the rows.
    pub fn highlighted_row(&self) -> Option<usize> {
        self.state.highlighted_row()
    }

    /// Puts the cursor on a row that the search keeps.
    pub fn highlight_row(&mut self, row: usize) {
        self.state.highlight_row(row);
    }

    /// Whether keys are text for the search.
    pub const fn is_searching(&self) -> bool {
        self.state.is_searching()
    }

    /// The rows of `fresh`. The cursor stays on the same one, or near where it was.
    pub fn replace_rows(&mut self, fresh: Self) {
        self.tones = fresh.tones;
        self.state.replace_rows(fresh.state.listing().rows.clone());
    }

    /// Shows this at the foot until the next key.
    pub fn refuse(&mut self, reason: &str) {
        self.state.refuse(reason);
    }

    /// Ends the typing of a search, and keeps what was typed as a filter.
    pub fn end_search(&mut self) {
        if self.is_searching() {
            let _ = self.state.handle_key(&KeyEvent::from(KeyCode::Enter));
            self.show_hint();
        }
    }

    /// Drops a filter that somebody typed and kept. `false` when there is none:
    /// the filter of a command stays.
    pub fn clear_filter(&mut self) -> bool {
        let has_filter = self.has_kept_filter();
        if has_filter {
            let _ = self.state.handle_key(&KeyEvent::from(KeyCode::Esc));
            self.show_hint();
        }
        has_filter
    }

    /// Reads one key.
    ///
    /// Enter chooses what is under the cursor, also while a search is typed,
    /// and ends the typing. Escape drops a search before it leaves, and so does
    /// the left arrow while one is typed.
    pub fn handle_key(&mut self, key: &KeyEvent) -> ListingOutcome<String> {
        if is_press(key) && QUIT_KEYS.iter().any(|chord| chord.matches(key)) {
            return ListingOutcome::Cancelled;
        }
        if let Some(motion) = MotionTable::new(HALF_SCREENS).motion_for(key) {
            return self.state.apply(*motion);
        }
        let was_searching = self.is_searching();
        let outcome = match key.code {
            KeyCode::Enter if is_press(key) => {
                self.end_search();
                self.state.apply(Motion::Open)
            }
            KeyCode::Enter => ListingOutcome::Ignored,
            KeyCode::Esc if !was_searching && is_press(key) => {
                if self.clear_filter() {
                    ListingOutcome::Consumed
                } else {
                    ListingOutcome::Cancelled
                }
            }
            KeyCode::Char(digit @ '1'..='9') if !was_searching && !self.shows_number(digit) => {
                ListingOutcome::Ignored
            }
            KeyCode::Left if was_searching => {
                let escape = KeyEvent {
                    code: KeyCode::Esc,
                    ..*key
                };
                self.state.handle_key(&escape)
            }
            _ => self.state.handle_key(key),
        };
        if self.is_searching() != was_searching {
            self.is_filter_typed = true;
            self.show_hint();
        }
        // A held arrow that dropped the search does not leave the list too.
        if outcome == ListingOutcome::Cancelled && !is_press(key) {
            return ListingOutcome::Consumed;
        }
        outcome
    }

    /// Pastes into the search while it is typed.
    pub fn handle_paste(&mut self, text: &str) -> ListingOutcome<String> {
        self.state.handle_paste(text)
    }

    /// The size the listing takes of `room`: no taller than its rows.
    pub fn fit_size(&self, (width, height): (u16, u16)) -> Size {
        let num_lines = NUM_ROWS_AROUND + self.num_body_lines().max(1);
        let num_lines = u16::try_from(num_lines).unwrap_or(u16::MAX);
        Size::new(width, height.min(num_lines))
    }

    /// Remembers the size it is drawn in, which is what the scrolling goes by.
    pub fn record_size(&mut self, size: Size) {
        self.state.record_size(size);
    }

    /// Exactly `size.height` lines, with the keys in the last one.
    pub fn to_lines(&self, size: Size, theme: Theme) -> Vec<Line<'static>> {
        let mut lines = self.state.to_lines(size, &shared_theme(theme));
        paint::paint_kinds(&mut lines, theme, |line| {
            self.tones.get(paint::find_row(line)?).copied().flatten()
        });
        let area = Rect::new(0, 0, size.width, size.height);
        if let Some(cursor) = self.state.cursor_position(area) {
            let line = &mut lines[usize::from(cursor.y)];
            let (column, width) = (usize::from(cursor.x), usize::from(size.width));
            *line = paint::insert_cursor(line, column, width, theme);
        }
        lines
    }

    /// The headings, the rows and the notes that the search keeps, with a
    /// blank line between two groups.
    fn num_body_lines(&self) -> usize {
        let listing = self.state.listing();
        let rows = listing.matching_rows();
        let rows = rows.iter().map(|row| &listing.rows[*row]);
        let num_notes = rows.clone().filter(|row| row.note.is_some()).count();
        let groups: HashSet<Option<&str>> = rows
            .clone()
            .map(|row| row.group.as_ref().map(|group| group.label.as_str()))
            .collect();
        let num_headings = groups.iter().flatten().count();
        rows.len() + num_notes + num_headings + groups.len().saturating_sub(1)
    }

    fn has_kept_filter(&self) -> bool {
        self.is_filter_typed && !self.is_searching() && !self.state.query().is_empty()
    }

    /// Whether the search keeps the row with this number.
    fn shows_number(&self, digit: char) -> bool {
        let number = digit
            .to_digit(10)
            .and_then(|number| usize::try_from(number).ok());
        let shown = self.state.listing().matching_rows();
        shown.iter().any(|row| Some(row + 1) == number)
    }

    /// The hint is a setting of the part, so it changes when typing starts or
    /// ends, and when a filter goes.
    fn show_hint(&mut self) {
        let hint = if self.is_searching() {
            self.hints.searching
        } else if self.has_kept_filter() {
            self.hints.filtered
        } else {
            self.hints.moving
        };
        let letters = [
            (KeyChord::ctrl('k'), Motion::Up(1)),
            (KeyChord::ctrl('j'), Motion::Down(1)),
            (KeyChord::character('u'), Motion::HalfPageUp(1)),
            (KeyChord::character('U'), Motion::HalfPageUp(1)),
        ];
        let settings = ListingState::<String>::default_settings()
            .with_keys(question_keys().with_bindings(letters))
            .with_hint(hint);
        self.state = self.state.clone().with_settings(settings);
    }
}
```

Delete `src/listing/state.rs`.

- [ ] **Step 6: Show it on the terminal, in the shell and in a pipe**

Create `src/listing/screen.rs`:

```rust
//! The whole screen, for a listing on its own.
//!
//! In the shell and in a form a listing hands its lines to whoever has the
//! screen. A command that runs by itself has nobody, so it takes the screen
//! here, and reads a paste as one text there too.

use std::io::{Stdout, stdout};
use std::time::Duration;

use anyhow::{Context as _, Result};
use avandar_tui_kit::term::{
    guard::{TerminalGuard, TerminalSettings},
    input::InputReader,
    panic::install_panic_hook,
    screen::ScreenChoice,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::widgets::Paragraph;

use super::Browser;
use crate::prompt::host::Input;
use crate::theme::Theme;

/// How long one wait lasts before it starts again. Nothing in a list changes by
/// itself, so nothing depends on it.
const UNHURRIED: Duration = Duration::from_secs(60 * 60);

/// Holds the screen while somebody looks through a listing. Dropping it gives
/// the terminal back.
pub struct Screen {
    terminal: Terminal<CrosstermBackend<Stdout>>,
    guard: TerminalGuard,
    input: InputReader,
}

impl Screen {
    /// Takes the terminal that standard output is.
    pub fn enter() -> Result<Self> {
        install_panic_hook();
        let guard = TerminalGuard::enter(ScreenChoice::Stdout, &TerminalSettings::full_screen())
            .context("opening the list")?;
        let terminal =
            Terminal::new(CrosstermBackend::new(stdout())).context("opening the list")?;
        Ok(Self {
            terminal,
            guard,
            input: InputReader::new(),
        })
    }

    /// Draws the listing over the whole screen.
    pub fn draw(&mut self, browser: &mut Browser, theme: Theme) -> Result<()> {
        self.terminal
            .draw(|frame| {
                let area = frame.area();
                browser.record_size(area.as_size());
                let lines = browser.to_lines(area.as_size(), theme);
                frame.render_widget(Paragraph::new(lines), area);
            })
            .context("drawing the list")?;
        Ok(())
    }

    /// Waits for a key or a whole paste. `None` says to draw again, which is
    /// what a resize asks for.
    pub fn next_input(&mut self) -> Result<Option<Input>> {
        let typed = self
            .input
            .next_input(UNHURRIED)
            .context("reading a keystroke")?;
        Ok(typed.and_then(Input::from_key_or_paste))
    }

    /// Gives the terminal back, with a failure the caller can report.
    pub fn leave(&mut self) -> Result<()> {
        self.guard.restore().context("restoring the terminal")
    }
}
```

In `src/listing/mod.rs`, replace:

```rust
//!   heading while one of its rows survives.
```

with:

```rust
//!   heading while one of its rows survives. Enter ends the typing, and Escape
//!   drops what was typed before it leaves.
```

In `src/listing/mod.rs`, replace:

```rust
//! The split is the one the dashboard uses: [`model`], [`layout`] and
//! [`state`] are pure and carry the whole design, and this file owns the
//! terminal. Ported from the listing view in this author's `jpsyx` CLI.

pub mod layout;
pub mod model;
pub mod state;

use anyhow::{Context as _, Result};
use avandar_tui_kit::widgets::style::{cell_width, text_to_portable};
use crossterm::event::{Event, KeyEventKind};
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::text::{Line as TextLine, Span};
use ratatui::widgets::Paragraph;

use crate::render::format;
use crate::theme::{Theme, Tone, painted_to_lines};

pub use layout::{GUTTER, Line, MARKER, Piece};
pub use model::{Column, Role, Row};
pub use state::{Flow, Key, State};
```

with:

```rust
//! The columns, the groups, the search, the cursor and the scrolling are a part
//! of `avandar-tui-kit`. [`Row`] is what a command says, `part` hands it over,
//! `browser` adds this tool's keys, `paint` the colour of a kind, and `screen`
//! the terminal of a listing on its own.

mod browser;
mod paint;
mod part;
mod row;
mod screen;

use anyhow::Result;
use avandar_tui_kit::widgets::{
    pick::{self, ListingOutcome},
    style::{WidthLimit, cell_width, text_to_portable},
};
use ratatui::style::Style;

use crate::prompt::{
    host::{self, Input},
    is_home,
};
use crate::render::format;
use crate::theme::{Theme, Tone};

pub(crate) use browser::{Browser, Hints};
pub use row::{Column, Role, Row};
use screen::Screen;

/// What the keys do while somebody types a search.
const SEARCHING: &str = "type to filter · ^j/^k move · enter chooses · esc clears";

/// The same in the shell, where Escape goes Home.
pub(crate) const HOSTED_SEARCHING: &str =
    "type to filter · ^j/^k move · enter chooses · ← leaves filter · Esc home";
```

In `src/listing/mod.rs`, delete:

```rust
    heading: Box<dyn Fn(&str) -> String + 'a>,
```

In `src/listing/mod.rs`, delete:

```rust
            heading: Box::new(str::to_owned),
```

In `src/listing/mod.rs`, delete:

```rust
        self
    }

    /// Turns a group's key into the heading above it.
    #[must_use]
    pub fn group_heading(mut self, heading: impl Fn(&str) -> String + 'a) -> Self {
        self.heading = Box::new(heading);
```

In `src/listing/mod.rs`, replace:

```rust
    /// being browsed.
    #[must_use]
    pub fn lines(&self, theme: Theme, width: Option<usize>) -> Vec<String> {
        if self.rows.is_empty() {
            return vec![theme.muted(&self.empty)];
        }
        let (head, body) = self.frame(&self.query, false, width);
        head.iter()
            .chain(&body)
            .map(|line| line.painted(theme))
            .collect()
```

with:

```rust
    /// being browsed. Every text is as it was typed.
    #[must_use]
    pub fn lines(&self, theme: Theme) -> Vec<String> {
        let part = self.to_part(theme.style(Tone::Today), Row::answer_to_look);
        let mut lines = part.to_lines(WidthLimit::Natural, &part::shared_theme(theme));
        // A row that cannot be chosen has one look, and no kind of its own.
        let shown = shown_rows(&part).into_iter().map(|row| &self.rows[row]);
        let mut tones = shown
            .filter(|row| row.refusal.is_none())
            .map(|row| row.tone);
        paint::paint_kinds(&mut lines, theme, |_| tones.next().flatten());
        lines.iter().map(|line| theme.paint_line(line)).collect()
```

In `src/listing/mod.rs`, replace:

```rust
        let browsed = !self.rows.is_empty() && (crate::prompt::host::hosted() || browsable());
```

with:

```rust
        let browsed = !self.rows.is_empty() && (host::hosted() || browsable());
```

In `src/listing/mod.rs`, replace:

```rust
    fn open(&self, theme: Theme, choosing: bool) -> Result<Option<String>> {
```

with:

```rust
    fn open(&self, theme: Theme, is_choosing: bool) -> Result<Option<String>> {
```

In `src/listing/mod.rs`, replace:

```rust
        if crate::prompt::host::hosted() {
            return self.hosted(theme, choosing);
        }
        if !browsable() {
            crate::render::print(&self.lines(theme, None));
            return Ok(None);
        }
        let mut terminal = ratatui::init();
        let chosen = self.browse(&mut terminal, choosing, Theme::for_screen());
        ratatui::restore();
        chosen
```

with:

```rust
        if host::hosted() {
            return self.hosted(theme, is_choosing);
        }
        if !browsable() {
            crate::render::print(&self.lines(theme));
            return Ok(None);
        }
        let theme = Theme::for_screen().without_bold();
        let mut screen = Screen::enter()?;
        let chosen = self.browse(&mut screen, is_choosing, theme)?;
        screen.leave()?;
        Ok(chosen)
    }

    /// Somebody looking through the rows. `today` is the look of today's
    /// heading.
    pub(crate) fn browser(&self, today: Style, is_choosing: bool, hints: Hints) -> Browser {
        let answer = if is_choosing {
            Row::answer_to_choose
        } else {
            Row::answer_to_look
        };
        Browser::new(self.to_part(today, answer), &self.rows, hints)
```

In `src/listing/mod.rs`, replace:

```rust
    ///
    /// The same filter, the same state and the same layout: only the drawing
    /// and the keyboard come from somewhere else.
    fn hosted(&self, theme: Theme, choosing: bool) -> Result<Option<String>> {
        let mut state = State::new(self.query.clone());
        loop {
            let (width, panel) = crate::prompt::host::size();
            let number_width = self.rows.len().to_string().len() + 2;
            let (head, mut body) = self.frame(
                &state.query,
                state.searching,
                Some(usize::from(width).saturating_sub(number_width)),
            );
            layout::number_rows(&mut body);
            let filtered = model::filter(&self.rows, &state.query);
            let height = usize::from(panel).saturating_sub(head.len() + 1).max(1);
            state.cursor = state.cursor.min(filtered.len().saturating_sub(1));
            let line = body.iter().position(|line| line.row == Some(state.cursor));
            state.top = state::scrolled(state.top, line.unwrap_or(0), height, body.len());

            let verb = if state.searching {
                self.verb
            } else {
                "↑/↓ j/k w/s move · / searches · Enter opens · ← h/a back · Esc home"
            };
            let drawn = rendered(&head, &body, &state, verb, height, theme)
                .into_iter()
                .map(|line| line.replace("esc clears", "← leaves filter · Esc home"))
                .collect::<Vec<_>>();
            let key = match crate::prompt::host::frame(painted_to_lines(&drawn))? {
                crate::prompt::host::Input::Key(key) => key,
                crate::prompt::host::Input::Pasted(text) => {
                    for character in text.chars().filter(|character| !character.is_control()) {
                        let typed = crossterm::event::KeyEvent::new(
                            crossterm::event::KeyCode::Char(character),
                            crossterm::event::KeyModifiers::NONE,
                        );
                        state::apply(
                            &mut state,
                            state::key_for(typed),
                            filtered.len(),
                            height / 2,
                        );
                    }
                    continue;
                }
            };
            if key.kind != KeyEventKind::Press {
                continue;
            }
            match state::apply(&mut state, state::key_for(key), filtered.len(), height / 2) {
                Flow::Stay => {}
                Flow::Quit => return Ok(None),
                Flow::Choose => {
                    let Some(row) = filtered.get(state.cursor) else {
                        continue;
                    };
                    if choosing && !row.selectable {
                        state.trouble.clone_from(&row.refusal);
                        continue;
                    }
                    if !choosing {
                        if !row.detail.is_empty() {
                            let lines = row
                                .detail
                                .iter()
                                .map(|(label, value)| format!("{label}: {value}"))
                                .collect::<Vec<_>>();
                            crate::prompt::pager::page(&lines, theme)?;
                        }
                        continue;
                    }
                    return Ok(Some(row.key.clone()));
                }
```

with:

```rust
    fn hosted(&self, theme: Theme, is_choosing: bool) -> Result<Option<String>> {
        let hints = Hints {
            moving: "↑/↓ j/k w/s move · / searches · Enter opens · ← h/a back · Esc home",
            searching: HOSTED_SEARCHING,
            filtered: "Esc clears filter · / searches · Enter opens · ← h/a back · ↑/↓ j/k w/s move",
        };
        let today = theme.style(Tone::Today);
        let mut browser = self.browser(today, is_choosing, hints);
        loop {
            let size = browser.fit_size(host::size());
            browser.record_size(size);
            let key = match host::frame(browser.to_lines(size, theme)) {
                Ok(Input::Key(key)) => key,
                Ok(Input::Pasted(text)) => {
                    let _ = browser.handle_paste(&text);
                    continue;
                }
                // The host says that Escape means Home. Here it drops a search first.
                Err(error) if is_home(&error) && browser.clear_filter() => continue,
                Err(error) => return Err(error),
            };
            match browser.handle_key(&key) {
                ListingOutcome::Cancelled => return Ok(None),
                ListingOutcome::Chosen(key) if is_choosing => return Ok(Some(key)),
                ListingOutcome::Chosen(key) => self.page_details(&key, theme)?,
                _ => {}
```

In `src/listing/mod.rs`, replace:

```rust
    /// The head lines and the body lines for one pass.
    ///
    /// A search looks through what somebody typed, and a pipe gets it as it
    /// was typed. A screen gets the form every terminal gives the same width,
    /// and that form is what the columns are measured on.
    pub(crate) fn frame(
        &self,
        query: &str,
        searching: bool,
        width: Option<usize>,
    ) -> (Vec<Line>, Vec<Line>) {
        let found = model::filter(&self.rows, query);
        if width.is_none() {
            return self.frame_of(&found, query, searching, width);
        }
        let drawn: Vec<Row> = found.iter().map(|row| row.to_portable()).collect();
        let drawn: Vec<&Row> = drawn.iter().collect();
        let (head, body) = self.frame_of(&drawn, query, searching, width);
        (layout::to_portable(head), layout::to_portable(body))
    }

    /// The same for the rows a search left.
    fn frame_of(
        &self,
        filtered: &[&Row],
        query: &str,
        searching: bool,
        width: Option<usize>,
    ) -> (Vec<Line>, Vec<Line>) {
        let widths = layout::widths(self.columns, filtered, width);
        let status = model::status(self.noun, filtered.len(), self.rows.len(), query, searching);
        let head = vec![
            Line::text(vec![
                Piece::new(format!("{} ", self.title), Tone::Heading),
                Piece::new(status, Tone::Muted),
            ]),
            Line::text(Vec::new()),
            layout::header_line(self.columns, &widths),
        ];
        let body = if filtered.is_empty() {
            vec![Line::text(vec![Piece::new(
                format!("{GUTTER}nothing matches `{query}`"),
                Tone::Attention,
            )])]
        } else {
            layout::body_lines(
                self.columns,
                &model::grouped(filtered),
                &widths,
                &*self.heading,
                &*self.today,
            )
        };
        (head, body)
```

with:

```rust
    /// What is known about one row, over the listing until somebody goes back.
    fn page_details(&self, key: &str, theme: Theme) -> Result<()> {
        let row = self.rows.iter().find(|row| row.key == key);
        let detail = row.into_iter().flat_map(|row| &row.detail);
        let lines: Vec<String> = detail
            .map(|(label, value)| format!("{label}: {value}"))
            .collect();
        crate::prompt::pager::page(&lines, theme)
```

In `src/listing/mod.rs`, replace:

```rust
        terminal: &mut ratatui::DefaultTerminal,
        choosing: bool,
        theme: Theme,
    ) -> Result<Option<String>> {
        let mut state = State::new(self.query.clone());
        loop {
            let size = terminal.size().context("asking the terminal its size")?;
            let number_width = self.rows.len().to_string().len() + 2;
            let (head, mut body) = self.frame(
                &state.query,
                state.searching,
                Some(usize::from(size.width).saturating_sub(number_width)),
            );
            layout::number_rows(&mut body);
            let filtered = model::filter(&self.rows, &state.query);
            let height = usize::from(size.height)
                .saturating_sub(head.len() + 2)
                .max(1);
            state.cursor = state.cursor.min(filtered.len().saturating_sub(1));
            let line = body.iter().position(|line| line.row == Some(state.cursor));
            state.top = state::scrolled(state.top, line.unwrap_or(0), height, body.len());

            terminal
                .draw(|frame| draw(frame, &head, &body, &state, self.verb, theme))
                .context("drawing the list")?;

            let Event::Key(key) = crossterm::event::read().context("reading a keystroke")? else {
                continue;
            };
            // Windows reports press and release; acting on both would move two
            // rows for one keystroke.
            if key.kind != KeyEventKind::Press {
                continue;
            }
            match state::apply(&mut state, state::key_for(key), filtered.len(), height / 2) {
                Flow::Stay => {}
                Flow::Quit => return Ok(None),
                Flow::Choose => {
                    let Some(row) = filtered.get(state.cursor) else {
                        continue;
                    };
                    if choosing && !row.selectable {
                        state.trouble.clone_from(&row.refusal);
                        continue;
                    }
                    if !choosing && row.detail.is_empty() {
                        continue;
                    }
                    return Ok(Some(row.key.clone()));
                }
```

with:

```rust
        screen: &mut Screen,
        is_choosing: bool,
        theme: Theme,
    ) -> Result<Option<String>> {
        let hints = Hints {
            moving: self.verb,
            searching: SEARCHING,
            filtered: self.verb,
        };
        let today = theme.regular_style(Tone::Today);
        let mut browser = self.browser(today, is_choosing, hints);
        loop {
            screen.draw(&mut browser, theme)?;
            let key = match screen.next_input()? {
                Some(Input::Key(key)) => key,
                Some(Input::Pasted(text)) => {
                    let _ = browser.handle_paste(&text);
                    continue;
                }
                None => continue,
            };
            match browser.handle_key(&key) {
                ListingOutcome::Cancelled => return Ok(None),
                ListingOutcome::Chosen(key) => return Ok(Some(key)),
                _ => {}
```

In `src/listing/mod.rs`, replace:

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

/// The rows the filter keeps, in the order they are listed: group by group.
fn shown_rows(part: &pick::Listing<String>) -> Vec<usize> {
    let mut rows = part.matching_rows();
    let kept = rows.clone();
    rows.sort_by_cached_key(|row| {
        let group = &part.rows[*row].group;
        kept.iter()
            .position(|other| part.rows[*other].group == *group)
    });
    rows
}
```

In `src/listing/mod.rs`, delete:

```rust
}

/// Paints one frame.
fn draw(
    frame: &mut Frame,
    head: &[Line],
    body: &[Line],
    state: &State,
    verb: &'static str,
    theme: Theme,
) {
    let areas = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(u16::try_from(head.len()).unwrap_or(3)),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .split(frame.area());

    frame.render_widget(Paragraph::new(spans(head, theme)), areas[0]);

    let height = areas[1].height as usize;
    let end = (state.top + height).min(body.len());
    let window: Vec<TextLine> = body[state.top.min(body.len())..end]
        .iter()
        .map(|line| {
            if line.row == Some(state.cursor) {
                // The row under the cursor is the brightest thing on the
                // screen, as today is everywhere else in this tool.
                TextLine::from(vec![Span::styled(
                    line.plain()
                        .strip_prefix(GUTTER)
                        .map_or_else(|| line.plain(), |rest| format!("{MARKER}{rest}")),
                    theme.style(Tone::Today),
                )])
            } else {
                paint(line, theme)
            }
        })
        .collect();
    frame.render_widget(Paragraph::new(window), areas[1]);

    let foot = state.trouble.as_ref().map_or_else(
        || Span::styled(state::hint(state.searching, verb), theme.style(Tone::Muted)),
        |trouble| Span::styled(trouble.clone(), theme.style(Tone::Attention)),
    );
    frame.render_widget(Paragraph::new(TextLine::from(foot)), areas[2]);
}

/// One pass of a hosted listing, as lines of text.
///
/// The same window, the same cursor and the same foot as the browsable
/// version draws, painted rather than turned into widgets.
pub(crate) fn rendered(
    head: &[Line],
    body: &[Line],
    state: &State,
    verb: &'static str,
    height: usize,
    theme: Theme,
) -> Vec<String> {
    let mut lines: Vec<String> = head.iter().map(|line| line.painted(theme)).collect();
    let top = state.top.min(body.len());
    let end = (top + height).min(body.len());
    for line in &body[top..end] {
        lines.push(if line.row == Some(state.cursor) {
            // The row under the cursor is the brightest thing on the screen,
            // as today is everywhere else in this tool.
            theme.paint(
                Tone::Today,
                &line
                    .plain()
                    .strip_prefix(GUTTER)
                    .map_or_else(|| line.plain(), |rest| format!("{MARKER}{rest}")),
            )
        } else {
            line.painted(theme)
        });
    }
    lines.push(state.trouble.as_ref().map_or_else(
        || theme.muted(state::hint(state.searching, verb)),
        |trouble| theme.paint(Tone::Attention, trouble),
    ));
    lines
}

/// A line as ratatui spans.
fn paint(line: &Line, theme: Theme) -> TextLine<'static> {
    TextLine::from(
        line.pieces
            .iter()
            .map(|piece| Span::styled(piece.text.clone(), theme.regular_style(piece.tone)))
            .collect::<Vec<_>>(),
    )
}

/// Several lines as ratatui spans.
fn spans(lines: &[Line], theme: Theme) -> Vec<TextLine<'static>> {
    lines.iter().map(|line| paint(line, theme)).collect()
```

In `src/commands/foods.rs`, delete:

```rust
        .group_heading(str::to_owned)
```

- [ ] **Step 7: Hold it in a form**

In `src/prompt/flow/listing.rs`, replace:

```rust
//! Owned list state uses the existing filter, layout and renderer.
use super::{ControlEvent, FormValue, view::navigation};
use crate::{
    listing::{self, Column, Flow, Row, State},
    prompt::host::Input,
    theme::Theme,
};
use anyhow::{Result, anyhow, bail};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
/// A searchable picker retaining its query, scroll and semantic selection.
pub struct ListingControl {
    title: String,
    columns: &'static [Column],
    rows: Vec<Row>,
    state: State,
    missing: Option<String>,
}
```

with:

```rust
//! A listing as a question of a form.

use anyhow::{Result, anyhow, bail};
use avandar_tui_kit::widgets::pick::ListingOutcome;
use crossterm::event::KeyCode;
use ratatui::style::Style;

use super::{ControlEvent, FormValue, view::navigation};
use crate::listing::{Browser, Column, HOSTED_SEARCHING, Hints, Listing, Row};
use crate::prompt::host::Input;
use crate::theme::Theme;

/// What the keys do in a form.
const HINTS: Hints = Hints {
    moving: "↑/↓ j/k w/s move · / searches · Enter chooses · ← h/a back · Esc home",
    searching: HOSTED_SEARCHING,
    filtered: "Esc clears filter · / searches · Enter chooses · ← h/a back · ↑/↓ j/k w/s move",
};

/// What a form says when the entry somebody was on is gone.
const MISSING: &str = "That entry is no longer available. Choose another entry.";

/// A searchable picker retaining its query, scroll and semantic selection.
pub struct ListingControl {
    rows: Vec<Row>,
    browser: Browser,
    /// The entry somebody was on is gone, and they have not moved since.
    is_missing: bool,
}

```

In `src/prompt/flow/listing.rs`, replace:

```rust
        let cursor = selected
            .and_then(|token| rows.iter().position(|row| row.key == token))
            .unwrap_or_default();
        Self {
            title: title.into(),
            columns,
            rows,
            state: State {
                cursor,
                ..State::default()
            },
            missing: None,
        }
    }
    /// Refreshes rows by token; a disappeared row requires another deliberate selection.
    pub fn refresh_rows(&mut self, rows: Vec<Row>) {
        let token = self.value().ok().and_then(|value| match value {
            FormValue::Picked(token) => Some(token),
            _ => None,
        });
        self.rows = rows;
        if let Some(token) = token {
            match listing::model::filter(&self.rows, &self.state.query)
                .iter()
                .position(|row| row.key == token)
            {
                Some(cursor) => self.state.cursor = cursor,
                None => self.missing = Some(token),
            }
        }
    }
    pub(super) fn refresh(&mut self, fresh: Self) {
        self.title = fresh.title;
        self.refresh_rows(fresh.rows);
    }
    /// Reads the exact selected row identity without silently substituting its neighbor.
    pub fn value(&self) -> Result<FormValue> {
        if self.missing.is_some() {
            bail!("That entry is no longer available. Choose another entry.");
        }
        let filtered = listing::model::filter(&self.rows, &self.state.query);
        let row = filtered
            .get(self.state.cursor)
            .ok_or_else(|| anyhow!("choose an entry"))?;
        if !row.selectable {
            bail!(
                row.refusal
                    .clone()
                    .unwrap_or_else(|| "that entry cannot be selected".into())
            );
        }
        Ok(FormValue::Picked(row.key.clone()))
    }
    /// Applies the existing list motions with distinct form navigation.
    pub fn apply(&mut self, input: Input, size: (u16, u16)) -> ControlEvent {
        let key = match input {
            Input::Key(key) => key,
            Input::Pasted(text) => {
                for character in text.chars().filter(|character| !character.is_control()) {
                    self.apply(
                        Input::Key(KeyEvent::new(KeyCode::Char(character), KeyModifiers::NONE)),
                        size,
                    );
                }
                return ControlEvent::Stay;
            }
        };
        if let Some(event) = navigation(key, !self.state.searching, !self.state.searching) {
            return event;
        }
        let count = listing::model::filter(&self.rows, &self.state.query).len();
        let mapped = listing::state::key_for(key);
        if !matches!(mapped, listing::Key::Enter | listing::Key::Ignore) {
            self.missing = None;
        }
        let flow = listing::state::apply(&mut self.state, mapped, count, usize::from(size.1) / 2);
        let mut state = self.state.clone();
        self.frame(size, &mut state);
        self.state = state;
        match flow {
            Flow::Stay => ControlEvent::Stay,
            Flow::Quit => ControlEvent::Back,
            Flow::Choose => ControlEvent::Accept,
        }
    }
```

with:

```rust
        let listing = Listing::new(title, "entries", columns).rows(rows.clone());
        let mut browser = listing.browser(Style::new(), true, HINTS);
        let row = selected.and_then(|token| rows.iter().position(|row| row.key == token));
        browser.highlight_row(row.unwrap_or_default());
        Self {
            rows,
            browser,
            is_missing: false,
        }
    }

    /// Takes the rows of `fresh` by token; a disappeared row requires another
    /// deliberate selection.
    pub fn refresh(&mut self, fresh: Self) {
        let token = self.highlighted().map(|row| row.key.clone());
        self.browser.replace_rows(fresh.browser);
        self.rows = fresh.rows;
        if token.is_some() && self.highlighted().map(|row| &row.key) != token.as_ref() {
            self.miss();
        }
    }

    /// Reads the exact selected row identity without silently substituting its neighbor.
    pub fn value(&self) -> Result<FormValue> {
        if self.is_missing {
            bail!(MISSING);
        }
        let row = self
            .highlighted()
            .ok_or_else(|| anyhow!("choose an entry"))?;
        match &row.refusal {
            Some(why) => bail!(why.clone()),
            None => Ok(FormValue::Picked(row.key.clone())),
        }
    }

    /// Applies the existing list motions with distinct form navigation.
    ///
    /// Enter ends the typing of a search, whether or not the row can be chosen.
    /// Escape drops what was typed before it goes Home.
    pub fn apply(&mut self, input: Input, size: (u16, u16)) -> ControlEvent {
        self.browser.record_size(self.browser.fit_size(size));
        let outcome = match input {
            Input::Pasted(text) => self.browser.handle_paste(&text),
            Input::Key(key) => {
                let is_moving = !self.browser.is_searching();
                match navigation(key, is_moving, is_moving) {
                    Some(ControlEvent::Home) if self.browser.clear_filter() => {
                        ListingOutcome::Ignored
                    }
                    Some(event) => return event,
                    None if key.code == KeyCode::Enter => {
                        self.browser.end_search();
                        return ControlEvent::Accept;
                    }
                    None => self.browser.handle_key(&key),
                }
            }
        };
        match outcome {
            ListingOutcome::Cancelled => return ControlEvent::Back,
            ListingOutcome::Consumed => self.is_missing = false,
            // Nobody chose another row, so this one is as unchosen as it was.
            _ if self.is_missing => self.miss(),
            _ => {}
        }
        ControlEvent::Stay
    }

```

In `src/prompt/flow/listing.rs`, replace:

```rust
        let mut state = self.state.clone();
        let (head, body, height) = self.frame(size, &mut state);
        if self.missing.is_some() {
            state.trouble = Some("That entry is no longer available. Choose another entry.".into());
        }
        listing::rendered(
            &head,
            &body,
            &state,
            "↑/↓ j/k w/s move · / searches · Enter chooses · ← h/a back · Esc home",
            height,
            theme,
        )
        .into_iter()
        .map(|line| line.replace("esc clears", "← leaves filter · Esc home"))
        .collect()
    }
    fn frame(
        &self,
        size: (u16, u16),
        state: &mut State,
    ) -> (Vec<listing::Line>, Vec<listing::Line>, usize) {
        let listing =
            listing::Listing::new(&self.title, "entries", self.columns).rows(self.rows.clone());
        let width = usize::from(size.0).saturating_sub(self.rows.len().to_string().len() + 2);
        let (head, mut body) = listing.frame(&state.query, state.searching, Some(width));
        listing::layout::number_rows(&mut body);
        let height = usize::from(size.1).saturating_sub(head.len() + 1).max(1);
        let line = body
            .iter()
            .position(|line| line.row == Some(state.cursor))
            .unwrap_or(0);
        state.top = listing::state::scrolled(state.top, line, height, body.len());
        (head, body, height)
```

with:

```rust
        let lines = self.browser.to_lines(self.browser.fit_size(size), theme);
        lines.iter().map(|line| theme.paint_line(line)).collect()
    }

    fn highlighted(&self) -> Option<&Row> {
        self.rows.get(self.browser.highlighted_row()?)
    }

    fn miss(&mut self) {
        self.is_missing = true;
        self.browser.refuse(MISSING);
```

In `src/prompt/flow/view.rs`, replace:

```rust
    Listing(super::listing::ListingControl),
```

with:

```rust
    Listing(Box<super::listing::ListingControl>),
```

In `src/prompt/flow/view.rs`, replace:

```rust
    pub const fn create_listing(listing: super::listing::ListingControl) -> Self {
```

with:

```rust
    pub fn create_listing(listing: super::listing::ListingControl) -> Self {
```

In `src/prompt/flow/view.rs`, replace:

```rust
            control: Control::Listing(listing),
```

with:

```rust
            control: Control::Listing(Box::new(listing)),
```

In `src/prompt/flow/view.rs`, replace:

```rust
            (Control::Listing(listing), Control::Listing(fresh)) => listing.refresh(fresh),
```

with:

```rust
            (Control::Listing(listing), Control::Listing(fresh)) => listing.refresh(*fresh),
```

- [ ] **Step 8: Run the tests**

Run: `cargo test --lib && cargo test --test menu_choices --test form_entries --test form_viewers --test interactive_options --test listing_search --test pump_edit`

Expected: PASS.

- [ ] **Step 9: Commit**

```sh
git add src tests
git commit -m "refactor: browse every list with the toolkit"
```

### Task 4: The Escape that dropped a search

**Files:**

- Change and test: `src/tui/job.rs`
- Change: `src/tui/forms.rs`

The shell remembers every Escape, also one that was typed ahead, and ends the
command at Home. An Escape that a list used for itself must not count. The list
asks for another key after it, which no question does that went Home, so the
shell can tell.

- [ ] **Step 1: Write the failing test**

In `src/tui/job.rs`, replace:

```rust
        assert!(job.home_requested);
    }
}
```

with:

```rust
        assert!(job.home_requested);
    }
}

#[cfg(test)]
mod escapes {
    use super::*;
    use crate::commands::prepared::{CommandProgress, PreparedCommand};
    use crate::listing::{Column, Listing, Role, Row};
    use crate::prompt::flow::{FormModel, FormValue, View, ViewId, listing::ListingControl};
    use crossterm::event::{KeyCode, KeyEvent};
    use std::time::{Duration, Instant};

    const THEME: Theme = Theme::dark(false);
    const COLUMNS: &[Column] = &[Column::new("Food", Role::Value)];

    fn foods() -> Vec<Row> {
        let to_row = |food: &str| Row::new(food, [food.to_owned()]);
        ["bread", "tea"].map(to_row).to_vec()
    }

    /// A command whose list is drawn through the host.
    fn start_command() -> Job {
        let channel = host::install();
        let choose = || {
            let listing = Listing::new("Foods", "entries", COLUMNS).rows(foods());
            Outcome::Finished(settle(listing.choose(THEME).map(|_| false), THEME))
        };
        let handle = tokio::task::spawn_blocking(choose);
        let path = CommandPath(vec!["foods".into()]);
        Job::create_job("Foods".into(), path, THEME, channel, Some(handle))
    }

    /// A form with one list.
    struct FoodForm;

    impl FormModel for FoodForm {
        type Output = ();

        fn route(&self) -> Vec<ViewId> {
            let (field, owner) = ("food", None);
            vec![ViewId { field, owner }]
        }

        fn create_view(&self, _: &ViewId, _: f64) -> Result<View> {
            let listing = ListingControl::create_listing("Foods", COLUMNS, foods(), None);
            Ok(View::create_listing(listing))
        }

        fn accept(&mut self, _: &ViewId, _: FormValue, _: f64) -> Result<()> {
            Ok(())
        }

        fn complete(&self) -> Result<()> {
            Ok(())
        }
    }

    fn start_form() -> Job {
        let finish = |()| async { Ok(CommandProgress::Finished { home: false }) };
        let prepared = PreparedCommand::create_prepared(FoodForm, 0.0, finish).expect("a form");
        let path = CommandPath(vec!["foods".into()]);
        Job::resume(Forms::create_forms(path, prepared), THEME)
    }

    /// Presses the keys of each step once the screen has its text, and gives
    /// where the command ended.
    async fn land_after(mut job: Job, steps: &[(&str, &[KeyCode])]) -> Landing {
        let mut steps = steps.iter();
        let mut step = steps.next();
        let started = Instant::now();
        while !job.finished() {
            assert!(started.elapsed() < Duration::from_secs(10), "{step:?}");
            job.collect(0.0).await;
            let screen = job.visible(40);
            let shows = |text: &str| screen.iter().any(|line| line.to_string().contains(text));
            if let Some((_, codes)) = step.filter(|(text, _)| shows(text)) {
                for code in *codes {
                    job.feed(Input::Key(KeyEvent::from(*code)), 0.0);
                }
                step = steps.next();
            }
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        assert!(step.is_none(), "the command ended before {step:?}");
        job.finish().0
    }

    #[track_caller]
    fn assert_lands(start: fn() -> Job, steps: &[(&str, &[KeyCode])], landing: Landing) {
        let _serial = host::one_at_a_time();
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_time()
            .build()
            .expect("a runtime");
        let landed = runtime.block_on(async { land_after(start(), steps).await });
        assert_eq!(landed, landing);
    }

    /// What was typed and kept: a search that finds nothing.
    const SEARCH: [KeyCode; 3] = [KeyCode::Char('/'), KeyCode::Char('z'), KeyCode::Enter];

    #[test]
    fn an_escape_that_drops_a_search_does_not_lead_home_later() {
        let choose = [KeyCode::Down, KeyCode::Enter];
        let steps: [(&str, &[KeyCode]); 4] = [
            ("2 entries", &SEARCH),
            ("filter: z", &[KeyCode::Esc]),
            ("2 entries", &choose),
            ("Continue", &[KeyCode::Enter]),
        ];
        assert_lands(start_command, &steps[..3], Landing::Stay);
        assert_lands(start_form, &steps, Landing::Stay);
    }

    #[test]
    fn a_second_escape_leads_home_also_when_both_were_typed_ahead() {
        let escapes = [KeyCode::Esc, KeyCode::Esc];
        let steps: [(&str, &[KeyCode]); 2] = [("2 entries", &SEARCH), ("filter: z", &escapes)];
        for start in [start_command, start_form] {
            assert_lands(start, &steps, Landing::Home);
        }
    }
}
```

- [ ] **Step 2: Run it**

Run: `cargo test --lib tui::job::escapes`

Expected: FAIL. `an_escape_that_drops_a_search_does_not_lead_home_later` ends at
`Home` and not at `Stay`. The other test passes, and has to go on passing.

- [ ] **Step 3: Count the ones that nobody used**

In `src/tui/job.rs`, replace:

```rust
use avandar_tui_kit::tasks::InputQueue;
```

with:

```rust
use avandar_tui_kit::tasks::InputQueue;
use crossterm::event::{KeyCode, KeyEventKind};
```

In `src/tui/job.rs`, replace:

```rust
    home_requested: bool,
```

with:

```rust
    /// The Escapes that nothing here used for itself. With one of them a
    /// command ends at Home.
    num_escapes: usize,
    /// The last thing a question got was an Escape.
    has_given_escape: bool,
```

In `src/tui/job.rs`, replace:

```rust
            home_requested: false,
```

with:

```rust
            num_escapes: 0,
            has_given_escape: false,
```

In `src/tui/job.rs`, replace:

```rust
            Outcome::Continue(_) if self.home_requested && self.forms.is_none() => {
```

with:

```rust
            Outcome::Continue(_) if self.num_escapes > 0 && self.forms.is_none() => {
```

In `src/tui/job.rs`, replace:

```rust
                    self.home_requested || self.forms.as_ref().is_some_and(Forms::go_home);
```

with:

```rust
                    self.num_escapes > 0 || self.forms.as_ref().is_some_and(Forms::go_home);
```

In `src/tui/job.rs`, replace:

```rust
                forms.apply(input, now, size);
```

with:

```rust
                let is_escape = asks_for_home(&input);
                forms.apply(input, now, size);
                if is_escape && forms.phase() == Phase::Collecting {
                    self.num_escapes = self.num_escapes.saturating_sub(1);
                }
```

In `src/tui/job.rs`, replace:

```rust
                if let Some(reply) = self.reply.take() {
```

with:

```rust
                if let Some(reply) = self.reply.take() {
                    self.has_given_escape = asks_for_home(&input);
```

In `src/tui/job.rs`, replace:

```rust
                Ok((Request::Frame(lines), reply)) => {
```

with:

```rust
                Ok((Request::Frame(lines), reply)) => {
                    self.keep_going_after_escape();
```

In `src/tui/job.rs`, replace:

```rust
    /// Offers input to the command, now or when it next asks for some.
    pub fn feed(&mut self, input: Input, now: f64) {
        if matches!(&input, Input::Key(key) if key.code == crossterm::event::KeyCode::Esc && key.kind != crossterm::event::KeyEventKind::Release)
        {
            self.home_requested = true;
        }
```

with:

```rust
    /// A question that asks again after an Escape used it itself, as a listing
    /// does to drop a search. So that one no longer leads Home.
    fn keep_going_after_escape(&mut self) {
        if !std::mem::take(&mut self.has_given_escape) {
            return;
        }
        self.num_escapes = self.num_escapes.saturating_sub(1);
        if self.num_escapes == 0
            && let Some(forms) = self.forms.as_mut()
        {
            forms.cancel_home();
        }
    }

    /// Offers input to the command, now or when it next asks for some.
    pub fn feed(&mut self, input: Input, now: f64) {
        self.num_escapes += usize::from(asks_for_home(&input));
```

In `src/tui/job.rs`, replace:

```rust
            _ => (Landing::Cancelled, None),
        }
    }
}

```

with:

```rust
            _ => (Landing::Cancelled, None),
        }
    }
}

/// Whether this is the key that leads Home.
fn asks_for_home(input: &Input) -> bool {
    matches!(input, Input::Key(key) if key.code == KeyCode::Esc && key.kind != KeyEventKind::Release)
}

```

In `src/tui/job.rs`, replace:

```rust
        assert!(job.home_requested);
```

with:

```rust
        assert_eq!(job.num_escapes, 1);
```

In `src/tui/forms.rs`, replace:

```rust

    /// Consumes a ready draft once; repeated input cannot produce another execution.
```

with:

```rust

    /// Takes back that the command ends at Home: a question of its own used the
    /// Escape that said so.
    pub const fn cancel_home(&mut self) {
        self.home = false;
    }

    /// Consumes a ready draft once; repeated input cannot produce another execution.
```

- [ ] **Step 4: Run them again**

Run: `cargo test --lib tui && cargo test --test form_lifecycle --test tui_shell`

Expected: PASS.

- [ ] **Step 5: Commit**

```sh
git add src/tui
git commit -m "feat: stay in a command whose list used the Escape"
```

### Task 5: Finish

**Files:**

- Change: `docs/architecture.md`, `docs/dashboards.md`, `docs/decisions.md`,
  `docs/tui.md`

- [ ] **Step 1: Docs**

In `docs/architecture.md`, replace:

```markdown
├── listing/         every list: columns, groups, search, browsing
```

with:

```markdown
├── listing/         every list: a command's rows, the keys, the colour of a kind
```

In `docs/architecture.md`, replace:

```markdown
escape code. The summary, the pager and the numbered questions make such lines
themselves. The other prompts, the listings and the receipts still paint text, because that is what
they print when nothing hosts them, and `theme/painted.rs` turns it into lines
```

with:

```markdown
escape code. The summary, the pager, the numbered questions and the listings
make such lines themselves. The other prompts and the receipts still paint
text, because that is what they print when nothing hosts them, and `theme/painted.rs` turns it into lines
```

In `docs/architecture.md`, replace:

```markdown
| `avandar-tui-kit` (`charts`, `clap`, `document`, `tasks`, `term`, `tokio`, `widgets`) | Taking the terminal and giving it back, after a crash too, and waiting for a key or a whole paste. Running one read or check off the event loop, keeping the last good reading, and queuing what is typed ahead. Measuring, cutting and wrapping text in terminal cells. The palettes, and the look of the eleven roles every app has. Bars, sparklines, stripes, columns, line plots, the browsable table and receipt tables. The text of the pager. The table of the shell's keys, and which layer of the screen takes one. Dividing the screen, the borders of its panels, and the dashboard's tabs. The menus, and the rows of those that follow clap's commands. Pinned to one commit. |
```

with:

```markdown
| `avandar-tui-kit` (`charts`, `clap`, `document`, `tasks`, `term`, `tokio`, `widgets`) | Taking the terminal and giving it back, after a crash too, and waiting for a key or a whole paste. Running one read or check off the event loop, keeping the last good reading, and queuing what is typed ahead. Measuring, cutting and wrapping text in terminal cells. The palettes, and the look of the eleven roles every app has. Bars, sparklines, stripes, columns, line plots, the browsable table and receipt tables. The text of the pager. The table of the shell's keys, and which layer of the screen takes one. Dividing the screen, the borders of its panels, and the dashboard's tabs. The menus, and the rows of those that follow clap's commands. The numbered questions and the listings. Pinned to one commit. |
```

In `docs/architecture.md`, replace:

```markdown
| `listing/` | what is in a list, how it is laid out, what a key does |
```

with:

```markdown
| `listing/` | what a command lists, how the toolkit takes it, what a key does, the two looks that are only this tool's |
```

In `docs/architecture.md`, replace:

```markdown
nine remain reachable by navigation.
```

with:

```markdown
nine remain reachable by navigation.

A listing is a `ListingState` of `avandar-tui-kit`, which lays out the columns,
searches and scrolls. A command gives a `Listing` its rows; `listing/part.rs`
hands them over, `listing/browser.rs` adds this tool's keys and the words at the
foot, and `listing/paint.rs` the colour of a kind and the cursor of a search.
`listing/mod.rs` browses through the host or, for a command on its own, on the
screen that `listing/screen.rs` takes, and `prompt/flow/listing.rs` keeps the
same browser as a question of a form. An Escape that drops a search does not
lead Home: the hosted loop asks again, which is how `tui/job.rs` knows that the
listing used the key itself.
```

In `docs/dashboards.md`, replace:

```markdown
Ported from the listing view in this author's `jpsyx` CLI, which arrived at
this shape over a dozen commands.
```

with:

```markdown
The columns, the groups, the search and the scrolling are the listing of
`avandar-tui-kit`; what is listed, the keys and the colours are decided here.
```

In `docs/dashboards.md`, replace:

```markdown
  when                  what     detail
Sun 27 Sep
› 11:00 pm (12m ago)    Sleep    slept 2h 30m
  10:41 pm (31m ago)    Bottle   37 ml of Formula
  10:32 pm (40m ago)    Diaper   pee · big
  7:47 pm (3h 25m ago)  Diaper   mixed · little pee · medium poop (brown, loose) · rash noted
  5:21 pm               Pumping  59 ml (L 30 ml, R 30 ml)
```

with:

```markdown
      when                  what     detail
Sun 27 Sep
›  1. 11:00 pm (12m ago)    Sleep    slept 2h 30m
   2. 10:41 pm (31m ago)    Bottle   37 ml of Formula
   3. 10:32 pm (40m ago)    Diaper   pee · big
   4. 7:47 pm (3h 25m ago)  Diaper   mixed · little pee · medium poop (brown, loose) · rash noted
   5. 5:21 pm               Pumping  59 ml (L 30 ml, R 30 ml)
```

In `docs/dashboards.md`, replace:

```markdown
| `u`, `PgUp`, `PgDn`, `Ctrl-F` | move a half screen |
| `g`, `G`, `Home`, `End` | first, last |
| `/` | search: type and the list narrows |
| `Enter` | open what is under the cursor |
| `←`, `h`, `a`, `q`, `Esc`, `Ctrl-C` | leave |
```

with:

```markdown
| `u`, `PgUp`, `PgDn`, `Ctrl-F` | move a half screen, headings and notes included |
| `g`, `G`, `Home`, `End` | first, last |
| `1` to `9` | the row with that number |
| `/` | search: type and the list narrows |
| `Enter` | open what is under the cursor |
| `Esc` | drop a search, then leave |
| `←`, `h`, `a`, `q`, `Ctrl-C` | leave |
```

In `docs/dashboards.md`, replace:

```markdown
is context for the rows and not one of them. `Esc` clears the filter before it
leaves the list, so backing out of a search never costs the screen.
```

with:

```markdown
is context for the rows and not one of them. A row keeps its number while others
are filtered out, so `5` is the same row before and after.

`Enter` acts on the row under the cursor, also while a search is typed, and ends
the typing. When it opened nothing, because nothing matches or the row cannot be
chosen, the filter stays with its count beside it, and the letters move again.
`/` goes on typing it. `Esc` drops it and the next `Esc` leaves, so backing out
of a search never costs the screen. A filter that came with the command
(`--search`) is not dropped first: `Esc` leaves at once. In the shell `Esc` goes
Home while a search is typed, as in every field there, and `←` drops the search.

Pasted text is typed into a search. Anywhere else it does nothing, so a pasted
`q` leaves no list and a pasted line break opens no row.
```

In `docs/dashboards.md`, replace:

```markdown
everywhere else in this tool.
```

with:

```markdown
everywhere else in this tool. On a light background it is shaded instead, and
where there is no colour it is reversed.
```

In `docs/decisions.md`, replace:

```markdown
still gives the terminal back before its message prints. `h dash` and the lists
that run alone keep `ratatui::init`, whose panic hook stays for good, so none of
them may start while the shell is open.
```

with:

```markdown
still gives the terminal back before its message prints. Run alone, `h dash` and
`h summary` keep `ratatui::init`, whose panic hook stays for good, so neither may
start that way while the shell is open.
```

In `docs/decisions.md`, replace:

```markdown
**Revisit when.** A question needs more than one answer.
```

with:

```markdown
**Revisit when.** A question needs more than one answer.

## A listing is a part of a shared toolkit

**Decision.** Every list is a `ListingState` of `avandar-tui-kit`. `listing/`
still owns what a command hands over, the keys, the words and the colours, and
the form's picker is the same browser as the one of `h log`.

**Why.** Sharing out the width, the headings, the search and the scrolling know
nothing about a baby, and the toolkit measures them in terminal cells as this
tool did. The list on its own, the one in the shell and the one in a form each
had a loop of their own around the same state.

**Consequences.** The numbers end in the same column, the column headings stand
over their cells, and a row keeps its number while a search is on. A digit
moves to that row. Two looks are added to the lines the toolkit makes, in
`listing/paint.rs`: a kind has the colour of its row, and a search has a drawn
cursor, because the shell takes lines and no cursor.

Enter ends the typing of a search, and a filter that somebody typed is dropped
by Escape before it leaves. Pasted text is only ever text for a search. A list
on its own takes the terminal as the shell does, in `listing/screen.rs`, because
only then does the terminal say what was pasted.

**Revisit when.** A column of the toolkit's listing can take its colour from
the row.
```

In `docs/tui.md`, replace:

```markdown
even while a search editor is focused. That key is the whole
```

with:

```markdown
even while a search editor is focused. Only a search that was kept, after an
Enter that opened nothing, is dropped first. That key is the whole
```

- [ ] **Step 2: Checks**

Run:

```sh
export RUSTUP_TOOLCHAIN=1.95.0
just check
cargo test --locked
python3 tests/support/piped_output.py "$BEFORE/huckleberry-cli" target/debug/huckleberry-cli
python3 tests/support/interactive_pty.py --scenario all
grep -rnE "listing::(layout|model|state)|group_heading|\.selectable|refresh_rows|number_rows" src tests docs/*.md
```

Expected: everything passes, with 1,512 tests in all. The comparison ends in
`158 outputs compared, 0 different`, the journeys in `PTY checks passed`, and
the last command prints nothing. Fix what they report, then run all of them
again. The journeys need `CARGO_TARGET_DIR` unset, and reach no account and no
network.

- [ ] **Step 3: Commit and push**

```sh
git add docs
git commit -m "docs: say whose the listing is"
git push -u origin HEAD
rm -r "$BEFORE"
```

The app has no checks that run on a branch, so step 2 is what counts. Landing
means that `feat/toolkit` holds these commits. The app's `main` does not move
and nothing is published.
