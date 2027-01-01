# `m4-huckleberry-width` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every width in huckleberry-cli is a number of terminal cells that the
toolkit's `style` measured, and a picture made of several characters no longer
pushes a row out of its columns.

**Architecture:** Three small functions in `src/render/format.rs` (`pad`,
`pad_left`, `truncate`) change what they count, a fourth (`wrap`) replaces the
app's own wrapping, and everything else calls those or the toolkit. Text for a
screen is made portable before it is measured. Text for a pipe is never
rewritten.

**Tech Stack:** Rust edition 2024, ratatui 0.30, and `avandar-tui-kit` with
features `term` and `widgets`, from one commit.

**Repository:** `jpsyx/huckleberry-cli`, from the branch `feat/toolkit`. Every
path is relative to that repository.

**Specs:** [roadmap, M4](../specs/roadmap.md#m4-widgets-style),
[how apps depend on the toolkit](../specs/roadmap.md#how-apps-depend-on-the-toolkit),
[width](../specs/avandar-tui-widgets.md#width),
[wrapping](../specs/avandar-tui-widgets.md#wrapping),
[fitting](../specs/avandar-tui-widgets.md#fitting) and
[the adoption](../specs/avandar-tui-widgets.md#huckleberry-cli).

---

## Before you start

| Needs | Command | Expected |
| --- | --- | --- |
| `m4-style`, on the toolkit's `main` | `git clone --quiet --depth 1 https://github.com/AvandarLabs/avandar-tui-kit "$TOOLKIT" && grep -n '^widgets' "$TOOLKIT/crates/avandar-tui-kit/Cargo.toml"`, after `export TOOLKIT="$(mktemp -d)/avandar-tui-kit"` | One line that starts with `widgets = [` |
| `m4-style-corrections` (ATK-35 and ATK-37) | In `$TOOLKIT` run `cargo test --locked -p avandar-tui-widgets --lib style::` | Require `near_black_bands_meet_contrast`, `drawn_flag_owns_one_range` and `portable_rows_match_the_seeded_reference` passing on the exact revision to pin. Stop if any is absent. |
| `m3-huckleberry-term`, on `feat/toolkit` | `git fetch origin && git show origin/feat/toolkit:Cargo.toml \| grep avandar-tui-kit` | One line with a full commit and `features = ["term"]` |
| The app passes at its base | `git switch -c feat/toolkit-width origin/feat/toolkit && cargo test --locked` | 1,454 tests pass |

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `widgets::style` re-exports the functions under [Consumes](#consumes) | `$TOOLKIT/crates/avandar-tui-widgets/src/style/mod.rs` | Import from the module that holds it. A missing function is a toolkit change: stop and say so. |
| `cell_width` gives a joined family 2 cells, and `text_to_portable` turns it into its first person | `$TOOLKIT/crates/avandar-tui-widgets/src/style/width.rs`, the example of `text_to_portable` | Take what the crate does into the tests' expected text. |
| `src/prompt/text.rs` ends its reader with `draw` and `preview` | `grep -n "^fn " src/prompt/text.rs` | The edits of task 4 name the functions. Apply them to where those moved. |

## Interfaces

### Consumes

```rust
// avandar_tui_kit::widgets::style
pub fn cell_width(text: &str) -> usize;
pub fn text_to_portable(text: &str) -> Cow<'_, str>;
pub fn line_to_portable(line: &Line<'_>) -> Line<'static>;
pub fn truncate_to_width(text: &str, width: usize) -> Cow<'_, str>;
pub fn truncate_line(line: &Line<'_>, width: usize) -> Line<'static>;
pub fn allocate_column_widths(natural_widths: &[u16], available_width: u16) -> Vec<u16>;
pub fn wrap_line_with_indent(line: &Line<'_>, width: u16, indent: u16) -> Vec<Line<'static>>;
```

### Produces

```rust
// src/render/format.rs: three keep their signatures and count cells
pub fn pad(text: &str, width: usize) -> String;
pub fn pad_left(text: &str, width: usize) -> String;
pub fn truncate(text: &str, width: usize) -> String;
pub fn wrap(text: &str, width: usize, indent: usize) -> Vec<String>; // new, for screens
// src/listing/model.rs
impl Row { pub fn to_portable(&self) -> Self; }
// src/listing/layout.rs
pub fn to_portable(lines: Vec<Line>) -> Vec<Line>;
// src/tui/draw/mod.rs: `painted` keeps its signature and returns portable text
```

`tests/support/piped_output.py OLD_BINARY NEW_BINARY` compares what two builds
print into a pipe. Later slices run it too.

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `tests/support/piped_output.py` | create | The comparison of piped output between two builds, on made-up data |
| `Cargo.toml`, `Cargo.lock` | change | The feature `widgets`, and the toolkit's current commit |
| `src/render/format.rs` | change | Padding, cutting and wrapping by cells |
| `src/listing/layout.rs`, `src/listing/model.rs`, `src/listing/mod.rs` | change | Column widths, and what a screen and a pipe get |
| `src/prompt/select/`, `src/prompt/dial/`, `src/prompt/text.rs`, `src/prompt/question.rs`, `src/prompt/host.rs`, `src/prompt/flow/view.rs`, `src/tui/draw/menu.rs`, `src/tui/summary.rs`, `src/summary.rs` | change | Prompts, menus and hints |
| `src/render/output.rs`, `src/render/now.rs`, `src/render/now/`, `src/render/summary/view.rs`, `src/render/summary/comparison.rs` | change | Receipts, the Now screen and the summary |
| `src/tui/draw/mod.rs`, `src/tui/draw/now.rs`, `src/dashboard/draw/` | change | The header, the foot and the log tab |
| `tests/menu_choices.rs`, `tests/friendly_output.rs` | change | What a person sees of all this |
| `docs/architecture.md`, `docs/decisions.md` | change | The rule for screens and pipes, and why |

What this slice covers of [the inventory](../inventory/huckleberry-cli.md):
the cell-aware clipping and wrapping helpers. Three uses stay with the part
that replaces them in M5, and none of them handles text that somebody typed:

| Where | Until |
| --- | --- |
| `wrap` in `src/render/summary/view.rs`, which breaks notes between any two characters | `m5-huckleberry-data-table` |
| Axis labels in `src/render/summary/chart.rs` and `src/render/summary/comparison/` | `m5-huckleberry-plots` |
| Heading cells in `src/render/summary/columns.rs` | `m5-huckleberry-data-table` |

## Rules for this slice

- **Text for a screen is made portable first and measured second.** The other
  way round gives columns for text that nobody draws.
- **Text for a pipe is never rewritten, cut or wrapped.** `Context::screen_width`
  gives `None` there, and so does every width that comes from it. Columns are
  padded by cells there too. So the spaces between columns change where a text
  is wide or joined, and nothing else does. JSON and exports have no columns.
- **Only text that has several lines wraps**: menu rows, descriptions and pages.
  What has one line is shortened, with `…` where that happens.
- What is stored, searched, edited and handed back by a list is what was typed.
- No color changes here.
- The interactive journeys look for the build's parts in `target/debug/deps`,
  and newer versions of cargo keep those elsewhere. So run them with
  `RUSTUP_TOOLCHAIN=1.95.0` and with `CARGO_TARGET_DIR` unset. They reach no
  account and no network.

---

### Task 1: The output of a pipe is recorded

Scripts read what this tool prints into a pipe. The check runs the build from
before the change next to the build from after it, so nothing has to be stored.

**Files:**

- Create: `tests/support/piped_output.py`

- [ ] **Step 1: Write the comparison**

It makes a snapshot of fifteen days with made-up entries, some with joined
emoji, and runs every read-only command that works offline. Both builds see the
same clock, so it only compares an output that the old build prints twice the
same.

Create `tests/support/piped_output.py`:

```python
"""Compare what two builds write into a pipe, byte for byte.

usage: python3 tests/support/piped_output.py OLD_BINARY NEW_BINARY

Every screen that can be read from a snapshot runs against a made-up one, so
nothing here needs an account or a network. The screens tell the time, so a
command is compared only when the old build says the same before and after the
new one ran. The `--json` forms print the time itself and are left out.
"""
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import time

DAY = 86_400
# Past any minute and rounding boundary, so "36m ago" holds still for a while.
SETTLED = 10
METRICS = ("milk", "feeds", "sleep", "night-sleep", "longest-sleep", "wet", "dirty", "nursing", "pumped")
CURVE_COLUMNS = range(1, 32)
FAMILY = "\U0001F468\u200D\U0001F469\u200D\U0001F467"
CONFIG = 'timezone = "UTC"\nday_start = "6am"\nday_end = "8pm"\nday_mode = "discrete"\nunits = "{units}"\n'


def day_events(day, midnight):
    """One made-up day, different enough from its neighbours to give every chart a shape."""
    def at(hour, minute=0):
        return midnight + hour * 3600 + minute * 60

    note = f"Smiled \u2764\uFE0F at {FAMILY}, caf\u00E9" if day % 3 == 0 else None
    sleep = [
        {"id": f"night-{day}", "start": at(21, 10), "duration": 14_400 + 600 * (day % 5)},
        {"id": f"nap-{day}", "start": at(10, 5), "duration": 2_700 + 420 * (day % 4)},
    ]
    feeds = [
        {"kind": "bottle", "id": f"b{day}-{hour}", "start": at(hour, 7 * (day % 6)),
         "amount_ml": 60.0 + 7 * ((day + hour) % 6), "bottle_type": "Formula", "notes": note}
        for hour in (6, 11, 15, 19)
    ]
    feeds.append({"kind": "nursing", "id": f"n{day}", "start": at(13), "left_seconds": 300.0 + 30 * day,
                  "right_seconds": 420.0, "last_side": "right", "notes": None})
    feeds.append({"kind": "solids", "id": f"s{day}", "start": at(17, 30), "foods": ["Avocado", f"Soup {FAMILY}"],
                  "reaction": "loved", "notes": None})
    diapers = [
        {"id": f"d{day}-{hour}", "start": at(hour, 40), "mode": "both" if hour == 9 else "pee", "wet": True,
         "dirty": hour == 9, "pee_size": "medium", "poo_size": None, "color": None, "consistency": None,
         "rash": False, "potty": False, "notes": note if hour == 9 else None}
        for hour in (7, 9, 14, 20)[: 3 + day % 2]
    ]
    pumps = [{"id": f"p{day}", "start": at(8, 15), "left_ml": 40.0, "right_ml": 35.0 + day, "total_ml": 75.0 + day,
              "duration_seconds": 900.0, "notes": None}]
    moods = {"locations": [], "start_mood": [], "end_mood": [], "notes": note}
    return [{**one, **moods} for one in sleep], feeds, diapers, pumps


def snapshot(now):
    """Two weeks up to now, in the shape `export` writes."""
    fetched = now - SETTLED
    collected = {"sleep": [], "feeds": [], "diapers": [], "pumps": []}
    for day in range(14, -1, -1):
        for name, events in zip(collected, day_events(day, fetched - fetched % DAY - day * DAY)):
            collected[name] += [one for one in events if one["start"] + one.get("duration", 0) < fetched]
    for events in collected.values():
        events.sort(key=lambda one: one["start"])
    return {
        "version": 1, "fetched_at": fetched, "timezone": "UTC", "days": 15,
        "child": {"cid": "synthetic", "name": f"Wren {FAMILY}", "birthdate": time.strftime("%Y-%m-%d", time.gmtime(now - 40 * DAY)),
                  "night_start_hour": 20, "morning_cutoff_hour": 7},
        "growth": None, "milestones": [], "live": {}, "notes": [], **collected,
    }


def commands():
    yield from (["now"], ["summary"], ["summary", "--days", "14"])
    yield from (["stripes"], ["stripes", "--days", "14"], ["log"], ["log", "--search", "caf\u00E9"], ["export"])
    yield from (["trends", "--metric", metric] for metric in METRICS)
    for day in ("today", "yesterday"):
        yield from (["summary", "--curve", day, "--column", str(column)] for column in CURVE_COLUMNS)


def output(binary, options, command):
    environment = {name: value for name, value in os.environ.items() if not name.startswith("HUCKLEBERRY_")}
    finished = subprocess.run([binary, *options, *command], capture_output=True, env=environment, stdin=subprocess.DEVNULL)
    if finished.returncode != 0:
        sys.exit(f"{binary} {' '.join(command)} failed: {finished.stderr.decode()}")
    return finished.stdout


def compare(old, new, options, command):
    """The two outputs, taken while the old build's own did not move with the clock."""
    for _ in range(5):
        before, changed, after = (output(binary, options, command) for binary in (old, new, old))
        if before == after:
            return before, changed
    sys.exit(f"{' '.join(command)} is different every time, so it cannot be compared")


def main(old, new):
    compared = different = 0
    with tempfile.TemporaryDirectory(prefix="h-piped-") as directory:
        saved = pathlib.Path(directory) / "snapshot.json"
        config = pathlib.Path(directory) / "config.toml"
        saved.write_text(json.dumps(snapshot(time.time())))
        for units in ("ml", "oz"):
            config.write_text(CONFIG.format(units=units))
            for command in commands():
                before, after = compare(old, new, ["--config", str(config), "--offline", str(saved)], command)
                compared += 1
                if before != after:
                    different += 1
                    print(f"DIFFERENT ({units}): {' '.join(command)}")
                    for name, text in (("old", before), ("new", after)):
                        print(f"--- {name}\n{text.decode()}")
    print(f"{compared} outputs compared, {different} different")
    return 1 if different else 0


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    sys.exit(main(*sys.argv[1:]))
```

- [ ] **Step 2: Keep the build from before the change, and compare it with itself**

Run:

```sh
cargo build
mkdir -p "$TOOLKIT/../before"
cp target/debug/huckleberry-cli "$TOOLKIT/../before/huckleberry-cli"
python3 tests/support/piped_output.py "$TOOLKIT/../before/huckleberry-cli" target/debug/huckleberry-cli
```

Expected: PASS, `158 outputs compared, 0 different`. `$TOOLKIT` is in a
temporary directory outside this repository, and so is the copy.

- [ ] **Step 3: Commit**

```sh
git add tests/support/piped_output.py
git commit -m "test: compare what two builds print into a pipe"
```

### Task 2: Padding and cutting count cells

**Files:**

- Change: `Cargo.toml`, `Cargo.lock`, `src/render/format.rs`

- [ ] **Step 1: Turn on `widgets` and move the pin**

Run:

```sh
perl -pi -e 's/features = \["term"\]/features = ["term", "widgets"]/ if /^avandar-tui-kit = /' Cargo.toml
TOOLKIT_REV="$(git ls-remote https://github.com/AvandarLabs/avandar-tui-kit refs/heads/main | cut -f1)"
TOOLKIT_REV="$TOOLKIT_REV" perl -pi -e 's/(avandar-tui-kit", rev = ")[0-9a-f]{40}/$1$ENV{TOOLKIT_REV}/' Cargo.toml
cargo check
git diff --stat
```

Expected: `Cargo.toml` and `Cargo.lock` changed, and `git diff Cargo.lock` adds
`avandar-tui-widgets` with what it needs and moves no package that is not the
toolkit's.

- [ ] **Step 2: Write the failing tests**

In `src/render/format.rs`, replace:

```rust
    #[test]
    fn padding_counts_characters_and_not_bytes() {
```

with:

```rust
    #[test]
    fn padding_counts_terminal_cells_and_not_characters() {
        assert_eq!(pad("りんご", 8), "りんご  ", "each of these is two cells");
        assert_eq!(pad_left("りんご", 8), "  りんご");
        let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
        assert_eq!(
            pad(family, 4),
            format!("{family}  "),
            "five characters are one picture of two cells, and none is lost"
        );
    }

    #[test]
    fn padding_counts_characters_and_not_bytes() {
```

In `src/render/format.rs`, replace:

```rust
        assert_eq!(truncate("anything", 1), "…");
```

with:

```rust
        assert_eq!(truncate("anything", 1), "…");
        assert_eq!(
            truncate("りんごジュース", 8),
            "りんご…",
            "seven cells and the mark"
        );
```

- [ ] **Step 3: Run them**

Run: `cargo test --lib render::format`

Expected: FAIL, 2 of 19:
`padding_counts_terminal_cells_and_not_characters` and
`truncation_says_that_it_truncated`.

- [ ] **Step 4: Count cells**

In `src/render/format.rs`, replace:

```rust

use jiff::civil::Date;
```

with:

```rust

use avandar_tui_kit::widgets::style::{cell_width, truncate_to_width};
use jiff::civil::Date;
```

In `src/render/format.rs`, replace:

```rust
/// Pads text to a width, counting characters rather than bytes so an accented
/// name or a block character does not throw a column out.
#[must_use]
pub fn pad(text: &str, width: usize) -> String {
    let length = text.chars().count();
    if length >= width {
        return text.to_owned();
    }
    format!("{text}{}", " ".repeat(width - length))
```

with:

```rust
/// Pads text to a number of terminal cells, so an accented name, a wide
/// character or a block does not throw a column out. The text is what was
/// given, whole, because these lines go into pipes as well.
#[must_use]
pub fn pad(text: &str, width: usize) -> String {
    format!("{text}{}", missing_cells(text, width))
```

In `src/render/format.rs`, replace:

```rust
    let length = text.chars().count();
    if length >= width {
        return text.to_owned();
    }
    format!("{}{text}", " ".repeat(width - length))
}

/// Cuts text to a width, with an ellipsis when it had to.
#[must_use]
pub fn truncate(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return text.to_owned();
    }
    if width <= 1 {
        return "…".to_owned();
    }
    let kept: String = text.chars().take(width - 1).collect();
    format!("{kept}…")
```

with:

```rust
    format!("{}{text}", missing_cells(text, width))
}

fn missing_cells(text: &str, width: usize) -> String {
    " ".repeat(width.saturating_sub(cell_width(text)))
}

/// Cuts text to a number of terminal cells, with an ellipsis when it had to.
/// Text that fits is what was given.
#[must_use]
pub fn truncate(text: &str, width: usize) -> String {
    if cell_width(text) <= width {
        return text.to_owned();
    }
    truncate_to_width(text, width).into_owned()
```

- [ ] **Step 5: Run them again**

Run: `cargo test --lib render::format`

Expected: PASS, 19 tests.

- [ ] **Step 6: Commit**

```sh
git add Cargo.toml Cargo.lock src/render/format.rs
git commit -m "fix: pad and cut text by terminal cells"
```

### Task 3: Lists line up whatever the rows hold

`shorten` and the app's own sharing of the width go away.
`allocate_column_widths` shares it the same way: the narrowest column first, the
rest for the wide ones.

The second new test spells out what a pipe gets, for rows with a wide name, an
accent that is a character of its own, a joined picture, and texts with spaces
of their own. The spaces after a text change where it is wide or joined. No text
changes.

**Files:**

- Change: `src/listing/layout.rs`, `src/listing/model.rs`,
  `src/listing/mod.rs`

- [ ] **Step 1: Write the failing tests**

In `src/listing/layout.rs`, replace:

```rust
    use crate::listing::model::{Role, filter, grouped};
```

with:

```rust
    use crate::listing::model::{Role, filter, grouped};
    use avandar_tui_kit::widgets::style::cell_width;
```

In `src/listing/layout.rs`, replace:

```rust
    }

    #[test]
    fn a_layout_that_fits_is_left_alone() {
```

with:

```rust
    }

    /// Five characters, one picture, two cells.
    const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";

    fn wide_rows() -> Vec<Row> {
        vec![
            Row::new("a", ["りんご", "custom", "red"].map(str::to_owned)),
            Row::new("b", [FAMILY, "custom", FAMILY].map(str::to_owned)),
            Row::new("c", ["Avocado", "curated", "green"].map(str::to_owned)),
        ]
    }

    /// Which cell a word starts in.
    fn cells_before(line: &Line, word: &str) -> usize {
        let text = line.plain();
        cell_width(&text[..text.find(word).expect("the word is there")])
    }

    #[test]
    fn columns_line_up_in_terminal_cells_whatever_the_rows_are_written_in() {
        for width in [None, Some(60)] {
            let lines = lines_of(&wide_rows(), width);
            let starts: Vec<usize> = lines
                .iter()
                .zip(["custom", "custom", "curated"])
                .map(|(line, word)| cells_before(line, word))
                .collect();
            assert_eq!(starts, [11, 11, 11], "at {width:?}");
        }
    }

    /// A wide name, a letter with an accent of its own, a joined picture, and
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
        let listed: Vec<Row> = rows
            .iter()
            .map(|cells| Row::new(cells[0], cells.map(str::to_owned)))
            .collect();
        let spaces_after = [(6, 3), (8, 3), (10, 3), (2, 2)];
        let lines = lines_of(&listed, None);
        assert_eq!(lines.len(), rows.len());
        for ((line, [name, kind, detail]), (first, second)) in
            lines.iter().zip(rows).zip(spaces_after)
        {
            let (first, second) = (" ".repeat(first), " ".repeat(second));
            assert_eq!(
                line.plain(),
                format!("  {name}{first}{kind}{second}{detail}")
            );
        }
    }

    #[test]
    fn a_layout_that_fits_is_left_alone() {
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

    /// A listing whose title, cells and note hold a picture that some
    /// terminals draw as three people and others as one.
    fn listing_with_a_family() -> Listing<'static> {
        const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
        Listing::new(FAMILY, "entries", &COLUMNS).rows(vec![
            Row::new("a", ["10:32 pm", FAMILY, FAMILY].map(str::to_owned))
                .note(Some(FAMILY.to_owned())),
        ])
    }

    #[test]
    fn a_pipe_gets_what_was_typed_and_a_screen_gets_its_plain_form() {
        let listing = listing_with_a_family().query(Some("\u{1F467}"));
        let piped = listing.lines(Theme::dark(false), None).join("\n");
        assert_eq!(piped.matches('\u{200D}').count(), 8, "{piped:?}");
        let drawn = listing.lines(Theme::dark(false), Some(60)).join("\n");
        assert_eq!(drawn.matches('\u{1F468}').count(), 4, "{drawn:?}");
        assert!(!drawn.contains('\u{200D}'), "{drawn:?}");
        assert!(
            drawn.contains("1 of 1"),
            "and a search still finds the third person: {drawn:?}"
        );
    }

    #[test]
    fn an_empty_listing_says_so_in_its_own_words() {
```

- [ ] **Step 2: Run them**

Run: `cargo test --lib listing`

Expected: FAIL, 3 of 40:
`columns_line_up_in_terminal_cells_whatever_the_rows_are_written_in` starts its
second column at `[14, 8, 11]`,
`a_pipe_is_padded_by_cells_and_keeps_every_text_byte_for_byte`, and
`a_pipe_gets_what_was_typed_and_a_screen_gets_its_plain_form`.

- [ ] **Step 3: Measure cells in the layout**

In `src/listing/layout.rs`, replace:

```rust

use crate::theme::{Theme, Tone};
```

with:

```rust

use avandar_tui_kit::widgets::style::{allocate_column_widths, cell_width, text_to_portable};

use crate::render::format;
use crate::theme::{Theme, Tone};
```

In `src/listing/layout.rs`, delete:

```rust
/// Shortens text to `max` characters, marking the cut.
///
/// Counts characters rather than bytes, so a cut never lands inside one.
fn shorten(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut shortened: String = text.chars().take(max.saturating_sub(1)).collect();
    shortened.push('…');
    shortened
}

```

In `src/listing/layout.rs`, replace:

```rust
                .map(|cell| cell.chars().count())
                .chain(std::iter::once(column.header.chars().count()))
```

with:

```rust
                .map(|cell| cell_width(cell))
                .chain(std::iter::once(cell_width(column.header)))
```

In `src/listing/layout.rs`, replace:

```rust
    let count = columns.len();
    if count == 0 {
        return natural;
    }
    let budget = width.saturating_sub(GUTTER.chars().count() + GAP.chars().count() * (count - 1));
```

with:

```rust
    let gaps = cell_width(GAP) * columns.len().saturating_sub(1);
    let budget = width.saturating_sub(cell_width(GUTTER) + gaps);
```

In `src/listing/layout.rs`, replace:

```rust

    let mut order: Vec<usize> = (0..count).collect();
    order.sort_by_key(|&column| natural[column]);
    let mut allowed = vec![0; count];
    let mut left = budget;
    for (given, &column) in order.iter().enumerate() {
        let share = left / (count - given);
        allowed[column] = natural[column].min(share).max(1);
        left = left.saturating_sub(allowed[column]);
    }
    allowed
```

with:

```rust
    let natural: Vec<u16> = natural.into_iter().map(to_cells).collect();
    allocate_column_widths(&natural, to_cells(budget))
        .into_iter()
        .map(usize::from)
        .collect()
}

/// A width as the toolkit counts it. No terminal is wider than this holds.
fn to_cells(width: usize) -> u16 {
    u16::try_from(width).unwrap_or(u16::MAX)
```

In `src/listing/layout.rs`, replace:

```rust
        let cell = shorten(cell, widths[index]);
```

with:

```rust
        let cell = format::truncate(cell, widths[index]);
```

In `src/listing/layout.rs`, replace:

```rust
            format!("{cell:<width$}", width = widths[index])
```

with:

```rust
            format::pad(&cell, widths[index])
```

In `src/listing/layout.rs`, replace:

```rust
            format!("{:<width$}", column.header, width = widths[index])
```

with:

```rust
            format::pad(column.header, widths[index])
```

In `src/listing/layout.rs`, replace:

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
    lines
}

/// The lines in the form every terminal gives the same width.
#[must_use]
pub fn to_portable(mut lines: Vec<Line>) -> Vec<Line> {
    for piece in lines.iter_mut().flat_map(|line| &mut line.pieces) {
        piece.text = text_to_portable(&piece.text).into_owned();
    }
```

- [ ] **Step 4: Give a screen the portable form**

In `src/listing/model.rs`, replace:

```rust
//! the movement rules are tested without a terminal.
```

with:

```rust
//! the movement rules are tested without a terminal.

use avandar_tui_kit::widgets::style::text_to_portable;
```

In `src/listing/model.rs`, replace:

```rust
        self.detail = pairs;
        self
    }
```

with:

```rust
        self.detail = pairs;
        self
    }

    /// The row with its cells in the form every terminal gives the same
    /// width.
    #[must_use]
    pub fn to_portable(&self) -> Self {
        let mut row = self.clone();
        for cell in &mut row.cells {
            *cell = text_to_portable(cell).into_owned();
        }
        row
    }
```

In `src/listing/mod.rs`, replace:

```rust
use anyhow::{Context as _, Result};
```

with:

```rust
use anyhow::{Context as _, Result};
use avandar_tui_kit::widgets::style::{cell_width, text_to_portable};
```

In `src/listing/mod.rs`, replace:

```rust
use crate::dashboard::draw::tone;
```

with:

```rust
use crate::dashboard::draw::tone;
use crate::render::format;
```

In `src/listing/mod.rs`, replace:

```rust
            .map(|(label, _)| label.chars().count())
```

with:

```rust
            .map(|(label, _)| cell_width(label))
```

In `src/listing/mod.rs`, replace:

```rust
                        theme.accent(&format!("{label:<width$}")),
                        theme.value(value)
```

with:

```rust
                        theme.accent(&format::pad(label, width)),
                        theme.value(&text_to_portable(value))
```

In `src/listing/mod.rs`, replace:

```rust
    /// The head lines and the body lines for one pass.
```

with:

```rust
    /// The head lines and the body lines for one pass.
    ///
    /// A search looks through what somebody typed, and a pipe gets it as it
    /// was typed. A screen gets the form every terminal gives the same width,
    /// and that form is what the columns are measured on.
```

In `src/listing/mod.rs`, replace:

```rust
        let filtered = model::filter(&self.rows, query);
        let widths = layout::widths(self.columns, &filtered, width);
```

with:

```rust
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
```

In `src/listing/mod.rs`, replace:

```rust
                &model::grouped(&filtered),
```

with:

```rust
                &model::grouped(filtered),
```

- [ ] **Step 5: Run them again**

Run: `cargo test --lib listing`

Expected: PASS, 40 tests.

- [ ] **Step 6: Commit**

```sh
git add src/listing
git commit -m "fix: line lists up by terminal cells"
```

### Task 4: Menus and descriptions break between words

A menu row or a description that is too long now breaks at a space. The question
above a menu and a hint have one line, and end in `…` only where they are
shortened. A text that fits stays as it is, to the last cell. `clipped` and the wrapping in `src/prompt/select/draw.rs` go away. A
value being typed shows its end, cut between characters that a person sees.

**Files:**

- Change: `tests/menu_choices.rs`, `src/prompt/text.rs`,
  `src/prompt/question.rs`, `src/prompt/host.rs`, `src/prompt/flow/view.rs`,
  `src/prompt/dial/wheel.rs`, `src/prompt/dial/draw.rs`,
  `src/prompt/select/draw.rs`, `src/prompt/select/mod.rs`,
  `src/prompt/select/terminal.rs`, `src/render/format.rs`, `src/summary.rs`,
  `src/tui/summary.rs`, `src/tui/draw/menu.rs`

- [ ] **Step 1: Write the failing tests**

In `tests/menu_choices.rs`, replace:

```rust
#[test]
fn bold_menu_highlight_follows_arrow_navigation() {
```

with:

```rust
#[test]
fn a_long_menu_row_breaks_between_words_and_a_cut_label_says_so() {
    use app::prompt::select::{MenuItem, render};
    let items = vec![MenuItem {
        label: "Banana mashed with oat milk".into(),
        detail: None,
    }];
    let lines = render(
        "Which food did they have?",
        &items,
        &Selection::new(1, 0),
        20,
        8,
        app::theme::Theme::dark(false),
    );
    assert_eq!(
        lines[..3],
        [
            "Which food did the…",
            "> 1. Banana mashed",
            "     with oat milk"
        ]
    );
}

/// One cell decides, and a wide character takes two. The menu leaves the last
/// cell of the screen free.
#[test]
fn a_menu_breaks_or_shortens_only_what_does_not_fit() {
    use app::prompt::select::{MenuItem, render};
    let items = vec![MenuItem {
        label: "Mashed りんご".into(),
        detail: None,
    }];
    let drawn = |columns: u16| {
        let theme = app::theme::Theme::dark(false);
        let lines = render(
            "Which food?",
            &items,
            &Selection::new(1, 0),
            columns,
            8,
            theme,
        );
        lines[..lines.len() - 1].to_vec()
    };
    let whole = ["Which food?", "> 1. Mashed りんご"];
    assert_eq!(drawn(60), whole);
    assert_eq!(drawn(19), whole);
    let broken = ["> 1. Mashed", "     りんご"];
    assert_eq!(drawn(18), ["Which food?", broken[0], broken[1]]);
    assert_eq!(drawn(12), ["Which food?", broken[0], broken[1]]);
    assert_eq!(drawn(11)[0], "Which foo…");
}

#[test]
fn a_description_breaks_between_words_and_only_where_it_does_not_fit() {
    use app::prompt::flow::View;
    use app::theme::{Theme, Tone};
    let view = View::create_text("Note", "", false)
        .with_description("Sleeping since りんご time".into(), Tone::Muted);
    let drawn = |columns| view.render(0.0, (columns, 12), Theme::dark(false));
    assert_eq!(drawn(26)[0], "Sleeping since りんご time");
    assert_eq!(drawn(25)[..2], ["Sleeping since りんご", "time"]);
    assert_eq!(drawn(9)[..4], ["Sleeping", "since", "りんご", "time"]);
}

#[test]
fn a_menu_row_draws_a_picture_every_terminal_gives_the_same_width() {
    use app::prompt::select::{MenuItem, render};
    let items = vec![MenuItem {
        label: "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} dinner".into(),
        detail: None,
    }];
    let lines = render(
        "Which?",
        &items,
        &Selection::new(1, 0),
        40,
        8,
        app::theme::Theme::dark(false),
    );
    assert_eq!(lines[1], "> 1. \u{1F468} dinner");
}

#[test]
fn bold_menu_highlight_follows_arrow_navigation() {
```

In `src/prompt/text.rs`, replace:

```rust
        assert!(ratatui::text::Line::raw(line).width() <= 18);
    }
}
```

with:

```rust
        assert!(ratatui::text::Line::raw(line).width() <= 18);
    }

    #[test]
    fn a_long_answer_is_cut_between_pictures_and_never_inside_one() {
        let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
        let typed = format!("sat with {}", family.repeat(3));
        assert_eq!(
            super::preview("> ", &typed, 7),
            "> \u{1F468}\u{1F468}",
            "two of the three, each as its first person"
        );
    }
}
```

In `src/prompt/dial/wheel.rs`, replace:

```rust
        assert_eq!(wheel.width(), 2);
```

with:

```rust
        assert_eq!(wheel.width(), 2);
        let wheel = Wheel::new(vec!["1".into(), "夜".into()], 0, 1, "");
        assert_eq!(wheel.width(), 2, "one character of two cells");
```

In `src/prompt/dial/draw.rs`, replace:

```rust
    }

    #[test]
    fn the_far_neighbours_are_fainter_than_the_near_ones() {
```

with:

```rust
    }

    /// A gap is counted in cells, so the rule stays under its column when
    /// what sits between two columns is not plain ASCII.
    #[test]
    fn the_marker_sits_under_its_column_whatever_the_gap_is_made_of() {
        let mut dial = Dial::new(vec![
            Wheel::new(vec!["10".into()], 0, 1, ""),
            Wheel::new(vec!["45".into()], 0, 1, " · "),
        ]);
        dial.column = 1;
        let lines = plain(&dial);
        let row = lines
            .iter()
            .find(|line| line.contains("45"))
            .expect("a row");
        let marker = lines
            .iter()
            .find(|line| line.contains('\u{2500}'))
            .expect("a marker row");
        let before = |line: &str, mark: char| line.chars().take_while(|&c| c != mark).count();
        assert_eq!(before(marker, '\u{2500}'), before(row, '4'), "{lines:?}");
    }

    #[test]
    fn the_far_neighbours_are_fainter_than_the_near_ones() {
```

- [ ] **Step 2: Run them**

Run:

```sh
cargo test --lib prompt
cargo test --test menu_choices
```

Expected: FAIL. In the library, 3 of 135:
`a_long_answer_is_cut_between_pictures_and_never_inside_one`,
`a_wheel_is_as_wide_as_its_widest_label` and
`the_marker_sits_under_its_column_whatever_the_gap_is_made_of`. In
`menu_choices`, 4 of 25:
`a_long_menu_row_breaks_between_words_and_a_cut_label_says_so`,
`a_menu_breaks_or_shortens_only_what_does_not_fit`,
`a_description_breaks_between_words_and_only_where_it_does_not_fit` and
`a_menu_row_draws_a_picture_every_terminal_gives_the_same_width`.

- [ ] **Step 3: Wrap in one place**

In `src/render/format.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::{cell_width, truncate_to_width};
use jiff::civil::Date;
```

with:

```rust
use avandar_tui_kit::widgets::style::{cell_width, truncate_to_width, wrap_line_with_indent};
use jiff::civil::Date;
use ratatui::text::{Line, Span};
```

In `src/render/format.rs`, replace:

```rust
}

#[cfg(test)]
mod volumes {
```

with:

```rust
}

/// Wraps plain text at its spaces, for a screen that is `width` cells wide.
/// Every row but the first starts with `indent` spaces.
#[must_use]
pub fn wrap(text: &str, width: usize, indent: usize) -> Vec<String> {
    let to_cells = |count: usize| u16::try_from(count).unwrap_or(u16::MAX);
    let line = Line::from(Span::raw(text));
    wrap_line_with_indent(&line, to_cells(width), to_cells(indent))
        .iter()
        .map(ToString::to_string)
        .collect()
}

#[cfg(test)]
mod volumes {
```

In `src/prompt/host.rs`, replace:

```rust
            .flat_map(|line| super::select::wrapped(line, usize::from(width), 0))
```

with:

```rust
            .flat_map(|line| crate::render::format::wrap(line, usize::from(width), 0))
```

In `src/prompt/flow/view.rs`, replace:

```rust
};
```

with:

```rust
};
use crate::render::format;
```

In `src/prompt/flow/view.rs`, replace:

```rust
                select::wrapped(description, usize::from(size.0), 0)
```

with:

```rust
                format::wrap(description, usize::from(size.0), 0)
```

- [ ] **Step 4: Menus and their hints**

In `src/prompt/select/draw.rs`, replace:

```rust
use super::{MenuItem, Selection};
use crate::theme::{Theme, Tone};

/// Clips text to terminal cells, keeping multibyte characters intact.
#[must_use]
pub fn clipped(text: &str, width: usize) -> String {
    let mut shown = String::new();
    for character in text.chars().filter(|character| !character.is_control()) {
        let candidate = format!("{shown}{character}");
        if ratatui::text::Line::raw(&candidate).width() > width {
            break;
        }
        shown.push(character);
    }
    shown
}
```

with:

```rust
use avandar_tui_kit::widgets::style::{cell_width, truncate_to_width};

use super::{MenuItem, Selection};
use crate::render::format;
use crate::theme::{Theme, Tone};
```

In `src/prompt/select/draw.rs`, replace:

```rust
    let mut lines = vec![theme.prompt(&clipped(label, width))];
```

with:

```rust
    let mut lines = vec![theme.prompt(&truncate_to_width(label, width))];
```

In `src/prompt/select/draw.rs`, replace:

```rust
    lines.push(theme.muted(&clipped(
```

with:

```rust
    lines.push(theme.muted(&truncate_to_width(
```

In `src/prompt/select/draw.rs`, delete:

```rust
    lines
}

pub fn wrapped(text: &str, width: usize, indent: usize) -> Vec<String> {
    let continuation = " ".repeat(indent.min(width.saturating_sub(1)));
    let mut lines = Vec::new();
    let mut line = String::new();
    for character in text.chars().filter(|character| !character.is_control()) {
        if ratatui::text::Line::raw(format!("{line}{character}")).width() > width {
            lines.push(std::mem::replace(&mut line, continuation.clone()));
        }
        if ratatui::text::Line::raw(format!("{line}{character}")).width() <= width {
            line.push(character);
        }
    }
    lines.push(line);
```

In `src/prompt/select/draw.rs`, replace:

```rust
            wrapped(
                &format!("{prefix}{}{detail}", item.label),
                width,
                prefix.len(),
```

with:

```rust
            format::wrap(
                &format!("{prefix}{}{detail}", item.label),
                width,
                cell_width(&prefix),
```

In `src/prompt/select/mod.rs`, delete:

```rust
pub(crate) use draw::clipped as clip;

pub(crate) use draw::wrapped;
```

In `src/prompt/select/terminal.rs`, replace:

```rust
use anyhow::{Context, Result, bail};
```

with:

```rust
use anyhow::{Context, Result, bail};
use avandar_tui_kit::widgets::style::truncate_to_width;
```

In `src/prompt/select/terminal.rs`, replace:

```rust
            *hint = theme.muted(&super::clip(
```

with:

```rust
            *hint = theme.muted(&truncate_to_width(
```

In `src/prompt/select/terminal.rs`, replace:

```rust
                        &[super::clip(
                            &format!("{label} {}", items[index].label),
                            usize::from(width).saturating_sub(1),
                        )],
```

with:

```rust
                        &[truncate_to_width(
                            &format!("{label} {}", items[index].label),
                            usize::from(width).saturating_sub(1),
                        )
                        .into_owned()],
```

In `src/tui/draw/menu.rs`, replace:

```rust

use ratatui::Frame;
```

with:

```rust

use avandar_tui_kit::widgets::style::{cell_width, truncate_to_width};
use ratatui::Frame;
```

In `src/tui/draw/menu.rs`, replace:

```rust
    let room = usize::from(width).saturating_sub(CURSOR.chars().count() + number.chars().count());
    // Two columns held back: the chevron, and a space between it and the edge.
    let label = crate::prompt::select::clip(&row.label, room.saturating_sub(2));
```

with:

```rust
    let room = usize::from(width).saturating_sub(cell_width(CURSOR) + cell_width(&number));
    // Two columns held back: the chevron, and a space between it and the edge.
    let label = truncate_to_width(&row.label, room.saturating_sub(2)).into_owned();
```

In `src/tui/draw/menu.rs`, replace:

```rust
        let used = Line::raw(&label).width();
```

with:

```rust
        let used = cell_width(&label);
```

In `src/summary.rs`, replace:

```rust
use anyhow::{Context as _, Result};
```

with:

```rust
use anyhow::{Context as _, Result};
use avandar_tui_kit::widgets::style::truncate_to_width;
```

In `src/summary.rs`, replace:

```rust
            *hint = theme.muted(&crate::prompt::select::clip(
```

with:

```rust
            *hint = theme.muted(&truncate_to_width(
```

In `src/tui/summary.rs`, replace:

```rust
//! The permanent Summary panel, using the standalone view and the shell's reading.
```

with:

```rust
//! The permanent Summary panel, using the standalone view and the shell's reading.

use avandar_tui_kit::widgets::style::truncate_to_width;
```

In `src/tui/summary.rs`, replace:

```rust
            *hints = theme.muted(&crate::prompt::select::clip(
```

with:

```rust
            *hints = theme.muted(&truncate_to_width(
```

- [ ] **Step 5: Typed answers, choices and dials**

In `src/prompt/text.rs`, replace:

```rust
use anyhow::{Context, Result};
```

with:

```rust
use anyhow::{Context, Result};
use avandar_tui_kit::widgets::style::{cell_width, text_to_portable, truncate_to_width};
```

In `src/prompt/text.rs`, replace:

```rust
};
```

with:

```rust
};
use ratatui::{style::Style, text::Span};
```

In `src/prompt/text.rs`, replace:

```rust
fn preview(prefix: &str, value: &str, width: usize) -> String {
    let prefix = super::select::clip(prefix, if value.is_empty() { width } else { width / 3 });
    let available = width.saturating_sub(ratatui::text::Line::raw(&prefix).width());
    let mut tail = String::new();
    for character in value
        .chars()
        .rev()
        .filter(|character| !character.is_control())
    {
        let candidate = format!("{character}{tail}");
        if ratatui::text::Line::raw(&candidate).width() > available {
            break;
        }
        tail = candidate;
    }
    format!("{prefix}{tail}")
```

with:

```rust
/// The prompt and as much of the end of the answer as fits, cut between
/// characters a person sees and never inside one.
fn preview(prefix: &str, value: &str, width: usize) -> String {
    let room = if value.is_empty() { width } else { width / 3 };
    let prefix = truncate_to_width(prefix, room);
    let value = Span::raw(text_to_portable(value));
    let clusters: Vec<&str> = value
        .styled_graphemes(Style::new())
        .map(|cluster| cluster.symbol)
        .collect();
    let mut room = width.saturating_sub(cell_width(&prefix));
    let mut start = clusters.len();
    while start > 0 && cell_width(clusters[start - 1]) <= room {
        start -= 1;
        room -= cell_width(clusters[start]);
    }
    format!("{prefix}{}", clusters[start..].concat())
```

In `src/prompt/question.rs`, replace:

```rust
//! Questions and their pure interpretation.
```

with:

```rust
//! Questions and their pure interpretation.
use avandar_tui_kit::widgets::style::cell_width;

use crate::render::format;
```

In `src/prompt/question.rs`, replace:

```rust
        .map(|choice| choice.value.len())
```

with:

```rust
        .map(|choice| cell_width(choice.value))
```

In `src/prompt/question.rs`, replace:

```rust
                theme.accent(&format!("{value:width$}")),
```

with:

```rust
                theme.accent(&format::pad(value, width)),
```

In `src/prompt/dial/wheel.rs`, replace:

```rust
//! ounces all be the same component.
```

with:

```rust
//! ounces all be the same component.

use avandar_tui_kit::widgets::style::cell_width;
```

In `src/prompt/dial/wheel.rs`, replace:

```rust
    /// The widest label, which is how wide the column is drawn.
```

with:

```rust
    /// The widest label in terminal cells, which is how wide the column is
    /// drawn.
```

In `src/prompt/dial/wheel.rs`, replace:

```rust
            .map(|label| label.chars().count())
```

with:

```rust
            .map(|label| cell_width(label))
```

In `src/prompt/dial/draw.rs`, replace:

```rust
//! A dial as lines of text. No terminal, no clock, no idea what it counts.
```

with:

```rust
//! A dial as lines of text. No terminal, no clock, no idea what it counts.

use avandar_tui_kit::widgets::style::{cell_width, truncate_to_width};
```

In `src/prompt/dial/draw.rs`, replace:

```rust
use super::wheel::Wheel;
```

with:

```rust
use super::wheel::Wheel;
use crate::render::format;
```

In `src/prompt/dial/draw.rs`, replace:

```rust
    let fit = |text: &str| crate::prompt::select::clip(text, width);
```

with:

```rust
    let fit = |text: &str| truncate_to_width(text, width).into_owned();
```

In `src/prompt/dial/draw.rs`, replace:

```rust
        let cell = format!("{:>1$}", wheel.shown_at(offset), wheel.width());
```

with:

```rust
        let cell = format::pad_left(wheel.shown_at(offset), wheel.width());
```

In `src/prompt/dial/draw.rs`, replace:

```rust
        .map(|(index, wheel)| wheel.width() + if index > 0 { wheel.gap().len() } else { 0 })
```

with:

```rust
        .map(|(index, wheel)| {
            let gap = if index > 0 {
                cell_width(wheel.gap())
            } else {
                0
            };
            wheel.width() + gap
        })
```

In `src/prompt/dial/draw.rs`, replace:

```rust
        .map_or(0, |wheel| wheel.gap().len());
```

with:

```rust
        .map_or(0, |wheel| cell_width(wheel.gap()));
```

- [ ] **Step 6: Run them again**

Run:

```sh
cargo test --lib prompt
cargo test --test menu_choices
```

Expected: PASS, 135 and 25 tests.

- [ ] **Step 7: Commit**

```sh
git add src/prompt src/render/format.rs src/summary.rs src/tui/summary.rs src/tui/draw/menu.rs tests/menu_choices.rs
git commit -m "fix: break menus between words and mark a shortened label"
```

### Task 5: Receipts, the Now screen and the summary

Three more copies of wrapping and two of cutting go away. Two tests change what
they expect, because their subject did: a letter and its accent are drawn as one
character, and a chart title that was cut says so.

**Files:**

- Change: `tests/friendly_output.rs`, `src/render/output.rs`,
  `src/render/now.rs`, `src/render/now/layout.rs`,
  `src/render/now/layout_tests.rs`, `src/render/summary/view.rs`,
  `src/render/summary/view_tests.rs`, `src/render/summary/comparison.rs`,
  `src/render/summary/comparison/tests.rs`

- [ ] **Step 1: Write the failing tests**

In `tests/friendly_output.rs`, replace:

```rust
    assert!(lines.iter().any(|line| line.contains("90 ml A note more")));
```

with:

```rust
    assert!(lines.iter().any(|line| line.contains("90 ml A note more")));
}

#[test]
fn a_table_draws_a_picture_every_terminal_gives_the_same_width() {
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    let rows = vec![vec![family.to_owned()], vec!["Zoë".to_owned()]];
    let lines = output::table("Children", &["Name"], &rows, Theme::dark(false));
    assert_eq!(lines[5], "│ \u{1F468}   │");
    assert_eq!(lines[6], "│ Zoë  │");
```

In `src/render/now/layout_tests.rs`, replace:

```rust
#[test]
fn known_widths_bound_every_row_in_terminal_cells() {
```

with:

```rust
#[test]
fn a_picture_in_a_name_is_plain_on_a_screen_and_as_typed_in_a_pipe() {
    let mut data = sample();
    data.child.name = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}".to_owned();
    assert!(rendered(&data, None).join("\n").contains(&data.child.name));
    for width in [40, 80, 120] {
        let drawn = rendered(&data, Some(width)).join("\n");
        assert!(drawn.contains('\u{1F468}'), "its first person: {drawn}");
        assert!(!drawn.contains('\u{200D}'), "and nothing joined: {drawn}");
    }
}

#[test]
fn known_widths_bound_every_row_in_terminal_cells() {
```

In `src/render/now/layout_tests.rs`, replace:

```rust
        for glyph in ["小", "熊", "👶", "e\u{301}"] {
```

with:

```rust
        // A letter and its accent are drawn as the one character they make.
        for glyph in ["小", "熊", "👶", "\u{e9}"] {
```

In `src/render/summary/view_tests.rs`, replace:

```rust
use super::*;
```

with:

```rust
use avandar_tui_kit::widgets::style::truncate_to_width;

use super::*;
```

In `src/render/summary/view_tests.rs`, replace:

```rust
                drawn.contains(
                    &column
                        .title(Units::Ml)
                        .chars()
                        .take(usize::from(size.0))
                        .collect::<String>()
                ),
```

with:

```rust
                drawn.contains(&*truncate_to_width(
                    &column.title(Units::Ml),
                    usize::from(size.0)
                )),
```

In `src/render/summary/view_tests.rs`, replace:

```rust
            assert!(!drawn.contains('\u{1b}'));
        }
    }
}

```

with:

```rust
            assert!(!drawn.contains('\u{1b}'));
        }
    }
}

#[test]
fn a_name_too_long_for_the_panel_is_cut_between_pictures_and_says_so() {
    let calendar = Calendar::new("America/New_York").unwrap();
    let mut data = dataset();
    data.child.name = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}".repeat(20);
    let rows = summaries::build(&data, &calendar, DayRule::default(), AFTERNOON, 1);
    let view = View {
        is_hosted: true,
        rows: &rows,
        dataset: &data,
        calendar: &calendar,
        units: Units::Ml,
        now: AFTERNOON,
        coverage: (AFTERNOON - 30.0 * 86400.0, AFTERNOON),
    };
    let lines = view.lines(&mut State::default(), (40, 14), Theme::dark(false));
    let shown = "\u{1F468}".repeat(14);
    assert_eq!(lines[0], format!("Summary · {shown}…"), "39 cells");
}

```

In `src/render/summary/comparison/tests.rs`, replace:

```rust
        ["06:00", "12:00", "18:00", "00:00", "06:00"]
    );
}
```

with:

```rust
        ["06:00", "12:00", "18:00", "00:00", "06:00"]
    );
}

#[test]
fn a_line_too_long_for_the_panel_says_it_was_cut() {
    let drawn = lines(
        &comparison(),
        "Feeds",
        1.0,
        6.0,
        (12, 12),
        Theme::dark(false),
    );
    assert_eq!(drawn.last().unwrap(), "Esc/Enter c…");
}
```

- [ ] **Step 2: Run them**

Run:

```sh
cargo test --lib render
cargo test --test friendly_output
```

Expected: FAIL. In the library, 5 of 204:
`a_picture_in_a_name_is_plain_on_a_screen_and_as_typed_in_a_pipe`,
`known_widths_bound_every_row_in_terminal_cells`,
`a_line_too_long_for_the_panel_says_it_was_cut`,
`a_name_too_long_for_the_panel_is_cut_between_pictures_and_says_so` and
`every_column_stays_visible_with_day_and_the_correct_graph_when_narrow`. In
`friendly_output`, 1 of 19:
`a_table_draws_a_picture_every_terminal_gives_the_same_width`.

- [ ] **Step 3: Receipts**

In `src/render/output.rs`, replace:

```rust
//! Small, readable command receipts. Machine payloads remain a separate channel.
```

with:

```rust
//! Small, readable command receipts. Machine payloads remain a separate channel.
use avandar_tui_kit::widgets::style::{cell_width, text_to_portable};

```

In `src/render/output.rs`, replace:

```rust
    let headings: Vec<String> = headers.iter().map(|text| clean(text)).collect();
    let rows: Vec<Vec<String>> = rows
        .iter()
        .map(|row| row.iter().map(|text| clean(text)).collect())
```

with:

```rust
    let headings: Vec<String> = headers.iter().map(|text| portable(text)).collect();
    let rows: Vec<Vec<String>> = rows
        .iter()
        .map(|row| row.iter().map(|text| portable(text)).collect())
```

In `src/render/output.rs`, replace:

```rust
                .map(|cell| width(cell))
                .fold(width(heading), usize::max)
```

with:

```rust
                .map(|cell| cell_width(cell))
                .fold(cell_width(heading), usize::max)
```

In `src/render/output.rs`, replace:

```rust
    if plain.iter().all(|line| width(line) <= available) {
        return table(title, headers, rows, theme);
    }
    let mut lines: Vec<String> = wrap(&clean(title), available)
```

with:

```rust
    if plain.iter().all(|line| cell_width(line) <= available) {
        return table(title, headers, rows, theme);
    }
    // A picture takes two cells, so no row can be narrower than that.
    let available = available.max(2);
    let mut lines: Vec<String> = format::wrap(title, available, 0)
```

In `src/render/output.rs`, replace:

```rust
            vec![format!("{}: {}", clean(&row[0]), clean(&row[1]))]
```

with:

```rust
            vec![format!("{}: {}", row[0], row[1])]
```

In `src/render/output.rs`, replace:

```rust
                .map(|(header, cell)| format!("{}: {}", clean(header), clean(cell)))
```

with:

```rust
                .map(|(header, cell)| format!("{header}: {cell}"))
```

In `src/render/output.rs`, replace:

```rust
                wrap(&text, available)
```

with:

```rust
                format::wrap(&text, available, 0)
```

In `src/render/output.rs`, replace:

```rust
fn wrap(text: &str, available: usize) -> Vec<String> {
    let available = available.max(2);
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() && width(&line) + 1 + width(word) > available {
            lines.push(core::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        for character in word.chars() {
            let candidate = format!("{line}{character}");
            if width(&candidate) > available {
                lines.push(core::mem::take(&mut line));
            }
            line.push(character);
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

fn clean(text: &str) -> String {
    text.chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect()
}

fn width(text: &str) -> usize {
    ratatui::text::Line::raw(text).width()
```

with:

```rust
fn portable(text: &str) -> String {
    text_to_portable(text).into_owned()
```

In `src/render/output.rs`, replace:

```rust
            format!(
                " {cell}{} ",
                " ".repeat(column_width.saturating_sub(width(cell)))
            )
```

with:

```rust
            format!(" {} ", format::pad(cell, column_width))
```

- [ ] **Step 4: The Now screen**

A row with no width is for a pipe and passes through `arrange` as it is.

In `src/render/now.rs`, replace:

```rust
//! is a change to both, by construction rather than by remembering.
```

with:

```rust
//! is a change to both, by construction rather than by remembering.

use avandar_tui_kit::widgets::style::cell_width;
```

In `src/render/now.rs`, replace:

```rust
        totals[column]
            .chars()
            .count()
            .max(times.map_or(0, |values| values[column].chars().count()))
```

with:

```rust
        cell_width(&totals[column])
            .max(times.map_or(0, |values| cell_width(&values[column])))
```

In `src/render/now.rs`, replace:

```rust
            if !line.is_empty() && line.chars().count() + 3 + part.chars().count() > widths[column]
            {
```

with:

```rust
            if !line.is_empty() && cell_width(line) + 3 + cell_width(part) > widths[column] {
```

In `src/render/now.rs`, replace:

```rust
            .flat_map(|line| wrap_cell_words(&line, widths[column]))
```

with:

```rust
            .flat_map(|line| format::wrap(&line, widths[column], 0))
```

In `src/render/now.rs`, delete:

```rust
/// Wrap long quantities at spaces without inserting indentation inside a cell.
fn wrap_cell_words(text: &str, width: usize) -> Vec<String> {
    layout::wrap_words(text, width)
}

```

In `src/render/now.rs`, replace:

```rust
                " ".repeat(widths[column].saturating_sub(cell.chars().count())),
```

with:

```rust
                " ".repeat(widths[column].saturating_sub(cell_width(cell))),
```

In `src/render/now/layout.rs`, replace:

```rust
use ratatui::style::Style;
use ratatui::text::Span;
```

with:

```rust
use avandar_tui_kit::widgets::style::{cell_width, text_to_portable};
```

In `src/render/now/layout.rs`, replace:

```rust
use crate::listing::Piece;
```

with:

```rust
use crate::listing::Piece;
use crate::render::format;
```

In `src/render/now/layout.rs`, replace:

```rust
    rows.into_iter().flat_map(|row| wrap(row, width)).collect()
```

with:

```rust
    rows.into_iter()
        .flat_map(|row| wrap(to_portable(row), width))
        .collect()
}

/// A row in the form every terminal gives the same width, for a screen.
fn to_portable(row: Row) -> Row {
    row.into_iter()
        .map(|piece| Piece::new(text_to_portable(&piece.text), piece.tone))
        .collect()
```

In `src/render/now/layout.rs`, replace:

```rust
            wrap_words(&piece.text, width)
```

with:

```rust
            format::wrap(&piece.text, width, 0)
```

In `src/render/now/layout.rs`, replace:

```rust
        let mut labels = wrap_words(label.text.trim(), width)
```

with:

```rust
        let mut labels = format::wrap(label.text.trim(), width, 0)
```

In `src/render/now/layout.rs`, replace:

```rust
        if !line.is_empty() && text_width(line) + 3 + text_width(detail) > width {
```

with:

```rust
        if !line.is_empty() && cell_width(line) + 3 + cell_width(detail) > width {
```

In `src/render/now/layout.rs`, replace:

```rust
        .flat_map(|line| wrap_words(&line, width))
```

with:

```rust
        .flat_map(|line| format::wrap(&line, width.max(1), 0))
```

In `src/render/now/layout.rs`, replace:

```rust
/// Word wrapping also splits an overlong token at whole Unicode graphemes.
pub(super) fn wrap_words(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let line = lines.last_mut().expect("a line exists");
        if !line.is_empty() && text_width(line) + 1 + text_width(word) > width {
            lines.push(String::new());
        } else if !line.is_empty() {
            line.push(' ');
        }
        for grapheme in Span::raw(word).styled_graphemes(Style::default()) {
            let line = lines.last_mut().expect("a line exists");
            if !line.is_empty() && text_width(line) + text_width(grapheme.symbol) > width {
                lines.push(grapheme.symbol.to_owned());
            } else {
                line.push_str(grapheme.symbol);
            }
        }
    }
    lines
}

fn plain_width(row: &Row) -> usize {
    row.iter().map(|piece| text_width(&piece.text)).sum()
}

fn text_width(text: &str) -> usize {
    Span::raw(text).width()
}
```

with:

```rust
fn plain_width(row: &Row) -> usize {
    row.iter().map(|piece| cell_width(&piece.text)).sum()
}
```

- [ ] **Step 5: The summary and its comparison**

`wrap` in `view.rs` stays until M5, as the table above says.

In `src/render/summary/view.rs`, replace:

```rust
use std::ops::Range;
```

with:

```rust
use std::ops::Range;

use avandar_tui_kit::widgets::style::{cell_width, truncate_line, truncate_to_width};
```

In `src/render/summary/view.rs`, replace:

```rust
                    *cell = super::format::pad_left(
                        &format!("[{}]", cell.trim()),
                        cell.chars().count(),
                    );
```

with:

```rust
                    *cell =
                        super::format::pad_left(&format!("[{}]", cell.trim()), cell_width(cell));
```

In `src/render/summary/view.rs`, replace:

```rust
    .find(|line| ratatui::text::Line::raw(line).width() <= width)
```

with:

```rust
    .find(|line| cell_width(line) <= width)
```

In `src/render/summary/view.rs`, replace:

```rust
    if cell.chars().count() > available {
```

with:

```rust
    if cell_width(cell) > available {
```

In `src/render/summary/view.rs`, replace:

```rust
    if text.chars().count() <= width {
        return super::format::pad_left(text, width);
    }
    let suffix = if text.starts_with('[') && width > 1 {
        "…]"
    } else {
        "…"
    };
    let prefix: String = text.chars().take(width - suffix.chars().count()).collect();
    format!("{prefix}{suffix}")
```

with:

```rust
    if cell_width(text) <= width {
        return super::format::pad_left(text, width);
    }
    // The bracket that marks the selected cell stays closed.
    if text.starts_with('[') && width > 1 {
        return format!("{}]", truncate_to_width(text, width - 1));
    }
    truncate_to_width(text, width).into_owned()
```

In `src/render/summary/view.rs`, replace:

```rust
    let mut painted = crate::tui::draw::painted(line);
    let mut remaining = width;
    painted.spans.iter_mut().for_each(|span| {
        let mut text = String::new();
        for character in span.content.chars() {
            let cells = ratatui::text::Span::raw(character.to_string()).width();
            if cells > remaining {
                break;
            }
            remaining -= cells;
            text.push(character);
        }
        span.content = text.into();
    });
    painted.spans.iter().map(|span| paint_span(span)).collect()
```

with:

```rust
    let painted = crate::tui::draw::painted(line);
    truncate_line(&painted, width)
        .spans
        .iter()
        .map(paint_span)
        .collect()
```

In `src/render/summary/comparison.rs`, replace:

```rust
//! ASCII cumulative histories, with event markers and a sampled historical mean.
```

with:

```rust
//! ASCII cumulative histories, with event markers and a sampled historical mean.

use avandar_tui_kit::widgets::style::truncate_to_width;
```

In `src/render/summary/comparison.rs`, replace:

```rust
    let mut used = 0;
    let clipped: String = text
        .chars()
        .take_while(|character| {
            used += ratatui::text::Span::raw(character.to_string()).width();
            used <= width
        })
        .collect();
    theme.paint(tone, &clipped)
```

with:

```rust
    theme.paint(tone, &truncate_to_width(text, width))
```

In `src/render/summary/comparison.rs`, replace:

```rust
    let mut output = Vec::new();
    let mut line = String::new();
    let mut used = 0;
    for word in text.split_whitespace() {
        let word_width = ratatui::text::Span::raw(word).width();
        if !line.is_empty() && used + 1 + word_width > width {
            output.push(theme.paint(tone, &line));
            line.clear();
            used = 0;
        }
        if !line.is_empty() {
            line.push(' ');
            used += 1;
        }
        for character in word.chars() {
            let cells = ratatui::text::Span::raw(character.to_string()).width();
            if used + cells > width && !line.is_empty() {
                output.push(theme.paint(tone, &line));
                line.clear();
                used = 0;
            }
            if cells <= width {
                line.push(character);
                used += cells;
            }
        }
    }
    if !line.is_empty() {
        output.push(theme.paint(tone, &line));
    }
    output
```

with:

```rust
    crate::render::format::wrap(text, width, 0)
        .iter()
        .map(|line| theme.paint(tone, line))
        .collect()
```

- [ ] **Step 6: Run them again**

Run:

```sh
cargo test --lib render
cargo test --test friendly_output
```

Expected: PASS, 204 and 19 tests.

- [ ] **Step 7: Commit**

```sh
git add src/render tests/friendly_output.rs
git commit -m "fix: lay out receipts and screens by terminal cells"
```

### Task 6: The shell and the dashboard

What a hosted command prints reaches the shell as painted text, and `painted`
turns it into spans. Making those portable covers every hosted prompt, list and
summary in one place. The header, the foot and the log tab draw typed text on
their own.

**Files:**

- Change: `src/tui/draw/mod.rs`, `src/tui/draw/now.rs`,
  `src/dashboard/draw/mod.rs`, `src/dashboard/draw/panels.rs`

- [ ] **Step 1: Write the failing tests**

In `src/tui/draw/mod.rs`, replace:

```rust
    #[test]
    fn nothing_about_the_baby_is_ever_painted_red() {
```

with:

```rust
    #[test]
    fn a_picture_in_the_name_is_plain_and_leaves_the_breadcrumb_at_the_edge() {
        let mut data = populated();
        data.child.name = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} Bear".to_owned();
        let mut app = App::new();
        app.facts.replace(data, calendar(), Units::Ml, rule());
        let edge = app.breadcrumb().chars().last().expect("a breadcrumb");
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
        terminal
            .draw(|frame| draw(frame, &mut app, AFTERNOON))
            .unwrap();
        let buffer = terminal.backend().buffer();
        assert_eq!(buffer[(98, 0)].symbol(), edge.to_string());
        for cell in buffer.content() {
            assert!(!cell.symbol().contains('\u{200D}'), "{}", cell.symbol());
        }
    }

    #[test]
    fn trouble_and_a_hosted_line_draw_a_picture_in_its_plain_form() {
        const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
        let mut app = App::new();
        app.facts.trouble = Some(format!("no reading for {FAMILY}"));
        let drawn = screen(&mut app, 100, 30);
        assert_eq!(
            drawn.matches("no reading for \u{1F468}").count(),
            2,
            "the drawer and the foot: {drawn}"
        );
        assert!(!drawn.contains('\u{200D}'), "{drawn}");
        let line = painted(&crate::theme::Theme::dark(true).value(FAMILY));
        assert_eq!(line.spans[0].content, "\u{1F468}");
    }

    #[test]
    fn nothing_about_the_baby_is_ever_painted_red() {
```

In `src/dashboard/draw/mod.rs`, replace:

```rust
    #[test]
    fn every_tab_draws_without_panicking_and_names_itself() {
```

with:

```rust
    #[test]
    fn a_picture_somebody_typed_is_drawn_in_its_plain_form() {
        const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
        let mut data = populated();
        data.child.name = FAMILY.to_owned();
        data.milestones = vec![crate::domain::types::MilestoneEvent {
            at: None,
            id: "m1".to_owned(),
            start: AFTERNOON,
            name: format!("met {FAMILY}"),
            category: None,
            notes: None,
            has_photo: false,
        }];
        let drawn = screen(Tab::Log, data);
        assert!(drawn.contains("met \u{1F468}"), "{drawn}");
        assert!(!drawn.contains('\u{200D}'), "{drawn}");
    }

    #[test]
    fn every_tab_draws_without_panicking_and_names_itself() {
```

- [ ] **Step 2: Run them**

Run: `cargo test --lib draw`

Expected: FAIL, 3 of 84: `a_picture_somebody_typed_is_drawn_in_its_plain_form`,
`a_picture_in_the_name_is_plain_and_leaves_the_breadcrumb_at_the_edge` and
`trouble_and_a_hosted_line_draw_a_picture_in_its_plain_form`.

- [ ] **Step 3: Draw portable text**

In `src/tui/draw/mod.rs`, replace:

```rust

use ratatui::Frame;
```

with:

```rust

use avandar_tui_kit::widgets::style::{cell_width, line_to_portable, text_to_portable};
use ratatui::Frame;
```

In `src/tui/draw/mod.rs`, replace:

```rust
    let breadcrumb = app.breadcrumb();
    let used = name.chars().count() + breadcrumb.chars().count() + 2;
```

with:

```rust
    let name = text_to_portable(&name);
    let breadcrumb = app.breadcrumb();
    let used = cell_width(&name) + cell_width(&breadcrumb) + 2;
```

In `src/tui/draw/mod.rs`, replace:

```rust
/// drift from the first.
```

with:

```rust
/// drift from the first. The text comes out in the form every terminal gives
/// the same width.
```

In `src/tui/draw/mod.rs`, replace:

```rust
    Line::from(spans)
```

with:

```rust
    line_to_portable(&Line::from(spans))
```

In `src/tui/draw/mod.rs`, replace:

```rust
    Paragraph::new(Line::from(spans))
```

with:

```rust
    Paragraph::new(line_to_portable(&Line::from(spans)))
```

In `src/tui/draw/now.rs`, replace:

```rust

use ratatui::style::Style;
```

with:

```rust

use avandar_tui_kit::widgets::style::line_to_portable;
use ratatui::style::Style;
```

In `src/tui/draw/now.rs`, replace:

```rust
            Line::from(Span::styled(
                format!(" {trouble}"),
                Style::default().fg(tone(Tone::Warning)),
            ))
```

with:

```rust
            line_to_portable(&Line::from(Span::styled(
                format!(" {trouble}"),
                Style::default().fg(tone(Tone::Warning)),
            )))
```

In `src/dashboard/draw/mod.rs`, replace:

```rust

use ratatui::Frame;
```

with:

```rust

use avandar_tui_kit::widgets::style::line_to_portable;
use ratatui::Frame;
```

In `src/dashboard/draw/mod.rs`, replace:

```rust
fn status_bar(state: &State, at: f64) -> Paragraph<'_> {
```

with:

```rust
fn status_bar(state: &State, at: f64) -> Paragraph<'static> {
```

In `src/dashboard/draw/mod.rs`, replace:

```rust
    Paragraph::new(Line::from(spans))
```

with:

```rust
    Paragraph::new(line_to_portable(&Line::from(spans)))
```

In `src/dashboard/draw/panels.rs`, replace:

```rust

use ratatui::Frame;
```

with:

```rust

use avandar_tui_kit::widgets::style::line_to_portable;
use ratatui::Frame;
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
            Line::from(vec![
```

with:

```rust
            line_to_portable(&Line::from(vec![
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
                    entry.description.clone(),
                    Style::default().fg(tone(Tone::Value)),
                ),
            ])
```

with:

```rust
                    entry.description.as_str(),
                    Style::default().fg(tone(Tone::Value)),
                ),
            ]))
```

- [ ] **Step 4: Run them again**

Run: `cargo test --lib draw`

Expected: PASS, 84 tests.

- [ ] **Step 5: Commit**

```sh
git add src/tui/draw src/dashboard/draw
git commit -m "fix: draw typed pictures the same width everywhere"
```

### Task 7: Finish

**Files:**

- Change: `docs/architecture.md`, `docs/decisions.md`

- [ ] **Step 1: Docs**

In `docs/architecture.md`, replace:

```markdown
`render/output.rs` formats receipts, labelled values and lists without I/O. It
measures terminal cells through ratatui, including wide names and emoji, and
provides a stacked layout for narrow terminals. `render/format.rs` provides local
```

with:

```markdown
`render/output.rs` formats receipts, labelled values and lists without I/O, with
a stacked layout for narrow terminals. `render/format.rs` provides local
```

In `docs/architecture.md`, replace:

```markdown
see dates, durations and units. No API storage or operation semantics change.
```

with:

```markdown
see dates, durations and units. No API storage or operation semantics change.

Every width is a number of terminal cells, measured, padded, cut and wrapped by
the `style` part of `avandar-tui-kit`, directly or through the small functions
at the end of `render/format.rs`. Two rules follow from who reads the output:

- **A screen gets text in its portable form.** Terminals disagree on how wide a
  family or a flag made of several characters is, so it is drawn as its first
  character. The text is rewritten before it is measured, or the columns would
  be laid out for something else.
- **A pipe gets text as it was typed**, never rewritten and never cut. Its
  columns are padded by cells too, so only the spaces between them depend on how
  wide a text is. A search also looks through what was typed, and a command
  stores what was typed.
```

In `docs/architecture.md`, replace:

```markdown
| `avandar-tui-kit` (`term`) | Taking the terminal and giving it back, after a crash too, and waiting for a key or a whole paste. Pinned to one commit. |
```

with:

```markdown
| `avandar-tui-kit` (`term`, `widgets`) | Taking the terminal and giving it back, after a crash too, and waiting for a key or a whole paste. Measuring, cutting and wrapping text in terminal cells. Pinned to one commit. |
```

In `docs/decisions.md`, replace:

```markdown
own.
```

with:

```markdown
own.

## A picture made of several characters is drawn as its first one

**Decision.** Text that somebody typed is rewritten for the screen into a form
every terminal gives the same width: a family becomes its first person, a flag
or a heart loses the invisible characters that style it, a tab becomes a space.
What is stored, searched, edited and piped is what was typed.

**Why.** One terminal draws a joined family in two cells and another in eight.
Whatever width this tool assumes, some terminal pushes the rest of that row out
of its column. Counting characters, as most of this code did, was wrong in all
of them.

**Consequences.** Every width goes through `avandar-tui-kit`, and nothing here
counts characters to lay out a screen. Menu rows and long descriptions break
between words, and a label that has one line ends in `…` where it is shortened.
In a pipe, a column that holds wide or joined characters is padded by the cells
they take. Only those spaces changed: every text keeps its bytes, and JSON and
exports have no columns.

**Revisit when.** The terminals people use agree on the width of joined emoji.
```

- [ ] **Step 2: Checks**

Run:

```sh
export RUSTUP_TOOLCHAIN=1.95.0
just check
cargo test --locked
python3 tests/support/interactive_pty.py --scenario all
python3 tests/support/piped_output.py "$TOOLKIT/../before/huckleberry-cli" target/debug/huckleberry-cli
grep -rnE "fn (shorten|clipped|wrap_words|text_width|clean)\(" src
```

Expected: everything passes, with 1,471 tests in all. The journeys end in
`PTY checks passed`, the comparison in `158 outputs compared, 0 different`, and
the last command prints nothing. Fix what they report, then run all of them
again.

- [ ] **Step 3: Commit and push**

```sh
git add docs/architecture.md docs/decisions.md
git commit -m "docs: say how widths are measured"
git push -u origin HEAD
rm -r "$TOOLKIT/../before"
```

The app has no checks that run on a branch, so step 2 is what counts. Landing
means that `feat/toolkit` holds these commits. The app's `main` does not move
and nothing is published.
