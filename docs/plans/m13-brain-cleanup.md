# `m13-brain-cleanup` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** brain has no copy left of a part the toolkit has, a test says so by
name, and every bug that was fixed on the way has its test.

**Architecture:** `tests/toolkit_boundary.rs` reads brain's source and holds, for
each job a toolkit part does, the few files that may still do it themselves. What
it finds goes: the last tables that measured names in characters share
`src/columns.rs`, which counts cells. An older guard about modals is deleted,
because the guard for the app's state covers what still holds in it.

**Tech Stack:** Rust 1.88 (edition 2024), `avandar-tui-kit` with `widgets`.

**Repository:** `jpsyx/brain`, from `main`.

**Specs:** [roadmap, M13](../specs/roadmap.md#m13-brain),
[inventory](../inventory/brain.md),
[`avandar-tui-widgets`, brain's adoption](../specs/avandar-tui-widgets.md#brain).

---

## Before you start

`m13-brain-background` is on brain's `main`, and so is every slice before it.

```sh
git fetch origin && git switch -c feat/toolkit-cleanup origin/main
ls src/child_process.rs src/tui/task_mutation/worker/tests.rs
grep -nE '^(nucleo-matcher|tui-tree-widget|tui-term) ' Cargo.toml
```

Expected: both files, and nothing from `grep`.

The checkout has no space in its path, no `CLAUDE_*`, `CODEX_HOME` or `BRAIN_*`
variable is set, and `markdown-to-pdf`, `rclone`, `node` and `python3` are on
`PATH`. brain's suite cannot pass without these.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| The mouse is still brain's own step, so `src/tui/runtime/terminal.rs` names `EnableMouseCapture` | `grep -n 'EnableMouseCapture' src/tui/runtime/terminal.rs` | Take the file out of the first rule |
| The picker, the tree and the panes are the toolkit's | The red run in Task 1 names only the four files it says | A file named besides them is a leftover of its slice. Read what it does there. Move it to the toolkit's part, or put it on the list with the reason. |
| `tests/color_boundary.rs` reads the source with its own `rust_files` | `grep -n 'fn rust_files' tests/color_boundary.rs` | Leave that file as it is |
| `tests/tui_state_aggregates_architecture` compares all fields of `App` with a fixed list | Task 2, Step 1 | Keep `tests/tui_overlay_architecture.rs` and take the types that are gone out of it |

## Interfaces

### Consumes

From `avandar_tui_kit::widgets::style`: `cell_width(&str) -> usize`.

### Produces

```rust
// inside brain, src/columns.rs
pub(crate) fn widest<'a>(texts: impl IntoIterator<Item = &'a str>) -> usize;
pub(crate) fn align_left(text: &str, width: usize) -> String;
pub(crate) fn align_right(text: &str, width: usize) -> String;

// for tests, tests/support/production_source.rs
pub(crate) struct ProductionFile { pub(crate) path: String, pub(crate) code: String }
pub(crate) fn production_files() -> Vec<ProductionFile>;
pub(crate) fn production_code(source: &str) -> String;
```

`m13-brain-mouse` takes `src/tui/runtime/terminal.rs` off the first rule's list.

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `tests/toolkit_boundary.rs`, `tests/support/production_source.rs` | create | The rules, and the source without its comments and tests |
| `src/columns.rs` | create | How wide a printed column is |
| `src/contacts/render.rs`, `src/command/project.rs`, `src/command/logs/list.rs`, `src/settings/render.rs` | change | Four tables that use it |
| `src/tui/draw_modals/log_path.rs` | change | The start of a numbered row, in cells |
| `src/contacts/tests.rs` | change | A name in wide letters |
| `tests/color_boundary.rs` | change | Reads the source through the shared file |
| `tests/tui_overlay_architecture.rs` | delete | The guard for the app's state covers it, and half of the types it names are gone |
| `src/lib.rs`, `Cargo.toml`, `Cargo.lock` | change | The module and the version |
| `docs/architecture.md`, `docs/decisions.md`, `docs/testing.md` | change | The guard, the tables, and three sentences that were no longer so |

## Rules for this slice

- Every commit bumps the patch number of brain's version. Nothing here is
  installed.
- Do not run `cargo fmt` over the repository. Format the files you touched:
  `rustfmt --edition 2024 --config skip_children=true <files>`.
- A file on a list has its reason beside it. A list never grows to make a test
  pass.
- If the toolkit is wrong, the fix is a slice there.
- What a person sees changes in one way: the columns of `brain contacts`,
  `brain project list` and `brain config list` line up when a name has wide
  letters.

---

### Task 1: One test knows what only the toolkit does

**Files:** Create `tests/toolkit_boundary.rs`, `tests/support/production_source.rs`,
`src/columns.rs`. Change `src/contacts/render.rs`, `src/contacts/tests.rs`,
`src/command/project.rs`, `src/command/logs/list.rs`, `src/settings/render.rs`,
`src/tui/draw_modals/log_path.rs`, `tests/color_boundary.rs`, `src/lib.rs`, `docs/architecture.md`,
`docs/decisions.md`, `docs/testing.md`, `Cargo.toml`, `Cargo.lock`.

A table that brain prints measured its columns in characters, and one in bytes. A
CJK character takes two cells, so after a name in such letters the next column
moved. The window with this run's log files counts the start of its rows the same
way. There every character takes one cell, so nothing moves, and one way of
measuring is left.

- [ ] **Step 1: Write the failing tests**

Create `tests/support/production_source.rs`:

```rust
//! The source that ships, for the tests that say which file may do what.

use std::fs;
use std::path::{Path, PathBuf};

/// A file under `src/`, without its comments and its tests.
pub(crate) struct ProductionFile {
    /// From the root of the repository.
    pub(crate) path: String,
    pub(crate) code: String,
}

/// Every file under `src/` that is not a test, in the order of its path.
pub(crate) fn production_files() -> Vec<ProductionFile> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut paths = Vec::new();
    collect_rust_files(&root.join("src"), &mut paths);
    let mut files: Vec<ProductionFile> = paths
        .iter()
        .map(|path| ProductionFile {
            path: path
                .strip_prefix(root)
                .expect("a file of this crate")
                .display()
                .to_string(),
            code: production_code(&fs::read_to_string(path).expect("read a source file")),
        })
        .collect();
    files.sort_by(|left, right| left.path.cmp(&right.path));
    files
}

/// `source` up to its tests, without the lines that are only a comment.
pub(crate) fn production_code(source: &str) -> String {
    let production = source
        .split("#[cfg(test)]\nmod tests {")
        .next()
        .unwrap_or_default();
    production
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn collect_rust_files(directory: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(directory).expect("read a source directory") {
        let path = entry.expect("read a source entry").path();
        let is_test = path
            .file_stem()
            .is_some_and(|stem| stem.to_string_lossy().ends_with("tests"));
        if is_test {
            continue;
        }
        if path.is_dir() {
            collect_rust_files(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}
```

Create `tests/toolkit_boundary.rs`:

```rust
//! What brain leaves to the toolkit. Each rule names what gives a job away in
//! the source, and the files that may do it themselves. A second copy of a part
//! the toolkit has shows up as a file that is not on the list.

use std::fs;
use std::path::Path;

#[path = "support/production_source.rs"]
mod production_source;

use production_source::{ProductionFile, production_code, production_files};

struct Rule {
    job: &'static str,
    marks: &'static [&'static str],
    files: &'static [&'static str],
}

const RULES: [Rule; 8] = [
    // `brain config` reads one secret line without showing it, on the normal
    // screen. The mouse step leaves dragging to the terminal.
    Rule {
        job: "change the mode of the terminal",
        marks: &[
            "enable_raw_mode",
            "AlternateScreen",
            "MouseCapture",
            "BracketedPaste",
            "KeyboardEnhancementFlags",
        ],
        files: &[
            "src/command/configuration.rs",
            "src/tui/runtime/terminal.rs",
        ],
    },
    Rule {
        job: "read keys from the terminal",
        marks: &["event::read", "event::poll"],
        files: &["src/command/configuration.rs"],
    },
    // Test support, which starts brain in a terminal.
    Rule {
        job: "run a program in a terminal of its own",
        marks: &["portable_pty", "vt100", "tui_term"],
        files: &["src/full_screen/child_terminal.rs"],
    },
    // It names the tools in what it tells a person.
    Rule {
        job: "know how to reach the clipboard",
        marks: &["pbcopy", "wl-copy", "xclip", "]52;"],
        files: &["src/clipboard.rs"],
    },
    // The task filter has rules of its own.
    Rule {
        job: "match a query",
        marks: &["nucleo", "fuzzy_matcher"],
        files: &["src/tui/state/tasks.rs", "src/tui/state/tasks/filter.rs"],
    },
    Rule {
        job: "hold a tree",
        marks: &["tui_tree_widget"],
        files: &[],
    },
    // Limits on a text and a masked secret. A width is counted in cells.
    Rule {
        job: "count characters",
        marks: &[".chars().count()"],
        files: &[
            "src/command/configuration.rs",
            "src/search/matcher.rs",
            "src/server/receiver/routing.rs",
            "src/server/reply/mod.rs",
            "src/state/receiver/model/delivery/decode.rs",
            "src/sync/v2/command/conflicts/view.rs",
        ],
    },
    // Programs that outlive brain or talk to it line by line, and the two that
    // have an ending of their own: a request to a provider and a removal.
    Rule {
        job: "start or end a group of processes",
        marks: &["process_group(", "killpg"],
        files: &[
            "src/agent/command_probe/io.rs",
            "src/server/control/client.rs",
            "src/server/provider.rs",
            "src/sync/trigger.rs",
            "src/tasks/removal/integration/process.rs",
            "src/tasks/removal/integration/process/cleanup.rs",
        ],
    },
];

/// Libraries that come with the toolkit's parts, or that only tests need.
const LIBRARIES_OF_THE_TOOLKIT: [&str; 5] = [
    "nucleo-matcher",
    "portable-pty",
    "tui-term",
    "tui-tree-widget",
    "vt100",
];

fn files_with_a_mark<'a>(files: &'a [ProductionFile], rule: &Rule) -> Vec<&'a str> {
    files
        .iter()
        .filter(|file| rule.marks.iter().any(|mark| file.code.contains(mark)))
        .map(|file| file.path.as_str())
        .collect()
}

#[test]
fn each_job_of_the_toolkit_is_done_in_the_files_that_say_why() {
    let files = production_files();
    let broken: Vec<String> = RULES
        .iter()
        .filter_map(|rule| {
            let found = files_with_a_mark(&files, rule);
            (found != rule.files).then(|| {
                format!(
                    "{}:\n  found   {found:?}\n  allowed {:?}",
                    rule.job, rule.files
                )
            })
        })
        .collect();

    assert!(broken.is_empty(), "{}", broken.join("\n"));
}

#[test]
fn a_mark_in_a_comment_or_a_test_does_not_count() {
    let rule = &RULES[1];
    let file = |source: &str| ProductionFile {
        path: "src/example.rs".to_owned(),
        code: production_code(source),
    };

    let own_copy = [file("fn next() { event::read(); }")];
    assert_eq!(files_with_a_mark(&own_copy, rule), ["src/example.rs"]);

    let harmless = [
        file("// event::read is the toolkit's."),
        file("fn next() {}\n#[cfg(test)]\nmod tests {\n    fn it() { event::read(); }\n}"),
    ];
    assert!(files_with_a_mark(&harmless, rule).is_empty());
}

#[test]
fn brain_declares_no_library_that_the_toolkit_brings() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest = fs::read_to_string(root.join("Cargo.toml")).expect("read Cargo.toml");
    let shipped = manifest
        .split("\n[dependencies]\n")
        .nth(1)
        .and_then(|rest| rest.split("\n[").next())
        .expect("a [dependencies] section");

    let declared: Vec<&str> = shipped
        .lines()
        .filter_map(|line| line.split_once(" = ").map(|(name, _)| name))
        .filter(|name| LIBRARIES_OF_THE_TOOLKIT.contains(name))
        .collect();

    assert!(declared.is_empty(), "{declared:?}");
}
```

In `src/contacts/tests.rs`, replace:

```rust

use chrono::NaiveDate;
```

with:

```rust

use avandar_tui_kit::widgets::style::cell_width;
use chrono::NaiveDate;
```

In `src/contacts/tests.rs`, replace:

```rust
#[test]
fn a_missing_fallback_configuration_is_an_error_not_an_empty_answer() {
```

with:

```rust
#[test]
fn a_name_in_wide_letters_keeps_the_columns_in_line() {
    let dir = book();
    let root = dir.path();
    for name in ["Ada", "山田太郎"] {
        let person = Fields {
            job: Some("Accountant".to_owned()),
            ..named(name)
        };
        add(root, &person, today()).expect("add");
    }

    let out = render::table(&list(root, None, None).expect("list"));

    let starts: Vec<usize> = out
        .lines()
        .skip(2)
        .map(|line| cell_width(line.split("Accountant").next().expect("a job")))
        .collect();
    assert_eq!(starts, [16, 16], "{out}");
}

#[test]
fn a_missing_fallback_configuration_is_an_error_not_an_empty_answer() {
```

In `src/command/project.rs`, replace:

```rust
mod tests {
```

with:

```rust
mod tests {
    use avandar_tui_kit::widgets::style::cell_width;

```

In `src/command/project.rs`, replace:

```rust
    #[test]
    fn an_empty_project_list_says_so() {
```

with:

```rust
    #[test]
    fn a_folder_in_wide_letters_keeps_the_columns_in_line() {
        let listed = crate::project::list::list(
            vec![
                project("home__庭の手入れ", "Garden", "done", "p2", "none"),
                project("home__newsletter", "Newsletter", "done", "p2", "none"),
            ],
            &[],
        );

        let out = render_list(&listed, plain());

        let starts: Vec<usize> = out
            .lines()
            .skip(1)
            .map(|line| cell_width(line.split("done").next().expect("a status")))
            .collect();
        assert_eq!(starts, [20, 20], "{out}");
    }

    #[test]
    fn an_empty_project_list_says_so() {
```

In `src/settings/render.rs`, replace:

```rust
mod tests {
```

with:

```rust
mod tests {
    use avandar_tui_kit::widgets::style::cell_width;

```

In `src/settings/render.rs`, replace:

```rust
        assert_eq!(cells[1][2], rows[0].description);
```

with:

```rust
        assert_eq!(cells[1][2], rows[0].description);
    }

    #[test]
    fn a_value_in_wide_letters_keeps_the_descriptions_in_line() {
        let settings =
            serde_json::json!({"linear_workspace": "山田太郎のとても長い名前の会社の作業場所"});
        let rows = resolve_all_from(settings.as_object().expect("an object"));

        let widths: Vec<usize> = list_table_cells(&rows)
            .iter()
            .map(|[_, value, _]| cell_width(value))
            .collect();

        assert!(widths.iter().all(|width| *width == widths[0]), "{widths:?}");
```

- [ ] **Step 2: Run them and see them fail**

```sh
cargo test --profile fast-test --test toolkit_boundary
cargo test --profile fast-test --lib -- wide_letters
```

Expected: FAIL. `each_job_of_the_toolkit_is_done_in_the_files_that_say_why` names
one job, `count characters`, with four files more than allowed:
`src/command/logs/list.rs`, `src/command/project.rs`, `src/contacts/render.rs` and
`src/tui/draw_modals/log_path.rs`.
The other two tests of that file pass. In the second run
`a_name_in_wide_letters_keeps_the_columns_in_line`,
`a_folder_in_wide_letters_keeps_the_columns_in_line` and
`a_value_in_wide_letters_keeps_the_descriptions_in_line` fail.

- [ ] **Step 3: Measure columns in one place**

Create `src/columns.rs`:

```rust
//! The columns of a table that brain prints. They are measured in the cells a
//! terminal gives a text: a character of a CJK script takes two.

use avandar_tui_kit::widgets::style::cell_width;

/// The cells of the widest text, 0 without any.
pub(crate) fn widest<'a>(texts: impl IntoIterator<Item = &'a str>) -> usize {
    texts.into_iter().map(cell_width).max().unwrap_or(0)
}

/// `text` on the left of a column of `width` cells. A wider text stays whole.
pub(crate) fn align_left(text: &str, width: usize) -> String {
    format!("{text}{}", spaces_after(text, width))
}

/// `text` on the right of a column of `width` cells, as numbers are.
pub(crate) fn align_right(text: &str, width: usize) -> String {
    format!("{}{text}", spaces_after(text, width))
}

fn spaces_after(text: &str, width: usize) -> String {
    " ".repeat(width.saturating_sub(cell_width(text)))
}
```

In `src/lib.rs`, replace:

```rust
pub mod clipboard;
```

with:

```rust
pub mod clipboard;
mod columns;
```

In `src/contacts/render.rs`, replace:

```rust
use super::model::Contact;
```

with:

```rust
use super::model::Contact;
use crate::columns::{align_left, widest};
```

In `src/contacts/render.rs`, replace:

```rust
            contacts
                .iter()
                .map(|contact| contact.get(column).chars().count())
                .chain(std::iter::once(column.len()))
                .max()
                .unwrap_or(column.len())
```

with:

```rust
            let values = contacts.iter().map(|contact| contact.get(column));
            widest(values.chain([*column]))
```

In `src/contacts/render.rs`, replace:

```rust
        .map(|(column, width)| format!("{column:<width$}"))
```

with:

```rust
        .map(|(column, width)| align_left(column, *width))
```

In `src/contacts/render.rs`, replace:

```rust
            .map(|(column, width)| {
                let value = contact.get(column);
                let padding = width.saturating_sub(value.chars().count());
                format!("{value}{}", " ".repeat(padding))
            })
```

with:

```rust
            .map(|(column, width)| align_left(contact.get(column), *width))
```

In `src/command/project.rs`, replace:

```rust
use crate::cli::{ProjectAction, ProjectArgs, ProjectListArgs};
```

with:

```rust
use crate::cli::{ProjectAction, ProjectArgs, ProjectListArgs};
use crate::columns::{align_left, widest};
```

In `src/command/project.rs`, delete:

```rust
fn column_width<'a>(values: impl Iterator<Item = &'a str>) -> usize {
    values.map(|value| value.chars().count()).max().unwrap_or(0)
}

```

In `src/command/project.rs`, replace:

```rust
            slug: column_width(projects.iter().map(|project| project.slug.as_str())),
            status: column_width(projects.iter().map(|project| shown_status(&project.status))),
            priority: column_width(projects.iter().map(|project| project.priority.as_str())),
```

with:

```rust
            slug: widest(projects.iter().map(|project| project.slug.as_str())),
            status: widest(projects.iter().map(|project| shown_status(&project.status))),
            priority: widest(projects.iter().map(|project| project.priority.as_str())),
```

In `src/command/project.rs`, replace:

```rust
        theme.accent(&format!("{:<width$}", project.slug, width = columns.slug)),
        theme.muted(&format!(
            "{:<width$}",
            shown_status(&project.status),
            width = columns.status
        )),
        theme.value(&format!(
            "{:<width$}",
            project.priority,
            width = columns.priority
        )),
```

with:

```rust
        theme.accent(&align_left(&project.slug, columns.slug)),
        theme.muted(&align_left(shown_status(&project.status), columns.status)),
        theme.value(&align_left(&project.priority, columns.priority)),
```

In `src/command/logs/list.rs`, replace:

```rust
use crate::cli::LogsArgs;
```

with:

```rust
use crate::cli::LogsArgs;
use crate::columns::{align_left, align_right, widest};
```

In `src/command/logs/list.rs`, delete:

```rust
fn pad_end(text: &str, width: usize) -> String {
    let mut padded = text.to_owned();
    while padded.chars().count() < width {
        padded.push(' ');
    }
    padded
}

fn pad_start(text: &str, width: usize) -> String {
    let missing = width.saturating_sub(text.chars().count());
    format!("{}{text}", " ".repeat(missing))
}

```

In `src/command/logs/list.rs`, replace:

```rust
    let mut widths = [0_usize; 5];
    for (index, width) in widths.iter_mut().enumerate() {
        *width = headers[index].chars().count();
        for row in &rows {
            *width = (*width).max(row[index].chars().count());
        }
    }
```

with:

```rust
    let widths: [usize; 5] = std::array::from_fn(|index| {
        let values = rows.iter().map(|row| row[index].as_str());
        widest(values.chain([headers[index]]))
    });
```

In `src/command/logs/list.rs`, replace:

```rust
            pad_end(&cells[0], widths[0]),
            pad_end(&cells[1], widths[1]),
            pad_end(&cells[2], widths[2]),
            pad_end(&cells[3], widths[3]),
            pad_start(&cells[4], widths[4]),
```

with:

```rust
            align_left(&cells[0], widths[0]),
            align_left(&cells[1], widths[1]),
            align_left(&cells[2], widths[2]),
            align_left(&cells[3], widths[3]),
            align_right(&cells[4], widths[4]),
```

In `src/settings/render.rs`, replace:

```rust

use crate::theme::Theme;
```

with:

```rust

use crate::columns::{align_left, widest};
use crate::theme::Theme;
```

In `src/settings/render.rs`, replace:

```rust
    let value_of = |r: &Resolved| r.value.clone().unwrap_or_else(|| LIST_UNSET.to_owned());
    let name_w = rows
        .iter()
        .map(|r| r.name.len())
        .chain([LIST_HEADERS[0].len()])
        .max()
        .unwrap_or(0);
    let value_w = rows
        .iter()
        .map(|r| value_of(r).len())
        .chain([LIST_HEADERS[1].len()])
        .max()
        .unwrap_or(0);
```

with:

```rust
    let names = || rows.iter().map(|row| row.name.as_str());
    let values = || {
        rows.iter()
            .map(|row| row.value.as_deref().unwrap_or(LIST_UNSET))
    };
    let name_width = widest(names().chain([LIST_HEADERS[0]]));
    let value_width = widest(values().chain([LIST_HEADERS[1]]));
```

In `src/settings/render.rs`, replace:

```rust
        format!("{:<name_w$}", LIST_HEADERS[0]),
        format!("{:<value_w$}", LIST_HEADERS[1]),
        LIST_HEADERS[2].to_owned(),
    ]);
    for r in rows {
        cells.push([
            format!("{:<name_w$}", r.name),
            format!("{:<value_w$}", value_of(r)),
            r.description.clone(),
```

with:

```rust
        align_left(LIST_HEADERS[0], name_width),
        align_left(LIST_HEADERS[1], value_width),
        LIST_HEADERS[2].to_owned(),
    ]);
    for ((row, name), value) in rows.iter().zip(names()).zip(values()) {
        cells.push([
            align_left(name, name_width),
            align_left(value, value_width),
            row.description.clone(),
```

In `src/tui/draw_modals/log_path.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme, wrap_line};
```

with:

```rust
use avandar_tui_kit::widgets::style::{Role, Theme, cell_width, wrap_line};
```

In `src/tui/draw_modals/log_path.rs`, replace:

```rust
    "› . ".chars().count() + num_files.to_string().len()
```

with:

```rust
    cell_width(&format!("› {num_files}. "))
```

- [ ] **Step 4: Let the color guard read the source the same way**

Replace all of `tests/color_boundary.rs` with:

```rust
//! Where brain names a color. Everything else names a role of the theme, so
//! that it reads on a light terminal too.

#[path = "support/production_source.rs"]
mod production_source;

use production_source::production_files;

/// The files that may: brain's look on a dark terminal, the colors only a task
/// has, what an agent is told its terminal looks like, and the escape codes of
/// what brain prints.
const COLOR_FILES: [&str; 4] = [
    "src/agent/pane.rs",
    "src/render/theme.rs",
    "src/tasks/render/style.rs",
    "src/theme.rs",
];

/// `Color::from` passes a color on and `Color::Reset` is the terminal's own.
fn names_a_color(line: &str) -> bool {
    line.split("Color::")
        .skip(1)
        .any(|rest| !rest.starts_with("from") && !rest.starts_with("Reset"))
}

#[test]
fn only_the_theme_and_the_tasks_own_colors_name_a_color() {
    let naming_a_color: Vec<String> = production_files()
        .into_iter()
        .filter(|file| file.code.lines().any(names_a_color))
        .map(|file| file.path)
        .collect();

    assert_eq!(naming_a_color, COLOR_FILES);
}
```


- [ ] **Step 5: Run the tests and see them pass**

```sh
cargo test --profile fast-test --test toolkit_boundary --test color_boundary
cargo test --profile fast-test --lib -- contacts project settings logs log_modals wide_letters
```

Expected: PASS.

- [ ] **Step 6: Update the documentation**

In `docs/architecture.md`, replace:

```markdown

### `contacts/` and `clean.rs`
```

with:

```markdown

### `columns.rs`
The columns of a table that brain prints: how wide the widest value is, and a
value with spaces after or before it. Widths are cells of the terminal, by the
toolkit's `cell_width`, so a name in wide letters keeps the next column in line.
The contacts, project, log and `config list` tables use it.

### `contacts/` and `clean.rs`
```

In `docs/architecture.md`, replace:

```markdown
- `nix` (`dir`, `event`, `fs`, `poll`, `signal`, `socket`, `user`): provides
  safe descriptor iteration, non-reaping `kqueue` process-exit observation
  (`event`), effective-UID checks (`user`), filesystem operations, nonblocking
```

with:

```markdown
- `nix` (`dir`, `fs`, `poll`, `signal`, `socket`, `user`): provides
  safe descriptor iteration, effective-UID checks, file operations, nonblocking
```

In `docs/decisions.md`, replace:

```markdown
surfaces. That controls value also selects the established filter policy:
case-insensitive word atoms for search, and one case-insensitive contiguous
substring for task palettes. Catalogs still decide row order, dynamic labels,
```

with:

```markdown
surfaces. They filter alike: every word that is typed must be in the row, in any
order and in any case. Catalogs still decide row order, dynamic labels,
```

In `docs/testing.md`, replace:

```markdown
  line asks nothing and leaves what was typed ahead to the shell.
```

with:

```markdown
  line asks nothing and leaves what was typed ahead to the shell.
- **What brain leaves to the toolkit.** `tests/toolkit_boundary.rs` reads the
  source and lists, for each job a toolkit part does, the files that may still do
  it themselves, with the reason. A second copy fails it by name. It also keeps
  the libraries under those parts out of brain's own dependencies. When a slice
  takes one of the listed files off, the list gets shorter in the same change.
```

In `docs/testing.md`, replace:

```markdown
| `tests/tui_state_aggregates_architecture.rs` | Focused-state seam: exact owner-body extraction pins private Context/Tasks/Brain/Shell/Services/Status representation and the `SyncEngineService` that groups the v2 engine, the sync routing, the pending legacy request, the binding source and its check deadline, the lease and the runner-restart memory under one `AppServices` field, including the six semantic AppServices effects, and App's exact eight-field composition. It rejects duplicate or flat App declarations across visibility forms. Outside `tui/state/`, direct or aliased representation access and single-owner App forwarding through transitively referenced transparent local bindings are forbidden; focused handlers/renderers and semantic aggregate surfaces are required. Synthetic fixtures cover alternate visibility, typed/parenthesized alias chains, lexical shadowing, dead bindings, and forwarding evasions without rejecting cross-owner mediation. |
```

with:

```markdown
| `tests/tui_state_aggregates_architecture.rs` | Focused-state seam: exact owner-body extraction pins private Context/Tasks/Brain/Shell/Services/Status representation and the `SyncEngineService` that groups the v2 engine, the sync routing, the pending legacy request, the binding source and its check deadline, the lease and the runner-restart memory under one `AppServices` field, including the six semantic AppServices effects, and App's exact eight-field composition. It rejects duplicate or flat App declarations across visibility forms. Outside `tui/state/`, direct or aliased representation access and single-owner App forwarding through transitively referenced transparent local bindings are forbidden; focused handlers/renderers and semantic aggregate surfaces are required. Synthetic fixtures cover alternate visibility, typed/parenthesized alias chains, lexical shadowing, dead bindings, and forwarding evasions without rejecting cross-owner mediation. |
| `tests/toolkit_boundary.rs` | Seam to the toolkit: per job (terminal modes, reading keys, pseudo-terminals, the clipboard, matching, the tree, counting characters, process groups) the exact files that may do it, and no dependency on a library that the toolkit brings. Comments and test modules do not count. |
```

- [ ] **Step 7: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add Cargo.toml Cargo.lock src tests docs
git commit -m "fix: measure printed columns in cells, and keep the toolkit's jobs in the toolkit (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 2: The guard about old modals goes

**Files:** Delete `tests/tui_overlay_architecture.rs`. Change `Cargo.toml`,
`Cargo.lock`.

It wants one host for the modals in `App`, and none of eight older slots there and
two in the search, which it knows by name. Six of these types are gone.
`tests/tui_state_aggregates_architecture` compares all fields of `App` with a fixed
list, so any slot beside the host fails it.

- [ ] **Step 1: See that the other guard catches a second slot**

```sh
perl -0pi -e 's/(\n    overlay: )/\n    second_overlay: Option<Overlay>,$1/' src/tui/mod.rs
perl -0pi -e 's/(\n        Self \{)/$1\n            second_overlay: None,/' src/tui/app_state/construct.rs
git diff --stat
cargo test --profile fast-test --test tui_state_aggregates_architecture
git checkout src/tui/mod.rs src/tui/app_state/construct.rs
```

Expected: one line added in each file, then FAIL with `App composition fields
drifted`.

- [ ] **Step 2: Delete the old guard and commit**

Delete `tests/tui_overlay_architecture.rs`.

```sh
grep -rn 'tui_overlay_architecture' src tests docs AGENTS.md
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add -A Cargo.toml Cargo.lock tests
git commit -m "test: drop a guard about modals that are gone (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

Expected: `grep` finds nothing outside `docs/superpowers/` and
`docs/code-walkthroughs/`, which are history.

### Task 3: Finish

**Files:** none, unless a check asks for a change.

[The inventory](../inventory/brain.md) lists where brain had each part before the
toolkit. Steps 1 to 4 check what became of it.

- [ ] **Step 1: The files that are gone**

```sh
for file in \
  src/agent/claude/session_registry.rs \
  src/agent/claude/transcript.rs \
  src/agent/codex/sessions.rs \
  src/agent/codex/sessions/tests.rs \
  src/agent/controller/exit.rs \
  src/agent/input.rs \
  src/agent/pi/sessions.rs \
  src/agent/pi/sessions/tests.rs \
  src/confirm.rs \
  src/picker/filter.rs \
  src/picker/haystack.rs \
  src/picker/nav.rs \
  src/picker/view.rs \
  src/pty_pane.rs \
  src/pty_pane/shutdown.rs \
  src/pty_pane/shutdown_tests.rs \
  src/pty_pane/tests.rs \
  src/render/oklab.rs \
  src/tasks/shortcuts/table.rs \
  src/tree/build.rs \
  src/tree/siblings.rs \
  src/tui/app_brain/launch/arrival.rs \
  src/tui/draw/error.rs \
  src/tui/draw/layout.rs \
  src/tui/draw_assignee.rs \
  src/tui/draw_help.rs \
  src/tui/draw_modals/capture_note.rs \
  src/tui/draw_modals/manual_session_rename.rs \
  src/tui/draw_modals/session_close.rs \
  src/tui/draw_modals/session_rename.rs \
  src/tui/draw_palette.rs \
  src/tui/palette/model.rs \
  src/tui/palette/model_tests.rs \
  src/tui/tests/input_wrap.rs \
  src/tui/tests/keymap_sections/alternate_scroll.rs \
  src/tui/tests/keymap_sections/brain_tab_cycles_and_links.rs \
  src/tui/tests/keymap_sections/brain_tab_selection.rs \
  src/tui/tests/keymap_sections/count_entry.rs \
  src/tui/tests/keymap_sections/count_lifecycle.rs \
  src/tui/tests/keymap_sections/empty_search.rs \
  src/tui/tests/keymap_sections/link_and_task_removal.rs \
  src/tui/tests/keymap_sections/palette_and_quit.rs \
  src/tui/tests/keymap_sections/search_command_delegation.rs \
  src/tui/tests/keymap_sections/search_exit_controls.rs \
  src/tui/tests/keymap_sections/search_input.rs \
  src/tui/tests/keymap_sections/view_shortcuts.rs \
  src/tui/tests/keymap_support.rs \
  src/tui/tests/palette_sections/row_numbering.rs \
  src/tui/tests/render_routing.rs \
  tests/clipboard.rs \
  tests/tui_overlay_architecture.rs
do
  test -e "$file" && echo "still there: $file"
done
```

Expected: nothing.

- [ ] **Step 2: The parts that brain keeps**

Read each file in the second column. It holds what the third column says and no
second copy of the part in the first.

| The toolkit has | In brain | What stays there |
| --- | --- | --- |
| The terminal guard | `src/full_screen.rs`, `src/tui/runtime/terminal.rs` | When brain takes the screen, its mouse step, and what it says without a terminal |
| Panes: the program, its keys, its picture, its end | `src/agent/pane.rs`, `src/tui/draw/brain_panel.rs`, `src/tui/app_brain/launch.rs` | An agent's variables and colors, "Starting…" and "unavailable", and the proof that an agent arrived |
| Agents: input, quoting, launch | `src/agent/reference.rs`, `src/agent/{claude,codex,opencode,pi}.rs`, `src/agent/frontend.rs` | brain's own arguments, hooks, skills, tool servers and trust |
| Agents: what can be resumed | `src/agent/evidence.rs`, `src/agent/opencode/session.rs`, `src/agent/pi/session_location.rs` | Where each agent keeps its sessions, and running the one command that lists them |
| Agents: controller and registry | `src/agent/controller/`, `src/agent/registry.rs`, `src/agent/registry/contract.rs` | Preparation, bundles, grants, readiness, and brain's record for each agent |
| Child processes | `src/child_process.rs`, `src/agent/command_probe.rs`, `src/agent/command_probe/`, `src/tui/share/worker.rs` | What brain does with a run that left something behind, the time across the stages of a probe, and the child it talks to line by line |
| Roles, colors, widths, wrapping | `src/render/theme.rs`, `src/theme.rs`, `src/tasks/render/style.rs`, `src/columns.rs` | brain's look on a dark terminal, the colors of a task, the codes of printed lines, printed columns |
| Splits, tabs, the modal host, the status line | `src/tui/draw/`, `src/tui/overlay/mod.rs`, `src/tui/state/shell.rs`, `src/tui/state/status.rs`, `src/tui/state/brain/sessions.rs` | Which views and modals there are, the saved side, and a tab's launch counter |
| Commands, palette, shortcuts, help, motions | `src/tui/palette/`, `src/tasks/shortcuts/`, `src/tui/keymap.rs`, `src/tui/keymap/`, `src/tui/draw/help.rs` | The commands, their words, when each applies, the keys, and who gets a key first |
| The fuzzy picker, quick-picks, the checklist, blocks of different heights | `src/picker/`, `src/tui/short_lists.rs`, `src/tui/log_lists.rs`, `src/personalization/checklist/`, `src/tui/draw/tasks_panel.rs` | What is listed, its order, what a digit does, the line for a new item, and how a task looks |
| The tree and the walker | `src/tree/`, `src/entry.rs` | Which folders are read, the kinds of files only brain knows, and the folder it does not go above |
| Dialogs: a question, a choice, a text, a form | `src/tui/confirmation.rs`, `src/tui/modal_state.rs`, `src/tui/draw_modals/`, `src/tui/task_removal/`, `src/tui/share/` | What is asked, and what an answer does |
| Logs, links, openers | `src/tui/logs_view.rs`, `src/tui/draw_sync_log.rs`, `src/logging/export.rs`, `src/tui/links.rs`, `src/open_target.rs` | Which lines a log shows, how a link is named, the iTerm2 tab, PDFs and the trash |
| The clipboard | `src/clipboard.rs` | The terminal's own way alone inside tmux, and the words |
| The debouncer, jobs, changes shown before they are saved | `src/sync/watch.rs`, `src/tui/task_mutation/` | Which paths count, the two lanes, the recovery list, and what a change looks like |

- [ ] **Step 3: What was never to move**

The roadmap moves none of these entries of the inventory, and they stay as they
are: the order of startup and shutdown and the tick's stages in
`src/tui/runtime/`, the one-instance lock in `src/tui/singleton.rs`, tabs that
close on a callback in `src/skill_session/`, background tabs that never take the
focus, lifecycle hooks, the session store and the default agent in `src/agent/`,
the small Markdown renderer in `src/tasks/render/markdown.rs`, the detached sync
process in `src/sync/current.rs`, the task filter's matcher in
`src/tui/state/tasks/filter.rs`, and the trait for shell actions in
`src/tui/shell.rs`.

- [ ] **Step 4: A test for every bug that is fixed**

| Bug in the inventory | Test |
| --- | --- |
| 2. No panic hook | `src/tui/runtime/terminal/tests.rs`: `a_crash_gives_the_terminal_back_before_its_message_prints` |
| 3. A paste submits at each line break | `src/agent/pane/tests.rs`: `a_paste_of_several_lines_arrives_as_one`; `src/tui/app_brain/tests/paste.rs`: `the_focused_agent_gets_a_paste_whole_and_nothing_is_submitted` |
| 4. `docs/decisions.md` tells what the code no longer does | No test, it is text: `m13-brain-guard` settled the mode, `m13-brain-agent-input` the pacing, Task 1 the filter |
| 5. The help's scroll limit ignores wrapping | `src/tui/app_brain/tests/help.rs`: `the_last_shortcut_can_be_reached_when_descriptions_wrap`, `going_up_from_past_the_end_moves_at_once` |
| 6. The log modal's `k` looks stuck after `G` | `src/tui/app_brain/tests/sync_log.rs`: `stepping_up_from_the_newest_line_moves_the_view` |
| 7. The footer names wrong keys | `src/tui/app_brain/tests/hints.rs`: `the_search_names_the_keys_that_move_its_highlight`; `src/tui/app_brain/tests/palette.rs`: `the_palette_names_the_keys_it_has_and_no_other` |
| 8. Widths mix characters and cells | `src/tui/app_brain/tests/width.rs`: `a_joined_emoji_is_drawn_as_its_first_person_and_stored_whole`, `the_task_search_cursor_stands_after_the_last_cell_of_a_wide_query`; and the three of Task 1 |

The first bug on that list, the wheel in iTerm2, is `m13-brain-mouse`.

```sh
cargo test --profile fast-test --lib -- \
  a_crash_gives_the_terminal_back_before_its_message_prints \
  a_paste_of_several_lines_arrives_as_one \
  the_focused_agent_gets_a_paste_whole_and_nothing_is_submitted \
  the_last_shortcut_can_be_reached_when_descriptions_wrap \
  going_up_from_past_the_end_moves_at_once \
  stepping_up_from_the_newest_line_moves_the_view \
  the_search_names_the_keys_that_move_its_highlight \
  the_palette_names_the_keys_it_has_and_no_other \
  a_joined_emoji_is_drawn_as_its_first_person_and_stored_whole \
  the_task_search_cursor_stands_after_the_last_cell_of_a_wide_query \
  a_name_in_wide_letters_keeps_the_columns_in_line \
  a_folder_in_wide_letters_keeps_the_columns_in_line \
  a_value_in_wide_letters_keeps_the_descriptions_in_line
```

Expected: PASS, and 13 tests. Fewer means that one was renamed: find it by its
file.

- [ ] **Step 5: Look for leftovers**

```sh
git grep -nE 'PtyPane|pty_pane|WorkerLane|ConfirmIntent|wrap_input|prompt_masked_input|oklab::' -- src tests ':!tests/fixtures'
cargo tree --edges normal --depth 1 | grep -E 'nucleo|tui-tree|tui-term|vt100|portable'
```

Expected: nothing from either.

- [ ] **Step 6: Run everything once**

```sh
cargo clippy --release --all-targets -- -D warnings
cargo test --profile fast-test
```

Expected: both succeed. Fix what they report, then run both again.

- [ ] **Step 7: See the tables**

In a throwaway workspace, in any terminal:

```sh
cargo run --release -- contacts add --name '山田太郎' --job Editor
cargo run --release -- contacts add --name Ada --job Editor
cargo run --release -- contacts list --pretty
```

Expected: `Editor` starts in the same column in both rows.

- [ ] **Step 8: Run the live matrices**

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
  --supported-dir "$SUPPORTED" --results "$RESULTS/toolkit-cleanup-m1.jsonl"
python3 -B scripts/check_m2_sessions.py --matrix all --brain target/release/brain \
  --lease-brain target/test-leases/fast-test/brain \
  --supported-dir "$SUPPORTED" --results "$RESULTS/toolkit-cleanup-m2.jsonl"
```

Expected: every case `PASS`. For one flaky case, `--cases <name>` runs it alone.

- [ ] **Step 9: Push**

```sh
git push -u origin HEAD
git log --oneline origin/main..HEAD
```

Expected: two commits, each with its version. The repository has no CI workflow,
so Steps 6 and 8 are the checks.

Landing means that brain's move to the toolkit is complete.
