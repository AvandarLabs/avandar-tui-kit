# `m13-brain-tree` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** The tree of the brain directory is the toolkit's, and it shows the same
reading of the disk as the search. A directory that cannot be read costs only
what is in it.

**Architecture:** `entry::scan` reads every bucket with the toolkit's `walk` and
answers the entries with the failures beside them. `ShellState` keeps the last
reading. The search shows what is in its scope and not hidden, the tree
everything below its root. `BrainTree` is the toolkit's `TreeState` with brain's
colors for each kind of file. brain takes its own keys first, Enter among them,
and leaves moving to the toolkit.

**Tech Stack:** Rust 1.88 (edition 2024), ratatui 0.30, crossterm 0.29,
`avandar-tui-kit` with `widgets`, `fuzzy` and `tree-walk`. `tui-tree-widget`
leaves the manifest.

**Repository:** `jpsyx/brain`, from `main`.

**Specs:** [`avandar-tui-widgets`, brain's adoption](../specs/avandar-tui-widgets.md#brain),
[the tree](../specs/avandar-tui-widgets.md#the-tree),
[roadmap, M13](../specs/roadmap.md#m13-brain),
[inventory](../inventory/brain.md).

---

## Before you start

`m13-brain-pickers` is on brain's `main`, and `m11-fuzzy-tree` is on the
toolkit's.

```sh
git fetch origin && git switch -c refactor/toolkit-tree origin/main
ls src/tree/build.rs src/tree/siblings.rs
grep -c 'FuzzyState' src/picker/mod.rs
```

Expected: the two files, and a number above `0`.

The checkout has no space in its path, no `CLAUDE_*`, `CODEX_HOME` or `BRAIN_*`
variable is set, and `markdown-to-pdf`, `rclone`, `node` and `python3` are on
`PATH`. brain's suite cannot pass without these.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| The search keeps its query and its highlight in `reload_entries` | `rg 'fn reload_entries' src/picker/mod.rs` | Give the reading to the search the way it takes one |
| The text of a highlighted task is lifted by `lift_highlighted_text` in `src/tui/draw/tasks_panel.rs` | `rg 'fn lift_highlighted' src` | Move the one there is to `src/render/theme.rs` |
| Every key of the tree has a row in `src/tasks/shortcuts/directory.rs` | `rg 'DIRECTORY_TREE' src/tasks/shortcuts` | Change the rows where they are |
| `TreeState` answers `ParentChosen` for Enter on its `../` row and highlights the directory it comes from after `set_root` | Task 2's test `going_up_highlights_the_directory_just_left` | Highlight it with `highlight_path` after `set_root` |

## Interfaces

### Consumes

From `avandar_tui_kit::widgets`:

```rust
WidgetsError                                             // names the path, and its source says why
tree::{walk, WalkSettings, WalkReport { entries, errors }, is_hidden_below, parent_within}
tree::TreeState::{new, root, set_root, replace_entries, reveal, collapse_all, highlighted_path, handle_key, apply, scroll_by, scroll_to_start, page_rows, to_widget_mut}
tree::{TreeEntry { path, is_directory, is_hidden, paint }, TreeSettings, TreeMotion, TreeOutcome}
command::{KeyChord, MotionTable}, style::{Theme, Role, Paint}
```

From `m13-brain-pickers`: `picker::App::{set_entries, reload_entries}`. From
`m13-brain-commands`: `tasks::shortcuts`. From `m13-brain-style`: `Theme`, the
roles and `render::tree_row_style`.

### Produces

```rust
// brain::entry
pub struct Scan { pub entries: Vec<Entry>, pub failures: Vec<WidgetsError> }
pub fn scan(brain: &Path, show_hidden: bool) -> Scan;
impl Bucket { pub const ALL: [Self; 5]; }

// brain::tree
pub(crate) struct BrainTree; // over TreeState
pub(crate) fn handle_tree_input(tree: &mut BrainTree, key: &KeyEvent) -> BrainDirEffect;

// brain::tui::state::ShellState
pub(crate) fn show_entries(&mut self, entries: Vec<Entry>);              // everything stays
pub(crate) fn refresh_entries(&mut self, entries: Vec<Entry>);           // every bucket, the query stays
pub(crate) fn show_scope(&mut self, scope: Option<Bucket>, entries: Vec<Entry>); // no query
pub(crate) fn visible_entries(&self) -> impl Iterator<Item = &Entry>;

// brain::render::theme
pub(crate) fn lift_highlighted_text(f: &mut Frame, theme: &Theme, area: Rect);
```

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/entry.rs` | change | One reading of every bucket, with what could not be read |
| `src/search/walk.rs`, `src/stats/files.rs` | change | The toolkit's rule for hidden names |
| `src/tui/search_view.rs`, `src/tui/tree_view.rs`, `src/tui/app_actions/`, `src/tui/app_state/construct.rs`, `src/tui/runtime/builder.rs`, `src/tui/event_loop/run.rs` | change | Who reads the disk, and when |
| `src/tui/state/shell.rs`, `src/tui/state/shell/tree.rs` | change | The kept reading, and what each view shows of it |
| `src/tree/mod.rs`, `input.rs`, `root.rs`, `kind.rs`, `view.rs` | change | brain's entries, keys, colors and places around the toolkit's tree |
| `src/tasks/shortcuts/directory.rs` | change | What the help says about three keys of the tree |
| `src/tree/build.rs`, `src/tree/siblings.rs` | delete | Replaced by `TreeState` |
| `src/picker/mod.rs`, `src/render/mod.rs`, `src/render/theme.rs`, `src/tui/draw/tasks_panel.rs` | change | One way to lift the highlighted row |
| `src/tree/tests.rs`, `src/tree/input/tests.rs`, `src/tree/view/tests.rs` | create | The parts of the tree |
| `src/tui/app_brain/tests/brain_directory_scan.rs`, `src/tui/app_brain/tests/tree.rs` | create | The whole app, with a brain directory on disk |
| `tests/entry_collect.rs`, `tests/tui_state_aggregates_architecture/support/constants.rs` | change | The new names and fields |
| `Cargo.toml`, `Cargo.lock` | change | The feature `tree-walk`, and no `tui-tree-widget` |
| 8 files in `docs/` | change | The same, in words |

## Rules for this slice

- Every commit bumps brain's version, as its `AGENTS.md` asks: the patch number.
- What a person did yesterday still works. What changes is in the list below, and
  each line has a test.
- Enter on a directory opens Finder, Space opens the directory in the tree, and
  Ctrl+Enter reveals. brain answers Enter before the toolkit sees it.
- The search never lists a dotted name. A `.git/` is read only while the tree
  shows hidden files.
- A bucket that does not exist is no failure and says nothing.
- A command acts on the whole path, never on what the row shows of it.
- brain's guards read the source and stop at a character literal that is not
  ASCII: write `"…"`, not `'…'`.
- Do not run `cargo fmt` over the repository. Format the files this plan creates.
- If the toolkit is wrong, the fix is a slice there. Never patch it from here.

What a person sees change:

- A directory that cannot be read costs only what is in it. The search and the
  tree list everything beside it, and the log names each path and why. The log
  also says how many entries were found, so an empty brain directory and one that
  could not be read differ.
- Everything that reads the disk does it once, for both views: a refresh, another
  scope, `Ctrl+E`, the hidden-files toggle, a delete, a new PDF. So `Ctrl+E` and
  `.` bring the search up to date as well, and its query stays.
- The search without a query lists the names of a bucket in order.
- The mark of the highlighted row is two columns wide, `› `. A name too long for
  the panel ends in `…`. The highlighted name has its brighter color and the band,
  and is bold only where its kind is. `../` is muted.
- `PgUp` and `PgDn` move by the rows on the screen, and `Alt+U` and `Alt+D` by
  half of them. Both moved ten rows.
- When the highlighted row is gone, after a delete or with its hidden files, the
  nearest one is highlighted. Nothing was.
- Enter on `../` highlights the directory it came from.
- Right and `l` on an open directory go to the first thing in it. They did
  nothing. `H` at the top goes to the first entry: `../` is Home.
- `.` with Alt or Ctrl does nothing.

### Task 1: Read the disk, with what could not be read

**Files:** Create `src/tui/app_brain/tests/brain_directory_scan.rs`. Change
`Cargo.toml`, `Cargo.lock`, `src/entry.rs`, `src/search/walk.rs`,
`src/stats/files.rs`, `src/tree/build.rs`, `src/tree/mod.rs`,
`src/tui/search_view.rs`, `src/tui/tree_view.rs`, `src/tui/app_actions/`,
`src/tui/state/shell.rs`, `src/tui/state/shell/tree.rs`,
`tests/entry_collect.rs`, 6 files in `docs/`.

- [ ] **Step 1: Write the failing tests**

Two of them close directories, one beside the other, and look for what is around
them in the search, in the tree and in the log.

Create `src/tui/app_brain/tests/brain_directory_scan.rs`:

```rust
//! What the search and the tree get from the disk.

use std::fs;

use super::colors::app;
use super::*;
use crate::logging::capture_logs;

fn projects(app: &App) -> PathBuf {
    app.context.workspace_root().join("projects")
}

/// The names the search has, in its order.
fn searched_names(app: &App) -> Vec<String> {
    let name = |path: &Path| path.file_name().unwrap().to_string_lossy().into_owned();
    let entries = app.shell.search_entries();
    entries.iter().map(|entry| name(&entry.path)).collect()
}

/// The lines of the log about a reading.
fn scans(logs: &[String]) -> Vec<&str> {
    let lines = logs.iter().map(String::as_str);
    lines
        .filter(|line| line.contains("brain directory scan"))
        .collect()
}

#[test]
fn an_empty_reading_and_a_failed_one_differ_in_the_log() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    fs::remove_dir_all(projects(&app)).unwrap();

    let logs = capture_logs(|| app.search_refresh());

    let scans = scans(&logs);
    assert_eq!(scans.len(), 1, "a missing bucket is no failure: {scans:?}");
    assert!(scans[0].contains("entries=0 unreadable=0"), "{scans:?}");
}

#[cfg(unix)]
mod closed_directories {
    use std::fs::Permissions;
    use std::os::unix::fs::PermissionsExt;

    use crossterm::event::KeyModifiers;

    use super::super::colors::frame;
    use super::super::keys::press;
    use super::*;

    /// A directory nobody may read, until it is dropped.
    struct Closed(PathBuf);

    impl Closed {
        fn new(path: PathBuf) -> Self {
            fs::create_dir_all(&path).unwrap();
            fs::write(path.join("inside.md"), "# inside").unwrap();
            fs::set_permissions(&path, Permissions::from_mode(0o000)).unwrap();
            Self(path)
        }
    }

    impl Drop for Closed {
        fn drop(&mut self) {
            let _ = fs::set_permissions(&self.0, Permissions::from_mode(0o700));
        }
    }

    #[test]
    fn a_closed_directory_costs_only_what_is_in_it() {
        let temporary = tempfile::tempdir().unwrap();
        let mut app = app(&temporary);
        let _closed = Closed::new(projects(&app).join("locked"));

        app.search_refresh();

        assert_eq!(searched_names(&app), ["locked", "plan.md"]);
        app.open_file_explorer();
        for code in [KeyCode::Right, KeyCode::End] {
            frame(&mut app);
            press(&mut app, code, KeyModifiers::NONE);
        }
        let last = app.shell.selected_tree_path();
        assert_eq!(last, Some(projects(&app).join("plan.md")));
    }

    #[test]
    fn the_log_names_every_closed_directory_and_why() {
        let temporary = tempfile::tempdir().unwrap();
        let mut app = app(&temporary);
        let closed = ["locked", "sealed"].map(|name| Closed::new(projects(&app).join(name)));

        let logs = capture_logs(|| app.search_refresh());

        let scans = scans(&logs);
        assert_eq!(scans.len(), 3, "{scans:?}");
        assert!(scans[0].contains("entries=3 unreadable=2"), "{scans:?}");
        for (line, directory) in scans[1..].iter().zip(&closed) {
            assert!(line.contains(&*directory.0.to_string_lossy()), "{line}");
            assert!(line.contains("Permission denied"), "{line}");
        }
    }
}
```

In `src/tui/app_brain/tests/mod.rs`, replace:

```rust

mod brain_directory_tree;
```

with:

```rust

mod brain_directory_scan;
mod brain_directory_tree;
```

- [ ] **Step 2: Watch them fail**

```sh
cargo test --profile fast-test --lib brain_directory_scan
```

Expected: FAIL, all 3. One closed directory leaves the search and the tree
without a single entry, and the log does not say which one it is.

- [ ] **Step 3: Move the pin and turn the walk on**

```sh
TOOLKIT_REV="$(git ls-remote https://github.com/AvandarLabs/avandar-tui-kit refs/heads/main | cut -f1)"
TOOLKIT_REV="$TOOLKIT_REV" perl -pi -e 's/(avandar-tui-kit", rev = ")[0-9a-f]{40}(".*"term"), /$1$ENV{TOOLKIT_REV}$2, "tree-walk", /' Cargo.toml
cargo update -p avandar-tui-kit
grep -c '"tree-walk"' Cargo.toml
```

Expected: `1`.

- [ ] **Step 4: Scan every bucket**

The entries come in the order of the names. A failure stands beside them and ends
nothing.

In `src/entry.rs`, replace:

```rust
//! Walk one or more root directories and collect entries (files + dirs).
//!
//! Hidden files (`.git`, `.DS_Store`, anything starting with `.`) are skipped
//! by default, matching the `fd .` default that the previous zsh helper relied
//! on; [`collect_with`] takes [`Hidden::Include`] for the one caller that asks
//! for them (the tree sub-view's hidden-files toggle). Each entry is tagged
//! with its `Bucket` so the picker can group results into Capture / Projects /
//! Areas / Resources sections.
```

with:

```rust
//! What is in the brain directory: one reading of every bucket, for the search
//! and the tree alike.
//!
//! A bucket that does not exist is skipped. What cannot be read costs only what
//! is in it, and is reported beside what could. Each entry carries its
//! [`Bucket`], which is how the search groups what it finds.
```

In `src/entry.rs`, replace:

```rust
use anyhow::{Context, Result};
use walkdir::{DirEntry, WalkDir};
```

with:

```rust
use avandar_tui_kit::widgets::WidgetsError;
use avandar_tui_kit::widgets::tree::{WalkSettings, walk};
```

In `src/entry.rs`, replace:

```rust
impl Bucket {
```

with:

```rust
impl Bucket {
    /// Every bucket, in the order the search shows them.
    pub const ALL: [Self; 5] = [
        Self::Capture,
        Self::Projects,
        Self::Areas,
        Self::Resources,
        Self::Archive,
    ];

```

In `src/entry.rs`, replace:

```rust
    /// `walkdir` already knows, so consumers (the tree, the picker's palette
    /// context) never need a syscall to ask.
    pub is_dir: bool,
    /// Whether the entry is out of sight: any path component below the walk
    /// root is a dotted name. Recorded alongside `is_dir` so a consumer that
    /// renders or filters a hidden entry never has to re-split the path.
```

with:

```rust
    /// the answer is known, so nobody asks the disk again.
    pub is_dir: bool,
    /// Whether any part of the path below its bucket is a dotted name.
```

In `src/entry.rs`, replace:

```rust
/// Whether a walk descends into dotted names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hidden {
    Skip,
    Include,
}

impl Hidden {
    /// The walk mode a "show hidden files" choice asks for.
    ///
    /// The one place the choice becomes a walk mode, so the startup config
    /// value and the palette toggle cannot disagree about what it means.
    #[must_use]
    pub const fn for_show_hidden(show_hidden: bool) -> Self {
        if show_hidden {
            Self::Include
        } else {
            Self::Skip
        }
    }
}

/// Collect pickable entries under each root, skipping dotted names.
///
/// `brain` is the absolute path to `~/brain`, used to rewrite paths into
/// `~/brain/...` form. `roots` pairs each root directory with the bucket
/// label to apply to entries found there. Missing roots are silently skipped.
pub fn collect(brain: &Path, roots: &[(Bucket, PathBuf)]) -> Result<Vec<Entry>> {
    collect_with(brain, roots, Hidden::Skip)
}

/// Collect pickable entries under each root, choosing whether the walk
/// descends into dotted names.
///
/// [`Hidden::Include`] widens the walk rather than changing what [`collect`]
/// means: the search picker must keep excluding dotted names exactly as
/// before, and only the tree sub-view asks for them. Whichever mode is used,
/// `is_hidden` says whether an entry is one of the dotted ones.
pub fn collect_with(
    brain: &Path,
    roots: &[(Bucket, PathBuf)],
    hidden: Hidden,
) -> Result<Vec<Entry>> {
    let mut out: Vec<Entry> = Vec::new();
    for (bucket, root) in roots {
        if !root.exists() {
            continue;
        }
        for entry in WalkDir::new(root)
            .into_iter()
            .filter_entry(|e| hidden == Hidden::Include || !is_dotted(e))
        {
            let entry = entry.with_context(|| format!("walking {}", root.display()))?;
            // Skip the root itself; it's not pickable.
            if entry.depth() == 0 {
                continue;
            }
            let display = display_path(brain, entry.path());
            let is_dir = entry.file_type().is_dir();
            let is_hidden = hidden_below(root, entry.path());
            out.push(Entry {
                path: entry.into_path(),
                display,
                bucket: *bucket,
                is_dir,
                is_hidden,
            });
        }
    }
    Ok(out)
}

fn is_dotted(e: &DirEntry) -> bool {
    e.depth() > 0 && e.file_name().to_str().is_some_and(|n| n.starts_with('.'))
}

/// Whether `path` is out of sight below `root`: **any** component under `root`
/// starts with a `.`.
///
/// Not only the final segment. A `notes.md` inside `.obsidian/` is not visible
/// content either, and hiding the dotted directory while keeping the file
/// would put the contents straight back on screen, because the tree
/// synthesizes the directories its entries nest under.
#[must_use]
pub(crate) fn hidden_below(root: &Path, path: &Path) -> bool {
    path.strip_prefix(root).is_ok_and(|relative| {
        relative.components().any(|component| {
            component
                .as_os_str()
                .to_str()
                .is_some_and(|name| name.starts_with('.'))
        })
    })
```

with:

```rust
/// Everything that could be read, and what could not.
#[derive(Debug, Default)]
pub struct Scan {
    /// Bucket by bucket, each in the order of the names.
    pub entries: Vec<Entry>,
    /// One for each path that could not be read. It names the path, and its
    /// source says why.
    pub failures: Vec<WidgetsError>,
}

/// Reads every bucket under `brain`, the absolute path of the brain directory.
///
/// Dotted names, and what is below them, are read only with `show_hidden`, and
/// marked. That keeps a `.git` out of the way until someone asks for it.
#[must_use]
pub fn scan(brain: &Path, show_hidden: bool) -> Scan {
    let settings = WalkSettings::default().with_hidden(show_hidden);
    let mut scan = Scan::default();
    for bucket in Bucket::ALL {
        let report = walk(&[brain.join(bucket.dir_name())], &settings);
        scan.failures.extend(report.errors);
        scan.entries
            .extend(report.entries.into_iter().map(|entry| Entry {
                display: display_path(brain, &entry.path),
                path: entry.path,
                bucket,
                is_dir: entry.is_directory,
                is_hidden: entry.is_hidden,
            }));
    }
    scan
```

In `src/entry.rs`, replace:

```rust
        for bucket in [
            Bucket::Capture,
            Bucket::Projects,
            Bucket::Areas,
            Bucket::Resources,
            Bucket::Archive,
        ] {
```

with:

```rust
        for bucket in Bucket::ALL {
```

In `src/entry.rs`, replace:

```rust
    fn bucket_display_order_is_capture_projects_areas_resources_archive() {
        // The picker relies on this ordering (derived `Ord`) to group
        // sections Capture → P → A → R → Archive. Capture leads because it is
        // the unprocessed in-basket the user just dumped into; Archive trails
        // because it is retired material.
        let mut order = [
            Bucket::Archive,
            Bucket::Resources,
            Bucket::Projects,
            Bucket::Areas,
            Bucket::Capture,
        ];
        order.sort_unstable();
        assert_eq!(
            order,
            [
                Bucket::Capture,
                Bucket::Projects,
                Bucket::Areas,
                Bucket::Resources,
                Bucket::Archive
            ]
        );
    }

    #[test]
    fn collect_records_whether_each_entry_is_a_directory() {
        let temp = tempfile::tempdir().expect("temp dir");
        let brain = temp.path();
        let projects = brain.join("projects");
        std::fs::create_dir_all(projects.join("atlas")).expect("create nested dir");
        std::fs::write(projects.join("atlas/plan.md"), "# plan").expect("write file");

        let entries = collect(brain, &[(Bucket::Projects, projects)]).expect("collect");

        let dir = entries
            .iter()
            .find(|e| e.path.ends_with("atlas"))
            .expect("the atlas directory is collected");
        let file = entries
            .iter()
            .find(|e| e.path.ends_with("plan.md"))
            .expect("the plan file is collected");

        assert!(dir.is_dir, "a directory entry must be marked as one");
        assert!(
            !file.is_dir,
            "a file entry must not be marked as a directory"
        );
    }

    #[test]
    fn collect_marks_nothing_hidden_because_the_walk_already_filtered_dotted_names() {
        // `is_hidden` exists for consumers that style a hidden row; recording
        // it during the walk keeps it in step with the filter above it. The
        // pairing is the invariant worth pinning: if the filter ever loosened
        // without the flag being set, a dotted name would render as ordinary
        // content.
        let temp = tempfile::tempdir().expect("temp dir");
        let brain = temp.path();
        let projects = brain.join("projects");
        std::fs::create_dir_all(&projects).expect("create the bucket dir");
        std::fs::write(projects.join("plan.md"), "# plan").expect("write file");
        std::fs::write(projects.join(".secret.md"), "shh").expect("write dotfile");

        let entries = collect(brain, &[(Bucket::Projects, projects)]).expect("collect");

        assert!(!entries.is_empty(), "the visible file must be collected");
        for entry in &entries {
            assert!(
                !entry.is_hidden,
                "{} was emitted as hidden",
                entry.path.display()
            );
        }
    }

    #[test]
    fn including_hidden_names_collects_them_and_marks_them_hidden() {
        // The tree's hidden-files toggle: the dotted names come back, and each
        // one says it is hidden so the row can be dimmed and filtered.
        let temp = tempfile::tempdir().expect("temp dir");
        let brain = temp.path();
        let projects = brain.join("projects");
        std::fs::create_dir_all(&projects).expect("create the bucket dir");
        std::fs::write(projects.join("plan.md"), "# plan").expect("write file");
        std::fs::write(projects.join(".secret.md"), "shh").expect("write dotfile");

        let roots = [(Bucket::Projects, projects)];
        let entries = collect_with(brain, &roots, Hidden::Include).expect("collect");

        let secret = entries
            .iter()
            .find(|entry| entry.path.ends_with(".secret.md"))
            .expect("the dotfile is collected");
        assert!(secret.is_hidden);
        let plan = entries
            .iter()
            .find(|entry| entry.path.ends_with("plan.md"))
            .expect("the visible file is still collected");
        assert!(!plan.is_hidden);

        assert!(
            collect(brain, &roots)
                .expect("collect")
                .iter()
                .all(|entry| !entry.path.ends_with(".secret.md")),
            "the default walk must keep excluding dotted names"
        );
    }

    #[test]
    fn an_entry_inside_a_dotted_directory_is_hidden_too() {
        // A visible name in a dotted directory is not visible content: read
        // off the final segment alone, `notes.md` would be an ordinary row and
        // would drag `.obsidian/` back into the tree as its parent.
        let temp = tempfile::tempdir().expect("temp dir");
        let brain = temp.path();
        let projects = brain.join("projects");
        std::fs::create_dir_all(projects.join(".obsidian")).expect("create the dotted dir");
        std::fs::write(projects.join(".obsidian/notes.md"), "x").expect("write file");

        let entries =
            collect_with(brain, &[(Bucket::Projects, projects)], Hidden::Include).expect("collect");

        let nested = entries
            .iter()
            .find(|entry| entry.path.ends_with("notes.md"))
            .expect("the nested file is collected");
        assert!(nested.is_hidden);
    }

    #[test]
    fn hidden_below_reads_every_component_under_the_walk_root() {
        let root = Path::new("/brain/projects");

        assert!(!hidden_below(
            root,
            Path::new("/brain/projects/atlas/plan.md")
        ));
        assert!(hidden_below(root, Path::new("/brain/projects/.secret.md")));
        assert!(hidden_below(
            root,
            Path::new("/brain/projects/.obsidian/notes.md")
        ));
        // A dotted *root* is the directory the caller asked to walk, so it does
        // not make everything inside it hidden.
        assert!(!hidden_below(
            Path::new("/brain/projects/.obsidian"),
            Path::new("/brain/projects/.obsidian/notes.md")
        ));
        assert!(!hidden_below(root, Path::new("/etc/passwd")));
    }

    #[test]
    fn the_walk_mode_follows_the_show_hidden_choice() {
        assert_eq!(Hidden::for_show_hidden(true), Hidden::Include);
        assert_eq!(Hidden::for_show_hidden(false), Hidden::Skip);
```

with:

```rust
    fn the_buckets_are_listed_in_the_order_the_search_shows_them() {
        // Capture leads because it is the in-basket, and Archive trails because
        // it is retired material. The search groups by the derived `Ord`.
        assert!(Bucket::ALL.is_sorted());
        assert_eq!(Bucket::ALL[0], Bucket::Capture);
        assert_eq!(Bucket::ALL[4], Bucket::Archive);
```

In `src/search/walk.rs`, replace:

```rust
//! skipping dotted names (the rule `entry::hidden_below` keeps for the
```

with:

```rust
//! skipping dotted names (the rule `is_hidden_below` keeps for the
```

In `src/search/walk.rs`, replace:

```rust

use walkdir::WalkDir;
```

with:

```rust

use avandar_tui_kit::widgets::tree::is_hidden_below;
use walkdir::WalkDir;
```

In `src/search/walk.rs`, replace:

```rust
        .filter_entry(|entry| !crate::entry::hidden_below(&place, entry.path()))
```

with:

```rust
        .filter_entry(|entry| !is_hidden_below(entry.path(), &place))
```

In `src/stats/files.rs`, replace:

```rust
//! (`entry::hidden_below`) and visits at most `WALK_LIMIT` entries, so a huge
```

with:

```rust
//! (`is_hidden_below`) and visits at most `WALK_LIMIT` entries, so a huge
```

In `src/stats/files.rs`, replace:

```rust
use serde::Serialize;
```

with:

```rust
use serde::Serialize;
use avandar_tui_kit::widgets::tree::is_hidden_below;
```

In `src/stats/files.rs`, replace:

```rust
        .filter_entry(|entry| !crate::entry::hidden_below(directory, entry.path()))
```

with:

```rust
        .filter_entry(|entry| !is_hidden_below(entry.path(), directory))
```

In `tests/entry_collect.rs`, replace:

```rust
//! Integration coverage for `entry::collect` against a real directory tree.
//!
//! `collect` is the one place `brain` touches the filesystem in bulk, so we
//! exercise it through real temp dirs rather than mocking walkdir: hidden
```

with:

```rust
//! Integration coverage for `entry::scan` against a real directory tree.
//!
//! `scan` is where the search and the tree get everything they show, so we
//! exercise it through real temp dirs: hidden
```

In `tests/entry_collect.rs`, replace:

```rust
use brain::entry::{self, Bucket, Hidden};
```

with:

```rust
use brain::entry::{self, Bucket};
```

In `tests/entry_collect.rs`, replace:

```rust
    let roots = vec![
        (Bucket::Projects, brain.join("projects")),
        (Bucket::Areas, brain.join("areas")),
        (Bucket::Resources, brain.join("resources")),
    ];
    let entries = entry::collect(&brain, &roots).unwrap();
```

with:

```rust
    let entries = entry::scan(&brain, false).entries;
```

In `tests/entry_collect.rs`, replace:

```rust
    let roots = vec![(Bucket::Projects, brain.join("projects"))];
    let entries = entry::collect(&brain, &roots).unwrap();
```

with:

```rust
    let entries = entry::scan(&brain, false).entries;
```

In `tests/entry_collect.rs`, replace:

```rust
    let roots = vec![(Bucket::Projects, brain.join("projects"))];
    let ds = displays(&entry::collect(&brain, &roots).unwrap());
```

with:

```rust
    let ds = displays(&entry::scan(&brain, false).entries);
```

In `tests/entry_collect.rs`, replace:

```rust
    let roots = vec![(Bucket::Projects, brain.join("projects"))];
    let entries = entry::collect_with(&brain, &roots, Hidden::Include).unwrap();
```

with:

```rust
    let entries = entry::scan(&brain, true).entries;
```

In `tests/entry_collect.rs`, replace:

```rust
    let roots = vec![(Bucket::Projects, projects.clone())];
    let entries = entry::collect(&brain, &roots).unwrap();
```

with:

```rust
    let entries = entry::scan(&brain, false).entries;
```

In `tests/entry_collect.rs`, replace:

```rust
    let roots = vec![
        (Bucket::Projects, brain.join("projects")),
        (Bucket::Areas, brain.join("does-not-exist")),
    ];
    // No error despite the missing root; we just get the projects entries.
    let entries = entry::collect(&brain, &roots).unwrap();
    assert!(entries.iter().all(|e| e.bucket == Bucket::Projects));
    assert!(!entries.is_empty());
```

with:

```rust
    // `make_brain` leaves the archive out, and that is no failure.
    let scan = entry::scan(&brain, false);
    assert!(scan.failures.is_empty(), "{:?}", scan.failures);
    let entries = scan.entries;
    assert!(entries.iter().all(|e| e.bucket == Bucket::Projects));
    assert!(!entries.is_empty());
}

#[test]
fn the_entries_of_a_bucket_come_in_the_order_of_their_names() {
    let tmp = tempfile::TempDir::new().unwrap();
    let (_home, brain) = make_brain(tmp.path());
    for file in ["b.md", "a/z.md", "a/c.md"] {
        touch(&brain.join("projects").join(file));
    }

    let expected = ["a", "a/c.md", "a/z.md", "b.md"];
    let expected = expected.map(|name| format!("~/brain/projects/{name}"));
    assert_eq!(displays(&entry::scan(&brain, false).entries), expected);
```

In `tests/entry_collect.rs`, replace:

```rust
    let roots = vec![(Bucket::Capture, brain.join("capture"))];
    let entries = entry::collect(&brain, &roots).unwrap();
```

with:

```rust
    let entries = entry::scan(&brain, false).entries;
```

- [ ] **Step 5: Say in the log what was found and what was not**

In `src/tui/search_view.rs`, replace:

```rust
use crate::entry::{self, Bucket};
```

with:

```rust
use crate::entry::{self, Bucket, Entry};
```

In `src/tui/search_view.rs`, replace:

```rust
    /// Re-walk `roots` into the search picker, clearing the query (a scope
    /// switch from the command palette).
    ///
    /// One walk feeds both sub-views, as a refresh does: the rescope rows are
    /// palette rows and `Ctrl+P` works from the tree, so a rescope with the
    /// tree in front has to move the tree to the new scope too.
    pub(crate) fn search_rescope(&mut self, roots: &[(Bucket, std::path::PathBuf)]) {
        match entry::collect(self.context.workspace_root(), roots) {
            Ok(entries) => {
                self.shell.replace_search_entries(&entries);
                self.resync_brain_dir_tree();
            }
            Err(error) => crate::logging::log(format!(
                "brain directory rescope walk failed error={}",
                crate::logging::format_error_chain(error.as_ref())
            )),
        }
    }

    /// Re-walk the full bucket set into the brain-directory view, keeping the
    /// query (`Ctrl-R`, or after a PDF is created / an entry is trashed).
    ///
    /// One walk feeds both sub-views, through the same `resync_tree` a
    /// rescope uses: a refresh must not leave the search sub-view holding a
    /// deleted entry, nor the tree rooted in a scope the picker has left.
    pub(crate) fn search_refresh(&mut self) {
        match entry::collect(
            self.context.workspace_root(),
            &all_bucket_roots(self.context.workspace_root()),
        ) {
            Ok(entries) => {
                self.shell.reload_search_entries(&entries);
                self.resync_brain_dir_tree();
            }
            Err(error) => crate::logging::log(format!(
                "brain directory refresh walk failed error={}",
                crate::logging::format_error_chain(error.as_ref())
            )),
        }
```

with:

```rust
    /// Shows `scope` in the brain directory, or every bucket, without the query
    /// (a scope switch from the command palette).
    pub(crate) fn search_rescope(&mut self, scope: Option<Bucket>) {
        let mut entries = scan_brain_dir(self.context.workspace_root(), false);
        entries.retain(|entry| scope.is_none_or(|bucket| entry.bucket == bucket));
        self.shell.replace_search_entries(&entries);
        self.resync_brain_dir_tree();
    }

    /// Reads the brain directory again and shows every bucket, keeping the query
    /// (`Ctrl-R`, or after a PDF is created / an entry is trashed).
    pub(crate) fn search_refresh(&mut self) {
        let entries = scan_brain_dir(self.context.workspace_root(), false);
        self.shell.reload_search_entries(&entries);
        self.resync_brain_dir_tree();
```

In `src/tui/search_view.rs`, replace:

```rust
pub(crate) fn all_bucket_roots(brain_root: &Path) -> Vec<(Bucket, std::path::PathBuf)> {
    [
        Bucket::Capture,
        Bucket::Projects,
        Bucket::Areas,
        Bucket::Resources,
        Bucket::Archive,
    ]
    .into_iter()
    .map(|bucket| (bucket, brain_root.join(bucket.dir_name())))
    .collect()
}

pub(crate) fn single_bucket_root(
    brain_root: &Path,
    bucket: Bucket,
) -> Vec<(Bucket, std::path::PathBuf)> {
    vec![(bucket, brain_root.join(bucket.dir_name()))]
```

with:

```rust
/// Reads the brain directory. The log says how much there is and names every
/// path that could not be read, so an empty directory and a closed one differ.
pub(crate) fn scan_brain_dir(brain_root: &Path, show_hidden: bool) -> Vec<Entry> {
    let scan = entry::scan(brain_root, show_hidden);
    crate::logging::log(format!(
        "brain directory scan entries={} unreadable={}",
        scan.entries.len(),
        scan.failures.len()
    ));
    for failure in &scan.failures {
        crate::logging::log(format!(
            "brain directory scan failed error={}",
            crate::logging::format_error_chain(failure)
        ));
    }
    scan.entries
```

In `src/tui/search_view.rs`, replace:

```rust
    let entries = match entry::collect(brain_root, &all_bucket_roots(brain_root)) {
        Ok(entries) => entries,
        Err(error) => {
            crate::logging::log(format!(
                "brain directory initial walk failed error={}",
                crate::logging::format_error_chain(error.as_ref())
            ));
            Vec::new()
        }
    };
    picker::App::new(&entries, "")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn global_search_covers_the_capture_in_basket_and_every_para_bucket() {
        // `capture/` is searchable like any other bucket: the user dumps notes
        // and files there and needs to find them again before they are filed.
        let roots = all_bucket_roots(Path::new("/brain"));

        assert_eq!(
            roots,
            vec![
                (Bucket::Capture, std::path::PathBuf::from("/brain/capture")),
                (
                    Bucket::Projects,
                    std::path::PathBuf::from("/brain/projects")
                ),
                (Bucket::Areas, std::path::PathBuf::from("/brain/areas")),
                (
                    Bucket::Resources,
                    std::path::PathBuf::from("/brain/resources")
                ),
                (Bucket::Archive, std::path::PathBuf::from("/brain/archive")),
            ]
        );
    }

    #[test]
    fn rescoping_to_capture_walks_only_the_capture_directory() {
        assert_eq!(
            single_bucket_root(Path::new("/brain"), Bucket::Capture),
            vec![(Bucket::Capture, std::path::PathBuf::from("/brain/capture"))]
        );
    }
}
```

with:

```rust
    picker::App::new(&scan_brain_dir(brain_root, false), "")
}
```

In `src/tui/tree_view.rs`, replace:

```rust
use crate::tui::search_view::all_bucket_roots;
```

with:

```rust
use crate::tui::search_view::scan_brain_dir;
```

In `src/tui/tree_view.rs`, replace:

```rust
        let root = self.context.workspace_root();
        match crate::entry::collect_with(
            root,
            &all_bucket_roots(root),
            self.shell.tree_hidden_mode(),
        ) {
            Ok(entries) => entries,
            Err(error) => {
                crate::logging::log(format!(
                    "brain directory tree walk failed error={}",
                    crate::logging::format_error_chain(error.as_ref())
                ));
                Vec::new()
            }
        }
```

with:

```rust
        scan_brain_dir(self.context.workspace_root(), self.shell.tree_show_hidden())
```

In `src/tui/app_actions/global.rs`, delete:

```rust
use crate::tui::search_view::{all_bucket_roots, single_bucket_root};
```

In `src/tui/app_actions/global.rs`, replace:

```rust
        let root = self.context.workspace_root().to_path_buf();
        let roots =
            bucket.map_or_else(|| all_bucket_roots(&root), |b| single_bucket_root(&root, b));
        self.search_rescope(&roots);
```

with:

```rust
        self.search_rescope(bucket);
```

In `src/tui/app_actions/targets.rs`, replace:

```rust
        let entries = crate::entry::collect(root, &crate::tui::search_view::all_bucket_roots(root))
            .unwrap_or_default();
```

with:

```rust
        let entries = crate::tui::search_view::scan_brain_dir(root, false);
```

In `src/tui/state/shell.rs`, replace:

```rust
        assert_eq!(state.tree_hidden_mode(), crate::entry::Hidden::Skip);

        state.set_tree_show_hidden(true);
        assert_eq!(
            state.tree_hidden_mode(),
            crate::entry::Hidden::Include,
            "the walk mode follows the choice, so a re-walk brings the rows"
        );
```

with:

```rust

        state.set_tree_show_hidden(true);
```

In `src/tui/state/shell/tree.rs`, delete:

```rust
    }

    /// The walk mode the tree's current choice asks for.
    pub(crate) const fn tree_hidden_mode(&self) -> crate::entry::Hidden {
        crate::entry::Hidden::for_show_hidden(self.tree.show_hidden())
```

In `src/tree/build.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::Theme;
```

with:

```rust
use avandar_tui_kit::widgets::style::Theme;
use avandar_tui_kit::widgets::tree::is_hidden_below;
```

In `src/tree/build.rs`, replace:

```rust
/// `entry::collect` skips each walk root, so a bucket directory has no `Entry`
```

with:

```rust
/// `entry::scan` skips each bucket, so a bucket directory has no `Entry`
```

In `src/tree/build.rs`, replace:

```rust
                        hidden: crate::entry::hidden_below(root, current),
```

with:

```rust
                        hidden: is_hidden_below(current, root),
```

In `src/tree/build.rs`, replace:

```rust
        let is_hidden = crate::entry::hidden_below(Path::new("/brain"), &path);
```

with:

```rust
        let is_hidden = is_hidden_below(&path, Path::new("/brain"));
```

In `src/tree/build.rs`, replace:

```rust
        // `entry::collect` skips each walk root, so there is no Entry for
```

with:

```rust
        // `entry::scan` skips each bucket, so there is no Entry for
```

In `src/tree/mod.rs`, replace:

```rust
        // `entry::collect` skips each walk root, so the bucket directory has
```

with:

```rust
        // `entry::scan` skips each bucket, so the bucket directory has
```

- [ ] **Step 6: Watch them pass**

```sh
cargo test --profile fast-test --lib -- brain_directory_scan entry:: search:: stats:: tree:: search_view command_targets
cargo test --profile fast-test --test entry_collect
```

Expected: PASS.

- [ ] **Step 7: Bring the docs along**

In `docs/README.md`, replace:

```markdown
  entry.rs       — Bucket + Entry; walkdir collection with hidden filter
```

with:

```markdown
  entry.rs       : Bucket + Entry, and the one reading of the brain directory
```

In `docs/README.md`, replace:

```markdown
  entry_collect.rs   — entry::collect against real temp dir trees
```

with:

```markdown
  entry_collect.rs   : entry::scan against real temp dir trees
```

In `docs/architecture.md`, replace:

```markdown
      ├─→ build_search(brain_root)            (entry::collect over all buckets → picker::App)
```

with:

```markdown
      ├─→ build_search(brain_root)            (entry::scan → picker::App)
```

In `docs/architecture.md`, replace:

```markdown
`collect()` walks each root with `walkdir`, skips hidden files
(`.`-prefixed) and the root itself, and tags every entry with its bucket,
whether it is a directory, and whether it is hidden.
`is_dir` is recorded during the walk, where
`walkdir` already knows it, so neither the tree builder nor the picker's
palette context needs a per-selection `is_file()` syscall. `is_hidden` rides
along with it so a consumer that styles or filters a hidden row never
re-splits the path; `hidden_below` is that one rule — **any** component below
the walk root starting with a `.`, not just the final segment, so a plain name
inside a dotted directory is hidden too. `collect_with(…, Hidden::Include)` is
the same walk without the prune, for the tree's hidden-files toggle; plain
`collect` (`Hidden::Skip`) is unchanged and is what the search picker always
uses. Missing roots are silently skipped.
```

with:

```markdown
`scan` reads each bucket below the brain root with the toolkit's `walk`, in the
order of the names, and answers a `Scan`: the entries, and a failure for each
path that could not be read. A directory that is closed to brain costs what is in
it and nothing else. `tui::search_view::scan_brain_dir` writes how many entries
and failures there were into the log, and each path with its reason, so an empty
brain directory and an unreadable one can be told apart. A bucket that does not
exist is skipped and is no failure.

An entry says whether it is a directory and whether it is hidden, because the
walk knows both. Neither the tree nor the picker asks the disk again. **Hidden**
means that any component below the bucket starts with a `.`, not only the last
one: a plain name in a dotted directory is hidden too. It is the toolkit's rule,
`is_hidden_below`, and `search/` and `stats/` use the same one. `scan(brain,
false)` leaves hidden names out, `scan(brain, true)` marks them.
```

In `docs/architecture.md`, replace:

```markdown
the dotted-name rule from `entry::hidden_below`, `.md`, `.txt`, and `.csv`
```

with:

```markdown
the toolkit's `is_hidden_below` for dotted names, `.md`, `.txt`, and `.csv`
```

In `docs/architecture.md`, replace:

```markdown
  ancestors, which have no `Entry`, take their own flag from
  `entry::hidden_below`, the same rule the walk uses. Also `identifier_path` /
```

with:

```markdown
  ancestors, which have no `Entry`, take their own flag from the toolkit's
  `is_hidden_below`, the same rule the walk uses. Also `identifier_path` /
```

In `docs/architecture.md`, replace:

```markdown
`files` holds the bounded walks: notes per bucket under `entry::hidden_below`'s
```

with:

```markdown
`files` holds the bounded walks: notes per bucket under the toolkit's `is_hidden_below`
```

In `docs/architecture.md`, replace:

```markdown
- `avandar-tui-kit` (`term`, `pty`, `agent`, `resume-evidence`, `widgets`): borrows the
  terminal and gives it back, also after a crash, runs each agent in a pane, knows how
  each agent is started and typed to and which of its sessions can be resumed, and holds
  the parts of the screen that are not about brain: roles, widths and wrapping. It is
  built on ratatui and
  crossterm in the versions brain already uses, so it adds no second copy of
```

with:

```markdown
- `avandar-tui-kit` (`term`, `tree-walk`, `fuzzy`, `pty`, `agent`, `resume-evidence`,
  `widgets`): borrows the terminal and gives it back, also after a crash, reads
  directories, matches names, runs each agent in a pane, knows how each agent is
  started and typed to and which of its sessions can be resumed, and holds the parts
  of the screen that are not about brain: roles, widths and wrapping. It is built on
  ratatui and crossterm in the versions brain already uses, so it adds no second copy of
```

In `docs/data-model.md`, replace:

```markdown
`collect(brain, roots)` produces these by walking each `(Bucket, root)`
pair with `walkdir`:

- **Hidden files are skipped** — any path component starting with `.`
  (`.git`, `.DS_Store`, dotfiles). This mirrors the old `fd .` default.
  `collect_with(brain, roots, Hidden::Include)` is the same walk with the
  prune removed, for the tree sub-view's hidden-files toggle; `collect` is
  `Hidden::Skip` and is what the search picker always uses.
- **The root itself is skipped** (`depth() == 0`); only its contents are
  pickable.
```

with:

```markdown
`scan(brain, show_hidden)` produces these. It reads every bucket with the
toolkit's `walk` and answers a `Scan { entries, failures }`:

- **Hidden files are left out** unless `show_hidden` asks for them: `.git`,
  `.DS_Store`, dotfiles, and everything below a dotted directory.
- **What cannot be read is a failure, not an end.** Each failure names the path
  and the reason, and the entries hold everything else.
- **A bucket itself is no entry**; only its contents are pickable.
```

In `docs/data-model.md`, replace:

```markdown
- **Missing roots are silently skipped**, so a brain without an `areas/`
  dir doesn't error.
- **Nothing in `capture/` is normalized.** The in-basket is walked verbatim:
```

with:

```markdown
- **Missing buckets are silently skipped**, so a brain without an `areas/`
  dir doesn't error.
- **Entries come in the order of their names**, a directory before what is in
  it, so the search without a query is sorted.
- **Nothing in `capture/` is normalized.** The in-basket is read verbatim:
```

In `docs/data-model.md`, replace:

```markdown
from **`is_dir`, captured during the walk** (`walkdir` already knows), not from
```

with:

```markdown
from **`is_dir`, captured during the walk**, which already knows, not from
```

In `docs/data-model.md`, replace:

```markdown
`is_hidden` is recorded the same way, by `entry::hidden_below`: **any**
component of the path below the walk root that starts with a `.`, not just the
final segment. A plain `notes.md` inside `.obsidian/` is not visible content
either, and calling it visible would put the whole dotted directory back on
screen as the parent the tree synthesizes for it. It is always `false` on
anything plain `collect` emits, because that walk prunes dotted names one step
earlier; with `Hidden::Include` it is the flag the tree filters and dims on.
Recording it during the walk means a consumer never re-splits the path.
```

with:

```markdown
`is_hidden` is recorded the same way, by the toolkit's `is_hidden_below`: **any**
component of the path below the bucket that starts with a `.`, not just the
final segment. A plain `notes.md` inside `.obsidian/` is not visible content
either, and calling it visible would put the whole dotted directory back on
screen as its parent. Without `show_hidden` it is always `false`, because the
walk leaves dotted names out. Recording it during the walk means nobody splits
the path again.
```

In `docs/data-model.md`, replace:

```markdown
  rows only exist after a fresh `collect_with(Hidden::Include)` walk, which
  `App` owns.
```

with:

```markdown
  rows only exist after a fresh `scan` with hidden names, which `App` owns.
```

In `docs/decisions.md`, replace:

```markdown
`entry::collect` emits no `Entry` for a walk root).
```

with:

```markdown
`entry::scan` emits no `Entry` for a bucket).
```

In `docs/decisions.md`, replace:

```markdown
  (`entry::hidden_below`).
```

with:

```markdown
  (the toolkit's `is_hidden_below`).
```

In `docs/decisions.md`, replace:

```markdown
## Why showing hidden files is a second walk, not a wider `collect`

`collect` prunes dotted names inside `walkdir`'s `filter_entry`, so the picker's
```

with:

```markdown
## Why one closed directory costs only itself

A walk that stops at the first path it cannot read, or that skips it without a
word, leaves a person in front of a list that is shorter than it should be, with
nothing that says so. `entry::scan` goes on after a failure and hands every one
of them over with its path and its reason. The log has them all, and the line
before them says how many entries and how many failures there were, so "nothing
there" and "could not look" are different lines. The screen shows what there is:
a directory that is closed is usually one the person closed.

## Why showing hidden files is a second walk, not a wider one

`entry::scan` leaves dotted names out unless it is asked for them, so the picker's
```

In `docs/decisions.md`, replace:

```markdown
Widening `collect` itself would have been the smallest diff and the worst
```

with:

```markdown
Always asking for them would have been the smallest diff and the worst
```

In `docs/decisions.md`, replace:

```markdown
So `collect_with(…, Hidden::Include)` is an **additive** second entry point,
`collect` keeps its exact meaning, and the tree's toggle owns the extra walk:
flipping `show_hidden` re-walks every bucket and rebuilds the tree where it
```

with:

```markdown
So the picker asks for a scan without them, and the tree's toggle owns the
extra walk: flipping `show_hidden` re-walks every bucket and rebuilds the tree where it
```

In `docs/decisions.md`, replace:

```markdown
  state a reader can make sense of. One rule (`entry::hidden_below`) serves
```

with:

```markdown
  state a reader can make sense of. One rule (the toolkit's `is_hidden_below`) serves
```

In `docs/glossary.md`, replace:

```markdown
| **bucket** | One top-level directory the search view walks and groups results under: `capture/` plus the four PARA folders. | `entry::Bucket` (its directory name comes from `Bucket::dir_name`, the one bucket-to-directory mapping); roots in `tui::search_view::all_bucket_roots` |
```

with:

```markdown
| **bucket** | One top-level directory the search view walks and groups results under: `capture/` plus the four PARA folders. | `entry::Bucket` (its directory name comes from `Bucket::dir_name`, the one bucket-to-directory mapping); every one of them in `Bucket::ALL` |
```

In `docs/glossary.md`, replace:

```markdown
| **hidden row** | A tree row whose path has a dotted component below the walk root — the dotted name itself *and* anything inside it. Out of sight by default; `.` (or the palette's Show / Hide hidden files row) brings them in, dimmed, and writes the choice to the portable `show_hidden_files` config. The search picker never lists them. | `entry::hidden_below`, `entry::Hidden` (`src/entry.rs`); `TreeView::show_hidden`; `GlobalAction::ToggleHiddenFiles` |
```

with:

```markdown
| **hidden row** | A tree row whose path has a dotted component below the walk root — the dotted name itself *and* anything inside it. Out of sight by default; `.` (or the palette's Show / Hide hidden files row) brings them in, dimmed, and writes the choice to the portable `show_hidden_files` config. The search picker never lists them. | `Entry::is_hidden` (`src/entry.rs`), the toolkit's `is_hidden_below`; `TreeView::show_hidden`; `GlobalAction::ToggleHiddenFiles` |
```

In `docs/testing.md`, replace:

```markdown
- **Filesystem collection** (integration). `entry::collect` against real
  temp trees: bucket tagging, `~/brain/...` rewriting, hidden-file
  skipping, root-skipping, tolerance of a missing bucket, plus
  `collect_with(Hidden::Include)` walking into a dotted directory and marking
  everything below it hidden.
```

with:

```markdown
- **Reading the brain directory** (integration). `entry::scan` against real
  temp trees: bucket tagging, `~/brain/...` rewriting, hidden names left out,
  no entry for a bucket, tolerance of a missing one, and the scan with hidden
  names, which goes into a dotted directory and marks everything below it.
- **A directory that cannot be read** (`tui/app_brain/tests/brain_directory_scan.rs`).
  The files beside it are found, by the search and by the tree, and the log names
  every closed directory with its reason. An empty brain directory says something
  else in the log.
```

In `docs/testing.md`, replace:

```markdown
| `tests/entry_collect.rs` | `entry::collect` against real temp directory trees, including the `capture/` in-basket, walked like any other bucket and **verbatim**, so a user's spaces, capitals, and nesting survive into the match text, and the opt-in `collect_with(Hidden::Include)` walk that the tree's hidden-files toggle uses. |
```

with:

```markdown
| `tests/entry_collect.rs` | `entry::scan` against real temp directory trees, including the `capture/` in-basket, read like any other bucket and **verbatim**, so a user's spaces, capitals, and nesting survive into the match text, and the scan with hidden names that the tree's hidden-files toggle asks for. |
```

In `docs/testing.md`, replace:

```markdown
- **No mock for the filesystem.** `entry::collect` runs against real temp
  dirs (`tempfile`). Real walkdir behavior (hidden filter, depth) is the
  spec.
```

with:

```markdown
- **No mock for the filesystem.** `entry::scan` runs against real temp
  dirs (`tempfile`). What a real directory does is the spec.
```

- [ ] **Step 8: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add -A Cargo.toml Cargo.lock src tests docs
git commit -m "fix: list what is beside a closed directory (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 2: The tree

**Files:** Create `src/tui/app_brain/tests/tree.rs`, `src/tree/tests.rs`,
`src/tree/input/tests.rs`, `src/tree/view/tests.rs`. Delete `src/tree/build.rs`,
`src/tree/siblings.rs`. Change `Cargo.toml`, `Cargo.lock`, `src/tree/`,
`src/tui/state/shell.rs`, `src/tui/state/shell/tree.rs`,
`src/tui/search_view.rs`, `src/tui/tree_view.rs`,
`src/tui/app_actions/targets.rs`, `src/tui/app_state/construct.rs`,
`src/tui/runtime/builder.rs`, `src/tui/event_loop/run.rs`,
`src/tui/draw/tasks_panel.rs`, `src/tasks/shortcuts/directory.rs`,
`src/picker/mod.rs`, `src/render/`, 5 test files, one guard, 8 files in `docs/`.

- [ ] **Step 1: Write the failing tests**

They press keys in the app and look at the screen, over a brain directory on
disk.

Create `src/tui/app_brain/tests/tree.rs`:

```rust
//! The tree of the brain directory, in the whole app.

use std::fs;

use crossterm::event::KeyModifiers;
use ratatui::Terminal;
use ratatui::backend::TestBackend;

use super::colors::app;
use super::keys::press;
use super::panels::rows;
use super::*;
use crate::entry::Bucket;
use crate::tui::action::GlobalAction;
use crate::tui::overlay::Overlay;

/// The app in the tree, with `files` in `projects/` and that directory open.
fn app_with_files(temporary: &tempfile::TempDir, files: &[&str]) -> App {
    let mut app = app(temporary);
    fs::remove_file(projects(&app).join("plan.md")).unwrap();
    for file in files {
        let path = projects(&app).join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "# note").unwrap();
    }
    press(&mut app, KeyCode::Char('e'), KeyModifiers::CONTROL);
    draw(&mut app, 100, 24);
    type_keys(&mut app, &[KeyCode::Right]);
    app
}

fn projects(app: &App) -> PathBuf {
    app.context.workspace_root().join("projects")
}

fn type_key(app: &mut App, code: KeyCode) {
    press(app, code, KeyModifiers::NONE);
}

fn type_keys(app: &mut App, codes: &[KeyCode]) {
    for code in codes {
        type_key(app, *code);
        draw(app, 100, 24);
    }
}

fn draw(app: &mut App, width: u16, height: u16) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal
        .draw(|frame| crate::tui::draw::draw(frame, app))
        .unwrap();
    rows(terminal.backend().buffer())
}

/// The highlighted path below `projects/`.
fn highlighted(app: &App) -> Option<String> {
    let path = app.shell.selected_tree_path()?;
    let below = path.strip_prefix(projects(app)).ok()?;
    Some(below.to_string_lossy().into_owned())
}

/// The row of the screen with the mark.
fn marked_row(app: &mut App, width: u16) -> String {
    let rows = draw(app, width, 24);
    let marked = rows.into_iter().find(|row| row.starts_with("›"));
    marked.expect("a marked row")
}

#[test]
fn a_page_of_the_tree_is_the_rows_on_the_screen() {
    let temporary = tempfile::tempdir().unwrap();
    let names: Vec<String> = (0..60).map(|number| format!("note-{number:02}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut app = app_with_files(&temporary, &names);

    for height in [24, 14, 30] {
        type_key(&mut app, KeyCode::Home);
        draw(&mut app, 100, height);
        type_key(&mut app, KeyCode::PageDown);
        // Two rows are above the tree and one is below it. The first row of the
        // tree is `projects/`.
        let expected = format!("note-{:02}", height - 4);
        assert_eq!(highlighted(&app), Some(expected), "{height}");
        type_key(&mut app, KeyCode::PageUp);
        assert_eq!(highlighted(&app), Some(String::new()), "{height}");
    }
}

#[test]
fn alt_d_and_alt_u_move_half_of_what_the_tree_shows() {
    let temporary = tempfile::tempdir().unwrap();
    let names: Vec<String> = (0..60).map(|number| format!("note-{number:02}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut app = app_with_files(&temporary, &names);
    draw(&mut app, 100, 35);

    press(&mut app, KeyCode::Char('d'), KeyModifiers::ALT);
    assert_eq!(highlighted(&app).as_deref(), Some("note-15"));
    press(&mut app, KeyCode::Char('u'), KeyModifiers::ALT);
    assert_eq!(highlighted(&app).as_deref(), Some(""));
}

#[test]
fn after_a_delete_the_nearest_row_is_highlighted() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_files(&temporary, &["a.md", "b.md", "c.md", "d.md"]);

    for (gone, nearest) in [("a.md", "b.md"), ("d.md", "c.md"), ("b.md", "c.md")] {
        type_key(&mut app, KeyCode::Home);
        while highlighted(&app).as_deref() != Some(gone) {
            type_keys(&mut app, &[KeyCode::Down]);
        }
        fs::remove_file(projects(&app).join(gone)).unwrap();
        app.search_refresh();
        assert_eq!(highlighted(&app).as_deref(), Some(nearest), "after {gone}");
    }
}

#[test]
fn a_delete_in_one_bucket_keeps_the_place_when_the_search_widens() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_files(&temporary, &["a.md", "b.md", "c.md"]);
    let areas = app.context.workspace_root().join("areas");
    fs::create_dir_all(&areas).unwrap();
    fs::write(areas.join("health.md"), "# health").unwrap();
    app.execute_global_action(GlobalAction::SearchBucket(Bucket::Projects));
    draw(&mut app, 100, 24);
    type_keys(&mut app, &[KeyCode::Home, KeyCode::Down]);
    let first = highlighted(&app).expect("an entry");
    fs::remove_file(projects(&app).join(&first)).unwrap();

    app.search_refresh();
    let now = highlighted(&app).expect("the nearest row");
    assert_ne!(now, first);
    assert!(projects(&app).join(now).is_file());
}

#[test]
fn hiding_the_highlighted_file_goes_to_the_nearest_row() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_files(&temporary, &[".draft.md", "a.md", "b.md"]);
    let hidden_key = KeyCode::Char('.');

    type_keys(&mut app, &[hidden_key, KeyCode::Home, KeyCode::Down]);
    assert_eq!(highlighted(&app).as_deref(), Some(".draft.md"));
    type_keys(&mut app, &[hidden_key]);
    assert_eq!(highlighted(&app).as_deref(), Some("a.md"));
    type_keys(&mut app, &[hidden_key]);
    assert_eq!(highlighted(&app).as_deref(), Some("a.md"));
}

#[test]
fn going_up_highlights_the_directory_just_left() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_files(&temporary, &["a.md"]);
    app.execute_global_action(GlobalAction::SearchBucket(Bucket::Projects));
    let screen = draw(&mut app, 100, 24);
    assert!(screen[2].contains("../"), "{screen:?}");

    type_keys(&mut app, &[KeyCode::Home, KeyCode::Enter]);
    assert_eq!(app.shell.selected_tree_path(), Some(projects(&app)));
    let screen = draw(&mut app, 100, 24).join("\n");
    assert!(!screen.contains("../"), "nothing is above it: {screen}");
}

#[test]
fn a_long_name_ends_in_an_ellipsis_and_the_whole_path_is_acted_on() {
    let temporary = tempfile::tempdir().unwrap();
    let name = "minutes-of-the-meeting-about-the-roof-of-the-house.md";
    let mut app = app_with_files(&temporary, &[name]);
    type_keys(&mut app, &[KeyCode::Down]);

    let whole = marked_row(&mut app, 100);
    assert!(whole.starts_with("›     minutes-of"), "{whole:?}");
    assert!(whole.trim_end().ends_with(name), "{whole:?}");
    let row = marked_row(&mut app, 40);
    assert!(row.trim_end().ends_with("…"), "{row:?}");

    press(&mut app, KeyCode::Char('d'), KeyModifiers::CONTROL);
    let Some(Overlay::SearchConfirmation(confirm)) = app.overlay.modal() else {
        panic!("no question");
    };
    assert_eq!(confirm.path, projects(&app).join(name));
}

#[test]
fn a_question_stays_with_its_file() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_files(&temporary, &["a.md", "b.md"]);
    type_keys(&mut app, &[KeyCode::Down]);

    press(&mut app, KeyCode::Char('d'), KeyModifiers::CONTROL);
    type_keys(&mut app, &[KeyCode::Down, KeyCode::Down]);
    let Some(Overlay::SearchConfirmation(confirm)) = app.overlay.modal() else {
        panic!("no question");
    };
    assert_eq!(confirm.path, projects(&app).join("a.md"));
    type_keys(&mut app, &[KeyCode::Esc, KeyCode::Down]);
    assert!(!app.overlay.is_open(), "moving asks nothing");
    assert!(projects(&app).join("a.md").is_file());
}

#[test]
fn the_way_up_is_no_file() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_files(&temporary, &["a.md"]);
    app.execute_global_action(GlobalAction::SearchBucket(Bucket::Projects));
    draw(&mut app, 100, 24);
    type_keys(&mut app, &[KeyCode::Home]);

    for letter in ['d', 'g'] {
        press(&mut app, KeyCode::Char(letter), KeyModifiers::CONTROL);
        assert!(!app.overlay.is_open(), "{letter}");
    }
    assert_eq!(app.shell.selected_tree_path(), None);
}

#[test]
fn an_empty_tree_has_nothing_to_act_on() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app_with_files(&temporary, &[]);
    fs::remove_dir_all(projects(&app)).unwrap();
    app.search_refresh();

    for code in [KeyCode::Enter, KeyCode::Char(' '), KeyCode::End] {
        type_keys(&mut app, &[code]);
    }
    press(&mut app, KeyCode::Char('d'), KeyModifiers::CONTROL);
    assert!(!app.overlay.is_open());
    assert_eq!(app.shell.selected_tree_path(), None);
    let screen = draw(&mut app, 8, 5);
    assert_eq!(screen.len(), 5, "a small window draws too");
}
```

In `src/tui/app_brain/tests/brain_directory_scan.rs`, replace:

```rust
//! What the search and the tree get from the disk.
```

with:

```rust
//! One reading of the disk for the search and the tree.
```

In `src/tui/app_brain/tests/brain_directory_scan.rs`, replace:

```rust
use super::colors::app;
```

with:

```rust
use crossterm::event::KeyModifiers;

use super::colors::app;
use super::keys::press;
```

In `src/tui/app_brain/tests/brain_directory_scan.rs`, replace:

```rust
#[test]
```

with:

```rust
#[test]
fn a_refresh_reads_the_disk_once() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    fs::write(projects(&app).join(".draft.md"), "# draft").unwrap();
    app.toggle_hidden_files();

    let logs = capture_logs(|| app.search_refresh());

    let scans = scans(&logs);
    assert_eq!(scans.len(), 1, "{scans:?}");
    assert!(
        scans[0].contains("entries=2 unreadable=0"),
        "with the hidden one: {scans:?}"
    );
    assert_eq!(searched_names(&app), ["plan.md"], "the search never has it");
}

#[test]
```

In `src/tui/app_brain/tests/brain_directory_scan.rs`, replace:

```rust

#[cfg(unix)]
```

with:

```rust

#[test]
fn the_query_and_the_highlight_stay_whatever_reads_the_disk() {
    let temporary = tempfile::tempdir().unwrap();
    let mut app = app(&temporary);
    fs::write(projects(&app).join("plan-b.md"), "# plan b").unwrap();
    app.search_refresh();
    press(&mut app, KeyCode::Char('b'), KeyModifiers::CONTROL);
    for letter in "plan".chars() {
        press(&mut app, KeyCode::Char(letter), KeyModifiers::NONE);
    }
    press(&mut app, KeyCode::Down, KeyModifiers::NONE);
    let highlighted = app.shell.selected_search_path();

    fs::write(projects(&app).join("aim.md"), "# aim").unwrap();
    app.open_file_explorer();
    assert_eq!(searched_names(&app).len(), 3, "the search has it as well");
    app.toggle_hidden_files();
    app.search_refresh();

    assert_eq!(app.shell.search_query(), "plan");
    assert_eq!(app.shell.selected_search_path(), highlighted);
}

#[cfg(unix)]
```

In `src/tui/app_brain/tests/brain_directory_scan.rs`, replace:

```rust
    use crossterm::event::KeyModifiers;

    use super::super::colors::frame;
    use super::super::keys::press;
```

with:

```rust
    use super::super::colors::frame;
```

In `src/tui/app_brain/tests/mod.rs`, replace:

```rust
mod task_pages;
```

with:

```rust
mod task_pages;
mod tree;
```

- [ ] **Step 2: Watch them fail**

```sh
cargo test --profile fast-test --lib -- brain_directory_scan app_brain::tests::tree
```

Expected: FAIL, 10 of 15. The three of Task 1 pass, and so do
`a_question_stays_with_its_file` and `an_empty_tree_has_nothing_to_act_on`, which
say what stays.

- [ ] **Step 3: Put the entries into the toolkit's tree**

No bucket is an entry, so the tree adds a row for each one that has something in
it. Each row is painted when the entries come in.

In `src/tree/mod.rs`, replace:

```rust
//! The brain-directory tree sub-view's pure model.
//!
//! [`TreeView`] pairs the widget's own `TreeState` with the root the tree is
//! currently showing and the items built for it. Every decision about *what*
//! the tree contains lives in `build` and `root`; this type only holds the
//! result and hands the selection back as a path.

pub(crate) mod build;
```

with:

```rust
//! The tree of the brain directory, the search's sibling.
//!
//! [`BrainTree`] is the toolkit's tree with brain's entries, keys and colors.
//! `root` says where it opens, `kind` what a row is, `input` what a key does,
//! and `view` where it stands. None of them reads the disk: the shell hands
//! over the entries the search has as well.

```

In `src/tree/mod.rs`, replace:

```rust
pub(crate) mod siblings;
pub(crate) mod view;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use avandar_tui_kit::widgets::style::Theme;
use ratatui::style::Style;
use tui_tree_widget::{TreeItem, TreeState};

use crate::entry::Entry;
use crate::render;

use build::{BuiltTree, Node};
use kind::{FileKind, classify};

/// The tree sub-view's state: where it is rooted, what it is showing, and
/// where the cursor sits.
pub(crate) struct TreeView {
    root: PathBuf,
    brain_root: PathBuf,
    items: Vec<TreeItem<'static, PathBuf>>,
    /// What each row the tree draws *is*.
    ///
    /// The cursor brightens the selected row's own colour, and this is what
    /// tells it that colour without a rebuild or a re-walk. Written only where
    /// `items` is, out of the same build, so the two cannot disagree.
    nodes: HashMap<PathBuf, Node>,
    state: TreeState<PathBuf>,
    /// The directory the synthetic `../` row re-roots to, when there is one.
    /// Held so a selection can be told apart from a real entry by identity
    /// rather than by label.
    parent_row: Option<PathBuf>,
    /// Whether dotted names are rows. Lives here because it decides what the
    /// items *are*, so every build reads it from one place.
    show_hidden: bool,
    /// What the rows are colored with. Every build reads it.
```

with:

```rust
pub(crate) mod view;

#[cfg(test)]
mod tests;

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use avandar_tui_kit::widgets::command::KeyChord;
use avandar_tui_kit::widgets::style::Theme;
use avandar_tui_kit::widgets::tree::{
    TreeEntry, TreeMotion, TreeOutcome, TreeSettings, TreeState, parent_within,
};

use crate::entry::Entry;
use crate::render::tree_row_style;

use kind::classify;

/// The tree: where its root is, which directories are open, and what is
/// highlighted.
pub(crate) struct BrainTree {
    state: TreeState,
    /// The highest root there is.
    brain_root: PathBuf,
    /// How many rows are directly in each directory.
    num_rows_in: HashMap<PathBuf, usize>,
    /// What the rows are colored with.
```

In `src/tree/mod.rs`, replace:

```rust
impl TreeView {
    /// An empty tree rooted at the brain root, for a shell that has not opened
    /// the sub-view yet.
    pub(crate) fn empty(brain_root: &Path, theme: Theme) -> Self {
        Self {
            root: brain_root.to_path_buf(),
            brain_root: brain_root.to_path_buf(),
            items: Vec::new(),
            nodes: HashMap::new(),
            state: TreeState::default(),
            parent_row: None,
            show_hidden: false,
            theme,
```

with:

```rust
impl BrainTree {
    /// A tree of the whole brain directory, with every directory closed.
    pub(crate) fn new(brain_root: &Path, entries: &[Entry], theme: Theme) -> Self {
        // The entries decide whether hidden ones show: they were read for it.
        let settings = TreeSettings::default()
            .with_ceiling(brain_root)
            .with_showing_hidden(true);
        let keys = settings.keys.clone().with_bindings([
            (KeyChord::ctrl('j'), TreeMotion::Down(1)),
            (KeyChord::ctrl('k'), TreeMotion::Up(1)),
        ]);
        let settings = settings.with_keys(keys);
        let mut tree = Self {
            state: TreeState::new(brain_root.to_path_buf(), Vec::new(), settings),
            brain_root: brain_root.to_path_buf(),
            num_rows_in: HashMap::new(),
            theme,
        };
        tree.replace_entries(entries);
        tree
    }

    /// Shows what a fresh look at the disk found. The root, the open directories
    /// and the highlight stay. Without its row, the highlight goes to the
    /// nearest one.
    pub(crate) fn replace_entries(&mut self, entries: &[Entry]) {
        let entries = to_tree_entries(entries, &self.brain_root, &self.theme);
        self.num_rows_in.clear();
        for directory in entries.iter().filter_map(|entry| entry.path.parent()) {
            *self.num_rows_in.entry(directory.to_path_buf()).or_default() += 1;
        }
        self.state.replace_entries(entries);
    }

    pub(crate) fn set_theme(&mut self, entries: &[Entry], theme: Theme) {
        self.theme = theme;
        self.replace_entries(entries);
    }

    /// Shows `root`. What is highlighted stays when it is below it.
    pub(crate) fn move_to(&mut self, root: &Path) {
        if root == self.state.root() {
            return;
        }
        let highlighted = self.selected_path();
        self.state.set_root(root.to_path_buf());
        if let Some(path) = highlighted {
            self.state.reveal(&path);
```

In `src/tree/mod.rs`, replace:

```rust
    /// Open the tree on `target`: rooted at the scope the entries describe,
    /// expanded along the target's ancestors, with the target selected.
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
    }

    /// Open the tree at the brain root with every directory collapsed.
    ///
    /// The explorer opened from nowhere in particular: unlike [`explore`] it
    /// depends on no cursor, so it shows the workspace's own top level and
    /// nothing below it, with the first row selected so the tree still has a
    /// cursor to move.
    ///
    /// [`explore`]: Self::explore
    pub(crate) fn collapse(&mut self, entries: &[Entry]) {
        let brain_root = self.brain_root.clone();
        self.reroot(entries, &brain_root);
        if let Some(first) = self.items.first() {
            self.state.select(vec![first.identifier().clone()]);
        }
    }

    /// Move the root to `root` and rebuild from `entries`, keeping nothing: a
    /// re-root is a different tree, and carrying an old selection into it
    /// would point at a node that may no longer be there.
    pub(crate) fn reroot(&mut self, entries: &[Entry], root: &Path) {
        self.state = TreeState::default();
        self.rebuild(entries, root);
    }

    /// Rebuild the items for `root`, keeping the cursor where it is, for a
    /// refresh in place.
    ///
    /// A selection the new entry set no longer renders is dropped: after a
    /// delete the cursor would otherwise still name the trashed path, and both
    /// `Enter` and every palette entry row would act on it.
    pub(crate) fn rebuild(&mut self, entries: &[Entry], root: &Path) {
        self.root = root.to_path_buf();
        let BuiltTree { items, nodes } = build::build_tree(
            &self.theme,
            entries,
            root,
            &self.brain_root,
            self.show_hidden,
        );
        self.items = items;
        self.nodes = nodes;
        self.parent_row = root::ascend(root, &self.brain_root);
        let stale = self
            .selected_path()
            .is_some_and(|selected| !self.renders(entries, &selected));
        if stale {
            self.state.select(Vec::new());
        }
    }

    /// Whether `path` still names a row the tree draws: the `../` row, an
    /// entry, or one of the directories synthesized above an entry.
    ///
    /// An entry the hidden-files choice filters out is not a row, so hiding
    /// dotted names drops a cursor sitting on one rather than leaving it on a
    /// node nothing draws.
    fn renders(&self, entries: &[Entry], path: &Path) -> bool {
        self.is_parent_row(path)
            || entries
                .iter()
                .filter(|entry| self.show_hidden || !entry.is_hidden)
                .any(|entry| entry.path == path || entry.path.starts_with(path))
```

with:

```rust
    /// Shows `target` in `root`, with only the directories around it open.
    pub(crate) fn open_on(&mut self, root: &Path, target: &Path) {
        self.state.collapse_all();
        self.state.set_root(root.to_path_buf());
        self.state.reveal(target);
    }

    /// Shows the whole brain directory with every directory closed.
    pub(crate) fn open_closed(&mut self) {
        self.state.collapse_all();
        self.state.set_root(self.brain_root.clone());
        self.state.scroll_to_start();
    }

    /// Moves the highlight by `rows`.
    pub(crate) fn scroll_by(&mut self, rows: i32) {
        self.state.scroll_by(rows);
    }

    /// The rows there was room for at the last draw.
    pub(crate) const fn page_rows(&self) -> u16 {
        self.state.page_rows()
```

In `src/tree/mod.rs`, replace:

```rust
        &self.root
```

with:

```rust
        self.state.root()
```

In `src/tree/mod.rs`, replace:

```rust
    pub(crate) fn items(&self) -> &[TreeItem<'static, PathBuf>] {
        &self.items
    }

    pub(crate) const fn state_mut(&mut self) -> &mut TreeState<PathBuf> {
        &mut self.state
    }

    /// Whether dotted names are currently rows.
    pub(crate) const fn show_hidden(&self) -> bool {
        self.show_hidden
    }

    /// Record the hidden-files choice.
    ///
    /// It takes effect on the next [`rebuild`], because hidden entries are not
    /// in the picker's entry set: showing them needs a fresh walk, which only
    /// the caller can do.
    ///
    /// [`rebuild`]: Self::rebuild
    pub(crate) const fn set_show_hidden(&mut self, show_hidden: bool) {
        self.show_hidden = show_hidden;
    }

    /// Move the cursor to the first row among the selected node's siblings.
    pub(crate) fn select_first_sibling(&mut self) {
        let bounds = siblings::sibling_bounds(&self.items, self.state.selected());
        if let Some((first, _)) = bounds {
            self.state.select(first);
```

with:

```rust
    /// The highlighted entry. The `../` row is none.
    pub(crate) fn selected_path(&self) -> Option<PathBuf> {
        self.state.highlighted_path().map(Path::to_path_buf)
    }

    /// Goes to the directory above when `../` is highlighted, and highlights
    /// the one it comes from.
    fn go_up(&mut self) {
        if let TreeOutcome::ParentChosen(parent) = self.state.apply(TreeMotion::Open) {
            self.state.set_root(parent);
```

In `src/tree/mod.rs`, replace:

```rust
    /// Move the cursor to the last row among the selected node's siblings.
    pub(crate) fn select_last_sibling(&mut self) {
        let bounds = siblings::sibling_bounds(&self.items, self.state.selected());
        if let Some((_, last)) = bounds {
            self.state.select(last);
        }
    }

    /// The selected node's path, whether it is an entry or the `../` row.
    pub(crate) fn selected_path(&self) -> Option<PathBuf> {
        self.state.selected().last().cloned()
    }

    /// Whether `path` is the synthetic `../` row rather than a real entry.
    /// Selecting it re-roots; selecting anything else acts on a file or
    /// directory.
    pub(crate) fn is_parent_row(&self, path: &Path) -> bool {
        self.parent_row.as_deref() == Some(path)
    }

    /// The style the widget should paint the cursor's row with.
    ///
    /// `Tree::highlight_style` is one style for whichever row is selected,
    /// which is all the tree needs: only that row receives it, so a style
    /// computed from *that* row's own kind brightens the colour the row
    /// already had instead of replacing it. With nothing selected there is no
    /// kind to brighten and the plain background is all there is to say.
    pub(crate) fn selected_row_style(&self) -> Style {
        let Some(path) = self.selected_path() else {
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
```

with:

```rust
    /// The rows directly in the root, `../` among them.
    fn num_top_rows(&self) -> usize {
        let root = self.root();
        let has_way_up = parent_within(root, &self.brain_root).is_some();
        self.num_rows_in.get(root).copied().unwrap_or_default() + usize::from(has_way_up)
```

In `src/tree/mod.rs`, replace:

```rust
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entry::Bucket;
    use crate::render::theme::create_dark_theme;

    fn entry(path: &str, is_dir: bool) -> Entry {
        Entry {
            path: PathBuf::from(path),
            display: path.to_owned(),
            bucket: Bucket::Projects,
            is_dir,
            is_hidden: false,
        }
    }

    fn entries() -> Vec<Entry> {
        vec![
            entry("/brain/projects/atlas", true),
            entry("/brain/projects/atlas/plan.md", false),
            entry("/brain/projects/loose.md", false),
        ]
    }

    /// The tree's top-level rows, which is what a rebuild replaces.
    fn identifiers(view: &TreeView) -> Vec<PathBuf> {
        view.items()
            .iter()
            .map(|item| item.identifier().clone())
            .collect()
    }

    #[test]
    fn exploring_an_entry_roots_at_the_scope_and_selects_that_entry() {
        let view = TreeView::explored(
            &entries(),
            Path::new("/brain"),
            Path::new("/brain/projects/atlas/plan.md"),
            false,
        );

        assert_eq!(view.root(), Path::new("/brain/projects"));
        assert_eq!(
            view.selected_path(),
            Some(PathBuf::from("/brain/projects/atlas/plan.md"))
        );
    }

    #[test]
    fn exploring_opens_the_ancestors_so_the_target_is_visible() {
        let view = TreeView::explored(
            &entries(),
            Path::new("/brain"),
            Path::new("/brain/projects/atlas/plan.md"),
            false,
        );

        assert!(
            view.state
                .opened()
                .contains(&vec![PathBuf::from("/brain/projects/atlas")]),
            "the target's directory must be open for it to be selectable"
        );
    }

    #[test]
    fn re_rooting_moves_the_root_rebuilds_the_items_and_drops_the_cursor() {
        let mut view = TreeView::explored(
            &entries(),
            Path::new("/brain"),
            Path::new("/brain/projects/loose.md"),
            false,
        );
        assert_eq!(view.root(), Path::new("/brain/projects"));
        assert_eq!(
            identifiers(&view),
            vec![
                PathBuf::from("/brain"),
                PathBuf::from("/brain/projects/atlas"),
                PathBuf::from("/brain/projects/loose.md"),
            ],
            "the ../ row, then the scoped bucket's own contents"
        );

        view.reroot(&entries(), Path::new("/brain"));

        assert_eq!(view.root(), Path::new("/brain"));
        assert_eq!(
            identifiers(&view),
            vec![PathBuf::from("/brain/projects")],
            "a different tree: the bucket directory, and no ../ row above it"
        );
        assert_eq!(
            view.selected_path(),
            None,
            "the old selection addressed the old root, so it cannot be carried over"
        );
    }

    #[test]
    fn a_refresh_drops_a_selection_the_new_entries_no_longer_hold() {
        // What happens after a delete: the walk comes back without the file,
        // and a cursor left on it would offer `Open 'loose.md'` for a path
        // that is gone.
        let mut view = TreeView::explored(
            &entries(),
            Path::new("/brain"),
            Path::new("/brain/projects/loose.md"),
            false,
        );
        assert_eq!(
            view.selected_path(),
            Some(PathBuf::from("/brain/projects/loose.md"))
        );

        let survivors = vec![
            entry("/brain/projects/atlas", true),
            entry("/brain/projects/atlas/plan.md", false),
        ];
        view.rebuild(&survivors, Path::new("/brain/projects"));

        assert_eq!(view.selected_path(), None);
    }

    #[test]
    fn a_refresh_keeps_a_selection_that_is_still_there() {
        let mut view = TreeView::explored(
            &entries(),
            Path::new("/brain"),
            Path::new("/brain/projects/loose.md"),
            false,
        );

        view.rebuild(&entries(), Path::new("/brain/projects"));
        assert_eq!(
            view.selected_path(),
            Some(PathBuf::from("/brain/projects/loose.md"))
        );

        // The ../ row is a row too, though no entry's path equals it.
        view.state.select(vec![PathBuf::from("/brain")]);
        view.rebuild(&entries(), Path::new("/brain/projects"));
        assert_eq!(view.selected_path(), Some(PathBuf::from("/brain")));
    }

    #[test]
    fn a_refresh_keeps_a_directory_that_only_exists_through_its_children() {
        // `entry::scan` skips each bucket, so the bucket directory has
        // no Entry of its own; it is a row only because its children nest
        // under it. Dropping it as "gone" would clear the cursor on a refresh.
        let mut view = TreeView::explored(
            &entries(),
            Path::new("/brain"),
            Path::new("/brain/projects/loose.md"),
            false,
        );
        view.reroot(&entries(), Path::new("/brain"));
        view.state.select(vec![PathBuf::from("/brain/projects")]);

        view.rebuild(&entries(), Path::new("/brain"));

        assert_eq!(view.selected_path(), Some(PathBuf::from("/brain/projects")));
    }

    #[test]
    fn the_parent_row_is_reported_as_a_re_root_not_an_entry() {
        let view = TreeView::explored(
            &entries(),
            Path::new("/brain"),
            Path::new("/brain/projects/loose.md"),
            false,
        );

        assert!(view.is_parent_row(Path::new("/brain")));
        assert!(!view.is_parent_row(Path::new("/brain/projects/loose.md")));
    }

    #[test]
    fn a_tree_at_the_brain_root_has_no_parent_row_to_confuse_an_entry_with() {
        let mut view = TreeView::explored(
            &entries(),
            Path::new("/brain"),
            Path::new("/brain/projects/loose.md"),
            false,
        );
        view.reroot(&entries(), Path::new("/brain"));

        assert!(!view.is_parent_row(Path::new("/brain")));
    }

    #[test]
    fn an_empty_tree_starts_at_the_brain_root_with_nothing_selected() {
        let view = TreeView::empty(Path::new("/brain"), create_dark_theme());

        assert_eq!(view.root(), Path::new("/brain"));
        assert_eq!(view.brain_root(), Path::new("/brain"));
        assert!(view.items().is_empty());
        assert_eq!(view.selected_path(), None);
        assert!(!view.is_parent_row(Path::new("/brain")));
    }

    #[test]
    fn the_explorer_opens_at_the_brain_root_collapsed_on_its_first_row() {
        // `Ctrl+E` depends on no cursor: it is the way in when you are not
        // pointing at anything, so it shows the workspace's top level only.
        let mut view = TreeView::empty(Path::new("/brain"), create_dark_theme());
        view.collapse(&entries());

        assert_eq!(view.root(), Path::new("/brain"));
        assert_eq!(identifiers(&view), vec![PathBuf::from("/brain/projects")]);
        assert!(
            view.state.opened().is_empty(),
            "the explorer shows one level and expands nothing"
        );
        assert_eq!(
            view.selected_path(),
            Some(PathBuf::from("/brain/projects")),
            "the first row is selected so a movement key has somewhere to go"
        );
        assert!(
            !view.is_parent_row(Path::new("/brain")),
            "there is nothing above the brain root to ascend to"
        );
    }

    #[test]
    fn sibling_jumps_stay_inside_the_selected_node_s_own_level() {
        let entries = vec![
            entry("/brain/projects/atlas", true),
            entry("/brain/projects/atlas/a.md", false),
            entry("/brain/projects/atlas/b.md", false),
            entry("/brain/projects/loose.md", false),
        ];
        let mut view = TreeView::explored(
            &entries,
            Path::new("/brain"),
            Path::new("/brain/projects/atlas/b.md"),
            false,
        );

        view.select_first_sibling();
        assert_eq!(
            view.selected_path(),
            Some(PathBuf::from("/brain/projects/atlas/a.md")),
            "the first child of atlas/, not the first row of the tree"
        );

        view.select_last_sibling();
        assert_eq!(
            view.selected_path(),
            Some(PathBuf::from("/brain/projects/atlas/b.md"))
        );

        // At the top level the `../` row is genuinely the first row of the
        // list, so that is where the jump lands.
        view.state
            .select(vec![PathBuf::from("/brain/projects/loose.md")]);
        view.select_first_sibling();
        assert_eq!(view.selected_path(), Some(PathBuf::from("/brain")));
    }

    #[test]
    fn a_sibling_jump_with_nothing_selected_leaves_the_cursor_alone() {
        let mut view = TreeView::empty(Path::new("/brain"), create_dark_theme());

        view.select_first_sibling();
        view.select_last_sibling();

        assert_eq!(view.selected_path(), None);
    }

    #[test]
    fn the_hidden_files_choice_decides_whether_dotted_rows_exist() {
        let mut entries = entries();
        entries.push(Entry {
            is_hidden: true,
            ..entry("/brain/projects/.secret.md", false)
        });

        let visible = TreeView::explored(
            &entries,
            Path::new("/brain"),
            Path::new("/brain/projects/loose.md"),
            false,
        );
        assert!(
            !identifiers(&visible).contains(&PathBuf::from("/brain/projects/.secret.md")),
            "a dotted row is out of sight until it is asked for"
        );

        let shown = TreeView::explored(
            &entries,
            Path::new("/brain"),
            Path::new("/brain/projects/loose.md"),
            true,
        );
        assert!(identifiers(&shown).contains(&PathBuf::from("/brain/projects/.secret.md")));
        assert!(shown.show_hidden());
    }

    #[test]
    fn hiding_dotted_names_again_drops_a_cursor_that_was_sitting_on_one() {
        // Otherwise the cursor names a node the tree no longer draws: no
        // highlight, and every entry command still pointing at it.
        let mut entries = entries();
        entries.push(Entry {
            is_hidden: true,
            ..entry("/brain/projects/.secret.md", false)
        });
        let mut view = TreeView::explored(
            &entries,
            Path::new("/brain"),
            Path::new("/brain/projects/.secret.md"),
            true,
        );
        assert_eq!(
            view.selected_path(),
            Some(PathBuf::from("/brain/projects/.secret.md"))
        );

        view.set_show_hidden(false);
        view.rebuild(&entries, Path::new("/brain/projects"));

        assert_eq!(view.selected_path(), None);
    }

    #[test]
    fn the_highlight_is_computed_from_the_selected_row_s_own_kind() {
        // One `highlight_style` reaches only the selected row, so deriving it
        // from that row's kind is what lets the cursor brighten the colour the
        // row already had instead of repainting it.
        let mut view = TreeView::explored(
            &entries(),
            Path::new("/brain"),
            Path::new("/brain/projects/loose.md"),
            false,
        );

        assert_eq!(
            view.selected_row_style(),
            render::tree_row_selected_style(&create_dark_theme(), FileKind::Note, false),
            "a markdown file is a note"
        );

        view.state_mut()
            .select(vec![PathBuf::from("/brain/projects/atlas")]);
        assert_eq!(
            view.selected_row_style(),
            render::tree_row_selected_style(&create_dark_theme(), FileKind::Directory, false),
            "the same tree, one row later, must hand over a different style"
        );
    }

    #[test]
    fn the_parent_row_is_highlighted_as_navigation_not_as_a_file() {
        // `../` has no file behind it, so it is not in the node lookup; the
        // highlight has to recognise it the way every other caller does.
        let mut view = TreeView::explored(
            &entries(),
            Path::new("/brain"),
            Path::new("/brain/projects/loose.md"),
            false,
        );
        view.state_mut().select(vec![PathBuf::from("/brain")]);

        assert_eq!(
            view.selected_row_style(),
            render::tree_row_selected_style(&create_dark_theme(), FileKind::ParentRow, false)
        );
    }

    #[test]
    fn a_selected_hidden_row_is_highlighted_and_still_reads_as_hidden() {
        let mut entries = entries();
        entries.push(Entry {
            is_hidden: true,
            ..entry("/brain/projects/.secret.md", false)
        });
        let view = TreeView::explored(
            &entries,
            Path::new("/brain"),
            Path::new("/brain/projects/.secret.md"),
            true,
        );

        assert_eq!(
            view.selected_row_style(),
            render::tree_row_selected_style(&create_dark_theme(), FileKind::Note, true),
            "the cursor brightens it; being hidden is still true of the file"
        );
    }

    #[test]
    fn with_nothing_selected_the_highlight_names_no_colour() {
        // There is no row to take a colour from, and the widget still paints
        // whichever row it considers current, so naming one would be a guess.
        let view = TreeView::empty(Path::new("/brain"), create_dark_theme());

        assert_eq!(view.selected_row_style().fg, None);
        assert_eq!(
            view.selected_row_style(),
            render::selected_row_background(&create_dark_theme())
        );
    }

    #[test]
    fn state_mut_exposes_the_widget_state_for_input_handling() {
        // Nothing else calls `state_mut`: input handling (a later task) is
        // what actually drives it. Exercise it directly here so it is not
        // dead code in the interim, and so the exposed state really is the
        // same one `selected_path` reads back from.
        let mut view = TreeView::empty(Path::new("/brain"), create_dark_theme());

        view.state_mut()
            .select(vec![PathBuf::from("/brain/projects")]);

        assert_eq!(view.selected_path(), Some(PathBuf::from("/brain/projects")));
    }
}
```

with:

```rust
/// The rows of the tree in brain's colors, and one for each bucket that has
/// something in it, because no bucket is an entry itself.
fn to_tree_entries(entries: &[Entry], brain_root: &Path, theme: &Theme) -> Vec<TreeEntry> {
    let buckets: BTreeSet<_> = entries.iter().map(|entry| entry.bucket).collect();
    let buckets = buckets
        .into_iter()
        .map(|bucket| (brain_root.join(bucket.dir_name()), true, false));
    let found = entries
        .iter()
        .map(|entry| (entry.path.clone(), entry.is_dir, entry.is_hidden));
    buckets
        .chain(found)
        .map(|(path, is_directory, is_hidden)| {
            let style = tree_row_style(theme, classify(&path, is_directory), is_hidden);
            TreeEntry {
                is_hidden,
                paint: Some(style.into()),
                ..TreeEntry::new(path, is_directory)
            }
        })
        .collect()
}
```

In `src/tree/kind.rs`, delete:

```rust
    /// The synthetic `../` row: navigation, not content.
    ParentRow,
```

In `src/tree/root.rs`, replace:

```rust
//! Where the tree is rooted, and how far up it may walk.
//!
//! The brain root is the ceiling: `ascend` refuses to return a parent at or
//! above it, which is what makes the `../` row disappear there and what keeps
//! the tree inside the workspace no matter how it is entered.
```

with:

```rust
//! Where the tree opens. How far up it goes is the toolkit's: brain's root is
//! its ceiling.
```

In `src/tree/root.rs`, replace:

```rust
/// Where the tree opens for the search scope currently loaded.
///
/// `picker::App` stores no scope, only entries, each tagged with its bucket.
/// Entries spanning exactly one bucket mean a scoped search, so the tree opens
/// at that bucket's directory; anything else (several buckets, or none) opens
/// at the brain root. Deriving it keeps one source of truth, rather than a
/// stored scope that could drift from the entries themselves.
```

with:

```rust
/// Where the tree opens for `entries`, which are those the search is over.
///
/// Entries of one bucket open it at that bucket's directory, with a `../` row
/// above them. Entries of several, or none, open it at the brain root.
```

In `src/tree/root.rs`, replace:

```rust
/// Whether `target` sits inside the tree `entries` would open.
///
/// The palette's target picker walks every bucket, so it can hand back a path
/// the current search scope does not contain. A caller that gets `false` here
/// has to widen the entry set, or the tree would open on the wrong root with
/// nothing selected.
pub(crate) fn covers(entries: &[Entry], brain_root: &Path, target: &Path) -> bool {
    target.starts_with(scope_root(entries, brain_root))
}

/// The directory one level above `root`, or `None` when there is nowhere
/// legal to go: `root` is the brain root, or sits outside it entirely.
///
/// This is the single place the "never above the brain root" rule lives.
pub(crate) fn ascend(root: &Path, brain_root: &Path) -> Option<PathBuf> {
    if !root.starts_with(brain_root) || root == brain_root {
        return None;
    }
    root.parent()
        .filter(|parent| parent.starts_with(brain_root))
        .map(Path::to_path_buf)
}

/// Whether the tree shows its synthetic `../` row. Defined in terms of
/// [`ascend`] so the row can never offer a move the model would refuse.
pub(crate) fn shows_parent_row(root: &Path, brain_root: &Path) -> bool {
    ascend(root, brain_root).is_some()
```

with:

```rust
/// Where the tree opens to show `target`: where it would for `entries`, or at
/// the brain root when `target` is not below that.
///
/// The palette asks for an entry of every bucket, so the search may be over
/// another one.
pub(crate) fn root_around(target: &Path, entries: &[Entry], brain_root: &Path) -> PathBuf {
    let root = scope_root(entries, brain_root);
    if target.starts_with(&root) {
        root
    } else {
        brain_root.to_path_buf()
    }
```

In `src/tree/root.rs`, replace:

```rust
    fn a_single_bucket_scope_covers_that_bucket_and_nothing_else() {
        let entries = vec![entry("/brain/capture/inbox.md", Bucket::Capture)];
        let brain = Path::new("/brain");

        assert!(covers(
            &entries,
            brain,
            Path::new("/brain/capture/inbox.md")
        ));
        assert!(covers(
            &entries,
            brain,
            Path::new("/brain/capture/deep/note.md")
        ));
        assert!(!covers(
            &entries,
            brain,
            Path::new("/brain/projects/plan.md")
        ));
    }

    #[test]
    fn a_scope_spanning_buckets_or_holding_nothing_covers_the_whole_brain_root() {
        let spanning = vec![
            entry("/brain/projects/atlas", Bucket::Projects),
            entry("/brain/areas/health", Bucket::Areas),
        ];
        let brain = Path::new("/brain");

        assert!(covers(
            &spanning,
            brain,
            Path::new("/brain/projects/plan.md")
        ));
        assert!(covers(
            &spanning,
            brain,
            Path::new("/brain/capture/inbox.md")
        ));
        assert!(covers(&[], brain, Path::new("/brain/capture/inbox.md")));
        assert!(!covers(&[], brain, Path::new("/etc/passwd")));
    }

    #[test]
    fn ascend_returns_the_parent_below_the_brain_root() {
        assert_eq!(
            ascend(Path::new("/brain/projects/atlas"), Path::new("/brain")),
            Some(PathBuf::from("/brain/projects"))
        );
        assert_eq!(
            ascend(Path::new("/brain/projects"), Path::new("/brain")),
            Some(PathBuf::from("/brain"))
        );
    }

    #[test]
    fn ascend_refuses_to_leave_the_brain_root() {
        // At the ceiling there is nowhere to go.
        assert_eq!(ascend(Path::new("/brain"), Path::new("/brain")), None);
        // And a path that was never inside it cannot climb into one.
        assert_eq!(ascend(Path::new("/etc/passwd"), Path::new("/brain")), None);
        assert_eq!(ascend(Path::new("/"), Path::new("/brain")), None);
    }

    #[test]
    fn a_sibling_whose_name_merely_starts_with_the_brain_root_is_still_outside() {
        // `Path::starts_with` matches whole components, not bytes, so
        // `/brainstorming` is not inside `/brain`. Pinning it because a
        // byte-wise prefix check here would silently let the tree escape the
        // workspace into a same-prefixed sibling.
        let brain = Path::new("/brain");

        assert_eq!(ascend(Path::new("/brainstorming/notes"), brain), None);
        assert!(!shows_parent_row(Path::new("/brainstorming"), brain));
    }

    #[test]
    fn the_parent_row_shows_exactly_when_there_is_somewhere_to_ascend_to() {
        for (root, expected) in [
            ("/brain/projects/atlas", true),
            ("/brain/projects", true),
            ("/brain", false),
            ("/etc", false),
        ] {
            let root = Path::new(root);
            let brain = Path::new("/brain");
            assert_eq!(shows_parent_row(root, brain), expected, "{root:?}");
            assert_eq!(shows_parent_row(root, brain), ascend(root, brain).is_some());
        }
```

with:

```rust
    fn a_target_outside_the_bucket_in_scope_opens_the_tree_at_the_brain_root() {
        let entries = vec![entry("/brain/capture/inbox.md", Bucket::Capture)];
        let root_for = |target| root_around(Path::new(target), &entries, Path::new("/brain"));

        assert_eq!(
            root_for("/brain/capture/deep/note.md"),
            Path::new("/brain/capture")
        );
        assert_eq!(root_for("/brain/projects/plan.md"), Path::new("/brain"));
        assert_eq!(root_for("/brain/capture-2/note.md"), Path::new("/brain"));
```

Delete `src/tree/build.rs`.

Delete `src/tree/siblings.rs`.

Create `src/tree/tests.rs`:

```rust
//! What brain adds to the toolkit's tree.

use std::path::{Path, PathBuf};

use super::BrainTree;
use crate::entry::{Bucket, Entry};
use crate::render::theme::create_dark_theme;

/// An entry of `projects/`. A name that ends in a slash is a directory.
pub(super) fn entry(name: &str) -> Entry {
    Entry {
        path: PathBuf::from("/brain/projects").join(name.trim_end_matches('/')),
        display: format!("~/brain/projects/{name}"),
        bucket: Bucket::Projects,
        is_dir: name.ends_with('/'),
        is_hidden: name.starts_with('.'),
    }
}

pub(super) fn entries() -> Vec<Entry> {
    ["atlas/", "atlas/plan.md", "loose.md"].map(entry).to_vec()
}

/// A tree of `projects/` with `target` highlighted.
pub(super) fn open_on(entries: &[Entry], target: &str) -> BrainTree {
    let mut tree = BrainTree::new(Path::new("/brain"), entries, create_dark_theme());
    tree.open_on(Path::new("/brain/projects"), Path::new(target));
    tree
}

fn selected(tree: &BrainTree) -> Option<PathBuf> {
    tree.selected_path()
}

#[test]
fn a_bucket_is_a_row_only_when_something_is_in_it() {
    let tree = BrainTree::new(Path::new("/brain"), &entries(), create_dark_theme());
    assert_eq!(selected(&tree), Some(PathBuf::from("/brain/projects")));
    assert_eq!(tree.num_top_rows(), 1);

    let empty = BrainTree::new(Path::new("/brain"), &[], create_dark_theme());
    assert_eq!(selected(&empty), None);
    assert_eq!(empty.num_top_rows(), 0);
}

#[test]
fn the_way_up_counts_as_a_row_of_the_top_line() {
    let tree = open_on(&entries(), "/brain/projects/loose.md");
    assert_eq!(tree.num_top_rows(), 3, "`../`, `atlas/` and `loose.md`");
}

#[test]
fn another_root_above_keeps_the_highlight() {
    let mut tree = open_on(&entries(), "/brain/projects/atlas/plan.md");
    tree.move_to(Path::new("/brain"));
    assert_eq!(tree.root(), Path::new("/brain"));
    assert_eq!(
        selected(&tree),
        Some(PathBuf::from("/brain/projects/atlas/plan.md"))
    );
}

#[test]
fn a_new_theme_keeps_the_highlight() {
    let mut tree = open_on(&entries(), "/brain/projects/atlas/plan.md");
    let highlighted = selected(&tree);
    tree.set_theme(&entries(), crate::render::theme::create_theme(None, true));
    assert_eq!(selected(&tree), highlighted);
}
```

- [ ] **Step 4: Give it keys**

In `src/tree/input.rs`, replace:

```rust
//! The tree sub-view's key decisions.
//!
//! Pure: every arm either moves the widget's own state or names an effect for
//! the shell to run. Nothing here touches the filesystem or the terminal.
//! Movement produces no effect, because navigating is not a command.
```

with:

```rust
//! What a key does in the tree. Moving is the toolkit's. What acts on a file
//! is named here for the shell to run, by the names the search uses too.
```

In `src/tree/input.rs`, replace:

```rust
use crossterm::event::KeyCode;
```

with:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

In `src/tree/input.rs`, replace:

```rust
use super::TreeView;

/// How far a page key moves. Matches the search picker's `PAGE_SIZE` so the
/// two sub-views scroll at the same rate.
const PAGE: usize = 10;

/// Route one keystroke in the tree sub-view.
///
/// Everything that *acts* names the same effect the search sub-view would, so
/// both sub-views run through one applier.
pub(crate) fn handle_tree_input(
    view: &mut TreeView,
    code: KeyCode,
    ctrl: bool,
    alt: bool,
) -> BrainDirEffect {
    match code {
        KeyCode::Char('c') if ctrl => BrainDirEffect::Quit,
        // Esc backs out of the tree rather than quitting the shell: the tree
        // is somewhere you drill into, so Esc is how you come back up.
        KeyCode::Esc => BrainDirEffect::BackToSearch,
        KeyCode::Enter if alt => BrainDirEffect::BackToSearch,
        KeyCode::Enter => match view.selected_path() {
            // The ../ row is navigation wearing an entry's clothes: it moves
            // the root rather than acting on a file.
            Some(path) if view.is_parent_row(&path) => BrainDirEffect::Reroot(path),
            Some(path) if ctrl => BrainDirEffect::Reveal(path),
            Some(path) => BrainDirEffect::Open(path),
            None => BrainDirEffect::None,
        },
        KeyCode::Char('p') if ctrl => BrainDirEffect::OpenPalette,
        KeyCode::Char('r') if ctrl => BrainDirEffect::Refresh,
        KeyCode::Char('g') if ctrl => {
            entry_selection(view).map_or(BrainDirEffect::None, BrainDirEffect::ConfirmPdf)
        }
        KeyCode::Char('d') if ctrl => {
            entry_selection(view).map_or(BrainDirEffect::None, BrainDirEffect::ConfirmDelete)
        }
        // The conventional dotfile key, free here because the tree has no
        // query line for a printable character to type into.
        KeyCode::Char('.') => BrainDirEffect::ToggleHiddenFiles,
        // `hjkl` are aliases for the arrows, merged into one arm per direction
        // so `Ctrl+J` / `Ctrl+K` land here too. `Ctrl+H` / `Ctrl+L` never do:
        // the main-view cycle consumes them upstream.
        KeyCode::Up | KeyCode::Char('k') => navigate(view, TreeMove::Up),
        KeyCode::Down | KeyCode::Char('j') => navigate(view, TreeMove::Down),
        KeyCode::Left | KeyCode::Char('h') => navigate(view, TreeMove::Collapse),
        KeyCode::Right | KeyCode::Char('l') => navigate(view, TreeMove::Expand),
        // Shifted, and about the level rather than the tree: the ends of the
        // selected node's own sibling list, where Home / End take the whole
        // visible tree.
        KeyCode::Char('H') => navigate(view, TreeMove::FirstSibling),
        KeyCode::Char('L') => navigate(view, TreeMove::LastSibling),
        KeyCode::Char(' ') => navigate(view, TreeMove::Toggle),
        KeyCode::PageUp => navigate(view, TreeMove::PageUp),
        KeyCode::PageDown => navigate(view, TreeMove::PageDown),
        KeyCode::Home => navigate(view, TreeMove::First),
        KeyCode::End => navigate(view, TreeMove::Last),
        _ => BrainDirEffect::None,
    }
}

#[derive(Clone, Copy)]
enum TreeMove {
    Up,
    Down,
    Collapse,
    Expand,
    Toggle,
    PageUp,
    PageDown,
    First,
    Last,
    FirstSibling,
    LastSibling,
}

/// Apply a movement and report that nothing else needs to happen.
///
/// No movement may leave the tree with nothing selected. `key_left` pops the
/// last identifier when there is no open node to close, and every vertical
/// move falls back to an empty identifier until the widget has recorded a
/// render. Either one erases the cursor, drops the highlight gutter (shifting
/// every row three columns), and leaves `Enter` inert until an arrow key
/// happens to recover.
fn navigate(view: &mut TreeView, movement: TreeMove) -> BrainDirEffect {
    let previous = view.state_mut().selected().to_vec();
    apply_move(view, movement);
    let state = view.state_mut();
    if state.selected().is_empty() && !previous.is_empty() {
        state.select(previous);
    }
    state.scroll_selected_into_view();
    BrainDirEffect::None
}

/// Run one movement. The sibling jumps read the built items rather than the
/// widget state, so they go through `TreeView` while the rest drive the widget
/// directly.
fn apply_move(view: &mut TreeView, movement: TreeMove) {
    match movement {
        TreeMove::Up => {
            view.state_mut().key_up();
        }
        TreeMove::Down => {
            view.state_mut().key_down();
        }
        TreeMove::Collapse => {
            view.state_mut().key_left();
        }
        TreeMove::Expand => {
            view.state_mut().key_right();
        }
        TreeMove::Toggle => {
            view.state_mut().toggle_selected();
        }
        TreeMove::PageUp => {
            for _ in 0..PAGE {
                view.state_mut().key_up();
            }
        }
        TreeMove::PageDown => {
            for _ in 0..PAGE {
                view.state_mut().key_down();
            }
        }
        TreeMove::First => {
            view.state_mut().select_first();
        }
        TreeMove::Last => {
            view.state_mut().select_last();
        }
        TreeMove::FirstSibling => view.select_first_sibling(),
        TreeMove::LastSibling => view.select_last_sibling(),
    }
}

/// The selected path when it is a real entry, filtering out the `../` row so
/// an entry command never targets it.
fn entry_selection(view: &TreeView) -> Option<PathBuf> {
    let path = view.selected_path()?;
    (!view.is_parent_row(&path)).then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entry::{Bucket, Entry};
    use ratatui::{Terminal, backend::TestBackend};
    use std::path::Path;

    fn entries() -> Vec<Entry> {
        vec![
            Entry {
                path: PathBuf::from("/brain/projects/atlas"),
                display: "~/brain/projects/atlas".to_owned(),
                bucket: Bucket::Projects,
                is_dir: true,
                is_hidden: false,
            },
            Entry {
                path: PathBuf::from("/brain/projects/atlas/plan.md"),
                display: "~/brain/projects/atlas/plan.md".to_owned(),
                bucket: Bucket::Projects,
                is_dir: false,
                is_hidden: false,
            },
        ]
    }

    fn view() -> TreeView {
        TreeView::explored(
            &entries(),
            Path::new("/brain"),
            Path::new("/brain/projects/atlas/plan.md"),
            false,
        )
    }

    /// Draw the panel once, so the widget has recorded the identifier list its
    /// vertical moves read. They are inert until it has.
    fn render_once(view: &mut TreeView) {
        let mut terminal = Terminal::new(TestBackend::new(48, 10)).expect("test terminal");
        terminal
            .draw(|frame| crate::tree::view::draw_into(frame, view, frame.area()))
            .expect("draw the tree panel");
    }

    #[test]
    fn enter_opens_the_selected_entry() {
        let mut view = view();
        assert_eq!(
            handle_tree_input(&mut view, KeyCode::Enter, false, false),
            BrainDirEffect::Open(PathBuf::from("/brain/projects/atlas/plan.md"))
        );
    }

    #[test]
    fn ctrl_enter_reveals_the_selected_entry() {
        let mut view = view();
        assert_eq!(
            handle_tree_input(&mut view, KeyCode::Enter, true, false),
            BrainDirEffect::Reveal(PathBuf::from("/brain/projects/atlas/plan.md"))
        );
    }

    #[test]
    fn enter_on_the_parent_row_re_roots_instead_of_opening() {
        // The one case where Enter does not act on an entry: the synthetic ../
        // row is navigation, not a file.
        let mut view = view();
        view.state_mut().select(vec![PathBuf::from("/brain")]);

        assert_eq!(
            handle_tree_input(&mut view, KeyCode::Enter, false, false),
            BrainDirEffect::Reroot(PathBuf::from("/brain"))
        );
    }

    #[test]
    fn escape_and_alt_enter_both_return_to_search() {
        let mut view = view();
        assert_eq!(
            handle_tree_input(&mut view, KeyCode::Esc, false, false),
            BrainDirEffect::BackToSearch
        );
        assert_eq!(
            handle_tree_input(&mut view, KeyCode::Enter, false, true),
            BrainDirEffect::BackToSearch
        );
    }

    #[test]
    fn ctrl_c_quits_the_shell_but_escape_does_not() {
        let mut view = view();
        assert_eq!(
            handle_tree_input(&mut view, KeyCode::Char('c'), true, false),
            BrainDirEffect::Quit
        );
        assert_ne!(
            handle_tree_input(&mut view, KeyCode::Esc, false, false),
            BrainDirEffect::Quit
        );
    }

    #[test]
    fn the_entry_commands_keep_the_keys_they_have_in_search() {
        let mut view = view();
        assert_eq!(
            handle_tree_input(&mut view, KeyCode::Char('g'), true, false),
            BrainDirEffect::ConfirmPdf(PathBuf::from("/brain/projects/atlas/plan.md"))
        );
        assert_eq!(
            handle_tree_input(&mut view, KeyCode::Char('d'), true, false),
            BrainDirEffect::ConfirmDelete(PathBuf::from("/brain/projects/atlas/plan.md"))
        );
        assert_eq!(
            handle_tree_input(&mut view, KeyCode::Char('r'), true, false),
            BrainDirEffect::Refresh
        );
        assert_eq!(
            handle_tree_input(&mut view, KeyCode::Char('p'), true, false),
            BrainDirEffect::OpenPalette
        );
    }

    #[test]
    fn pdf_and_delete_do_nothing_on_the_parent_row() {
        let mut view = view();
        view.state_mut().select(vec![PathBuf::from("/brain")]);

        assert_eq!(
            handle_tree_input(&mut view, KeyCode::Char('g'), true, false),
            BrainDirEffect::None
        );
        assert_eq!(
            handle_tree_input(&mut view, KeyCode::Char('d'), true, false),
            BrainDirEffect::None
        );
    }

    #[test]
    fn right_opens_the_selected_node_and_space_toggles_it() {
        // `key_right` and `toggle_selected` read only the selection, never the
        // identifier list from the last render, so the open set is observable
        // here without drawing anything.
        let mut view = TreeView::explored(
            &entries(),
            Path::new("/brain"),
            Path::new("/brain/projects/atlas"),
            false,
        );
        let atlas = vec![PathBuf::from("/brain/projects/atlas")];
        assert!(view.state.opened().is_empty(), "nothing starts open");

        assert_eq!(
            handle_tree_input(&mut view, KeyCode::Right, false, false),
            BrainDirEffect::None
        );
        assert!(
            view.state.opened().contains(&atlas),
            "\u{2192} opens the selected directory"
        );

        assert_eq!(
            handle_tree_input(&mut view, KeyCode::Char(' '), false, false),
            BrainDirEffect::None
        );
        assert!(
            !view.state.opened().contains(&atlas),
            "Space closes it again"
        );

        assert_eq!(
            handle_tree_input(&mut view, KeyCode::Char(' '), false, false),
            BrainDirEffect::None
        );
        assert!(view.state.opened().contains(&atlas), "and opens it back");
    }

    #[test]
    fn collapsing_a_top_level_row_keeps_it_selected() {
        // With nothing open, `key_left` has no node to close and falls through
        // to popping the last identifier, which on a depth-0 row leaves no
        // cursor at all: no highlight, every row shifted three columns, and
        // Enter inert until an arrow key recovers.
        let mut view = TreeView::explored(
            &entries(),
            Path::new("/brain"),
            Path::new("/brain/projects/atlas"),
            false,
        );
        assert!(view.state.opened().is_empty(), "nothing to collapse");

        assert_eq!(
            handle_tree_input(&mut view, KeyCode::Left, false, false),
            BrainDirEffect::None
        );

        assert_eq!(
            view.selected_path(),
            Some(PathBuf::from("/brain/projects/atlas"))
        );
    }

    #[test]
    fn collapsing_an_open_node_still_closes_it() {
        let mut view = view();
        let atlas = vec![PathBuf::from("/brain/projects/atlas")];
        view.state.select(atlas.clone());
        assert!(view.state.opened().contains(&atlas));

        assert_eq!(
            handle_tree_input(&mut view, KeyCode::Left, false, false),
            BrainDirEffect::None
        );

        assert!(
            !view.state.opened().contains(&atlas),
            "\u{2190} still collapses an open node"
        );
        assert_eq!(
            view.selected_path(),
            Some(PathBuf::from("/brain/projects/atlas")),
            "and collapsing does not move the cursor"
        );
    }

    #[test]
    fn movement_keys_produce_no_effect_and_always_leave_a_cursor() {
        // Before a render these moves cannot be observed by where they land:
        // the widget has no identifier list to move through. What they must
        // never do is observable, and is the whole bug.
        let mut view = view();
        let selected = view.selected_path();

        for code in [
            KeyCode::Up,
            KeyCode::Down,
            KeyCode::PageUp,
            KeyCode::PageDown,
            KeyCode::Home,
            KeyCode::End,
            // The vertical aliases are inert before a render for the same
            // reason the arrows are; `h` / `l` are not (they collapse and
            // expand), so they are exercised by the alias test instead.
            KeyCode::Char('j'),
            KeyCode::Char('k'),
            KeyCode::Char('H'),
            KeyCode::Char('L'),
        ] {
            assert_eq!(
                handle_tree_input(&mut view, code, false, false),
                BrainDirEffect::None,
                "{code:?} is navigation, not a command"
            );
            assert_eq!(
                view.selected_path(),
                selected,
                "{code:?} must not leave the tree with nothing selected"
            );
        }
    }

    #[test]
    fn ctrl_j_and_ctrl_k_move_the_selection_like_the_search_view() {
        // Drawn once, the vertical moves really do step through the visible
        // rows: `../`, `atlas`, and the open directory's `plan.md`.
        let mut view = view();
        render_once(&mut view);
        assert_eq!(
            view.selected_path(),
            Some(PathBuf::from("/brain/projects/atlas/plan.md"))
        );

        assert_eq!(
            handle_tree_input(&mut view, KeyCode::Char('k'), true, false),
            BrainDirEffect::None
        );
        assert_eq!(
            view.selected_path(),
            Some(PathBuf::from("/brain/projects/atlas")),
            "Ctrl+K moves up one visible row"
        );

        assert_eq!(
            handle_tree_input(&mut view, KeyCode::Char('j'), true, false),
            BrainDirEffect::None
        );
        assert_eq!(
            view.selected_path(),
            Some(PathBuf::from("/brain/projects/atlas/plan.md")),
            "Ctrl+J moves back down"
        );
    }

    #[test]
    fn typing_an_unbound_character_does_nothing_because_the_tree_has_no_query() {
        let mut view = view();
        for character in ['a', 'Z', '/', '?'] {
            assert_eq!(
                handle_tree_input(&mut view, KeyCode::Char(character), false, false),
                BrainDirEffect::None
            );
        }
    }

    #[test]
    fn hjkl_alias_the_arrow_keys() {
        let mut view = view();
        render_once(&mut view);

        assert_eq!(
            handle_tree_input(&mut view, KeyCode::Char('k'), false, false),
            BrainDirEffect::None
        );
        assert_eq!(
            view.selected_path(),
            Some(PathBuf::from("/brain/projects/atlas")),
            "k moves up one visible row, like the up arrow"
        );

        assert_eq!(
            handle_tree_input(&mut view, KeyCode::Char('j'), false, false),
            BrainDirEffect::None
        );
        assert_eq!(
            view.selected_path(),
            Some(PathBuf::from("/brain/projects/atlas/plan.md")),
            "j moves back down"
        );

        // `l` / `h` open and close, which the open set shows with no render.
        let mut view = TreeView::explored(
            &entries(),
            Path::new("/brain"),
            Path::new("/brain/projects/atlas"),
            false,
        );
        let atlas = vec![PathBuf::from("/brain/projects/atlas")];

        assert_eq!(
            handle_tree_input(&mut view, KeyCode::Char('l'), false, false),
            BrainDirEffect::None
        );
        assert!(
            view.state.opened().contains(&atlas),
            "l expands the selected directory, like the right arrow"
        );

        assert_eq!(
            handle_tree_input(&mut view, KeyCode::Char('h'), false, false),
            BrainDirEffect::None
        );
        assert!(
            !view.state.opened().contains(&atlas),
            "h collapses it again, like the left arrow"
        );
    }

    #[test]
    fn shifted_h_and_l_jump_to_the_first_and_last_sibling() {
        // The level's own ends, not the tree's: Home / End still do that.
        let entries = vec![
            Entry {
                path: PathBuf::from("/brain/projects/atlas"),
                display: "~/brain/projects/atlas".to_owned(),
                bucket: Bucket::Projects,
                is_dir: true,
                is_hidden: false,
            },
            Entry {
                path: PathBuf::from("/brain/projects/atlas/a.md"),
                display: "~/brain/projects/atlas/a.md".to_owned(),
                bucket: Bucket::Projects,
                is_dir: false,
                is_hidden: false,
            },
            Entry {
                path: PathBuf::from("/brain/projects/atlas/b.md"),
                display: "~/brain/projects/atlas/b.md".to_owned(),
                bucket: Bucket::Projects,
                is_dir: false,
                is_hidden: false,
            },
        ];
        let mut view = TreeView::explored(
            &entries,
            Path::new("/brain"),
            Path::new("/brain/projects/atlas/b.md"),
            false,
        );

        assert_eq!(
            handle_tree_input(&mut view, KeyCode::Char('H'), false, false),
            BrainDirEffect::None
        );
        assert_eq!(
            view.selected_path(),
            Some(PathBuf::from("/brain/projects/atlas/a.md"))
        );

        assert_eq!(
            handle_tree_input(&mut view, KeyCode::Char('L'), false, false),
            BrainDirEffect::None
        );
        assert_eq!(
            view.selected_path(),
            Some(PathBuf::from("/brain/projects/atlas/b.md")),
            "and never leaves the directory it started in"
        );
    }

    #[test]
    fn dot_toggles_hidden_files_and_ctrl_e_is_left_to_the_app() {
        // Toggling needs a fresh walk, so the tree names an effect rather
        // than doing it: the entries it holds have no dotted names at all.
        let mut view = view();

        assert_eq!(
            handle_tree_input(&mut view, KeyCode::Char('.'), false, false),
            BrainDirEffect::ToggleHiddenFiles
        );
        // Ctrl+E is not the tree's: it is an app-level view jump, so the tree
        // must leave it alone for `main_view::ctrl_opens_explorer` upstream.
        assert_eq!(
            handle_tree_input(&mut view, KeyCode::Char('e'), true, false),
            BrainDirEffect::None
        );
    }
}
```

with:

```rust
use super::BrainTree;

#[cfg(test)]
mod tests;

/// Takes one key.
///
/// brain answers Enter itself, before the toolkit does: on a directory it opens
/// Finder, and Space opens the directory here.
pub(crate) fn handle_tree_input(tree: &mut BrainTree, key: &KeyEvent) -> BrainDirEffect {
    let has_ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let has_alt = key.modifiers.contains(KeyModifiers::ALT);
    let of_entry = |effect: fn(PathBuf) -> BrainDirEffect| {
        tree.selected_path().map_or(BrainDirEffect::None, effect)
    };
    match key.code {
        KeyCode::Char('c') if has_ctrl => BrainDirEffect::Quit,
        // The tree is somewhere a person goes into, so Esc comes back out.
        KeyCode::Esc => BrainDirEffect::BackToSearch,
        KeyCode::Enter if has_alt => BrainDirEffect::BackToSearch,
        KeyCode::Enter if tree.selected_path().is_none() => {
            tree.go_up();
            BrainDirEffect::None
        }
        KeyCode::Enter if has_ctrl => of_entry(BrainDirEffect::Reveal),
        KeyCode::Enter => of_entry(BrainDirEffect::Open),
        KeyCode::Char('p') if has_ctrl => BrainDirEffect::OpenPalette,
        KeyCode::Char('r') if has_ctrl => BrainDirEffect::Refresh,
        KeyCode::Char('g') if has_ctrl => of_entry(BrainDirEffect::ConfirmPdf),
        KeyCode::Char('d') if has_ctrl => of_entry(BrainDirEffect::ConfirmDelete),
        KeyCode::Char('.') if !has_ctrl && !has_alt => BrainDirEffect::ToggleHiddenFiles,
        _ => {
            let _ = tree.state.handle_key(key);
            BrainDirEffect::None
        }
    }
}
```

The help says what a second press does.

In `src/tasks/shortcuts/directory.rs`, replace:

```rust
        "expand",
        "Expand the highlighted directory",
```

with:

```rust
        "expand",
        "Expand the highlighted directory, or go to the first entry of an expanded one",
```

In `src/tasks/shortcuts/directory.rs`, replace:

```rust
        "First row of the same directory",
```

with:

```rust
        "First entry of the same directory. Home goes to the first row, ../ among them",
```

In `src/tasks/shortcuts/directory.rs`, replace:

```rust
        "Last row of the same directory",
```

with:

```rust
        "Last entry of the same directory",
```

Create `src/tree/input/tests.rs`:

```rust
use std::path::{Path, PathBuf};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::handle_tree_input;
use crate::tree::BrainTree;
use crate::tree::tests::{entries, entry, open_on};
use crate::tui::state::BrainDirEffect;

const PLAN: &str = "/brain/projects/atlas/plan.md";

fn plain(tree: &mut BrainTree, code: KeyCode) -> BrainDirEffect {
    handle_tree_input(tree, &KeyEvent::new(code, KeyModifiers::NONE))
}

fn with_ctrl(tree: &mut BrainTree, code: KeyCode) -> BrainDirEffect {
    handle_tree_input(tree, &KeyEvent::new(code, KeyModifiers::CONTROL))
}

fn with_alt(tree: &mut BrainTree, code: KeyCode) -> BrainDirEffect {
    handle_tree_input(tree, &KeyEvent::new(code, KeyModifiers::ALT))
}

/// The tree with `../` highlighted.
fn on_the_way_up() -> BrainTree {
    let mut tree = open_on(&entries(), PLAN);
    assert_eq!(plain(&mut tree, KeyCode::Home), BrainDirEffect::None);
    assert_eq!(tree.selected_path(), None);
    tree
}

#[test]
fn enter_opens_a_file_and_a_directory_and_ctrl_enter_reveals_them() {
    for path in [PLAN, "/brain/projects/atlas"] {
        let mut tree = open_on(&entries(), path);
        let path = PathBuf::from(path);
        assert_eq!(
            plain(&mut tree, KeyCode::Enter),
            BrainDirEffect::Open(path.clone())
        );
        assert_eq!(
            with_ctrl(&mut tree, KeyCode::Enter),
            BrainDirEffect::Reveal(path.clone())
        );
        assert_eq!(tree.selected_path(), Some(path), "it stays");
    }
}

#[test]
fn only_space_and_the_arrows_open_a_directory_here() {
    let mut tree = open_on(&entries(), "/brain/projects/atlas");
    for (open, close) in [(' ', ' '), ('l', 'h')] {
        assert_eq!(
            plain(&mut tree, KeyCode::Char(open)),
            BrainDirEffect::None,
            "{open:?}"
        );
        plain(&mut tree, KeyCode::Down);
        assert_eq!(tree.selected_path(), Some(PathBuf::from(PLAN)), "{open:?}");
        plain(&mut tree, KeyCode::Up);
        plain(&mut tree, KeyCode::Char(close));
        plain(&mut tree, KeyCode::Down);
        let below = tree.selected_path();
        assert_eq!(below, Some(PathBuf::from("/brain/projects/loose.md")));
        plain(&mut tree, KeyCode::Up);
    }
}

#[test]
fn right_goes_into_an_open_directory() {
    for code in [KeyCode::Right, KeyCode::Char('l')] {
        let mut tree = open_on(&entries(), "/brain/projects/atlas");
        plain(&mut tree, code);
        let opened = tree.selected_path();
        assert_eq!(opened, Some(PathBuf::from("/brain/projects/atlas")));
        plain(&mut tree, code);
        assert_eq!(tree.selected_path(), Some(PathBuf::from(PLAN)));
    }
}

#[test]
fn right_stays_on_a_file_and_on_an_empty_directory() {
    let mut entries = entries();
    entries.push(entry("empty/"));
    for path in ["/brain/projects/empty", "/brain/projects/loose.md"] {
        let mut tree = open_on(&entries, path);
        for code in [KeyCode::Right, KeyCode::Char('l'), KeyCode::Right] {
            plain(&mut tree, code);
            assert_eq!(tree.selected_path(), Some(PathBuf::from(path)), "{code:?}");
        }
    }
}

#[test]
fn capital_h_goes_to_the_first_entry_and_home_to_the_way_up() {
    let mut tree = open_on(&entries(), "/brain/projects/loose.md");
    plain(&mut tree, KeyCode::Char('H'));
    let first = tree.selected_path();
    assert_eq!(first, Some(PathBuf::from("/brain/projects/atlas")));
    plain(&mut tree, KeyCode::Char('L'));
    let last = tree.selected_path();
    assert_eq!(last, Some(PathBuf::from("/brain/projects/loose.md")));
    plain(&mut tree, KeyCode::Home);
    assert_eq!(tree.selected_path(), None);
}

#[test]
fn enter_on_the_way_up_goes_up_and_never_above_the_brain_root() {
    for modifiers in [KeyModifiers::NONE, KeyModifiers::CONTROL] {
        let mut tree = on_the_way_up();
        let enter = KeyEvent::new(KeyCode::Enter, modifiers);
        assert_eq!(handle_tree_input(&mut tree, &enter), BrainDirEffect::None);
        assert_eq!(tree.root(), Path::new("/brain"));
        assert_eq!(tree.selected_path(), Some(PathBuf::from("/brain/projects")));

        plain(&mut tree, KeyCode::Home);
        assert!(tree.selected_path().is_some(), "no `../` at the top");
    }
}

#[test]
fn the_way_up_is_never_made_a_pdf_or_deleted() {
    let mut tree = on_the_way_up();
    for letter in ['g', 'd'] {
        let effect = with_ctrl(&mut tree, KeyCode::Char(letter));
        assert_eq!(effect, BrainDirEffect::None, "{letter}");
    }
}

#[test]
fn escape_and_alt_enter_go_back_to_the_search_and_ctrl_c_quits() {
    let mut tree = open_on(&entries(), PLAN);
    let back = BrainDirEffect::BackToSearch;
    assert_eq!(plain(&mut tree, KeyCode::Esc), back);
    assert_eq!(with_alt(&mut tree, KeyCode::Enter), back);
    assert_eq!(
        with_ctrl(&mut tree, KeyCode::Char('c')),
        BrainDirEffect::Quit
    );
}

#[test]
fn the_entry_commands_keep_the_keys_they_have_in_the_search() {
    let mut tree = open_on(&entries(), PLAN);
    let path = PathBuf::from(PLAN);
    let expected = [
        ('p', BrainDirEffect::OpenPalette),
        ('r', BrainDirEffect::Refresh),
        ('g', BrainDirEffect::ConfirmPdf(path.clone())),
        ('d', BrainDirEffect::ConfirmDelete(path)),
    ];
    for (letter, effect) in expected {
        assert_eq!(with_ctrl(&mut tree, KeyCode::Char(letter)), effect);
    }
}

#[test]
fn a_dot_shows_hidden_files_and_a_chord_with_it_does_nothing() {
    let mut tree = open_on(&entries(), PLAN);
    let dot = KeyCode::Char('.');
    assert_eq!(plain(&mut tree, dot), BrainDirEffect::ToggleHiddenFiles);
    assert_eq!(with_alt(&mut tree, dot), BrainDirEffect::None);
    assert_eq!(with_ctrl(&mut tree, dot), BrainDirEffect::None);
}

#[test]
fn ctrl_j_and_ctrl_k_move_as_in_the_search() {
    let mut tree = open_on(&entries(), PLAN);
    with_ctrl(&mut tree, KeyCode::Char('j'));
    let below = tree.selected_path();
    assert_eq!(below, Some(PathBuf::from("/brain/projects/loose.md")));
    with_ctrl(&mut tree, KeyCode::Char('k'));
    assert_eq!(tree.selected_path(), Some(PathBuf::from(PLAN)));
}

#[test]
fn an_empty_tree_answers_nothing() {
    let mut tree = open_on(&[], PLAN);
    plain(&mut tree, KeyCode::Down);
    for code in [KeyCode::Enter, KeyCode::Char(' '), KeyCode::End] {
        assert_eq!(plain(&mut tree, code), BrainDirEffect::None, "{code:?}");
    }
    assert_eq!(tree.selected_path(), None);
}
```

- [ ] **Step 5: Draw it like the search**

In `src/tree/view.rs`, replace:

```rust
//! Rendering the tree panel: header / separator / tree / footer, in the same
//! bordered sub-rect the search panel uses so the two sub-views are visually
//! interchangeable.
```

with:

```rust
//! The tree panel: a line with where the tree is, the tree, and the keys. The
//! search has its parts at the same places.
```

In `src/tree/view.rs`, replace:

```rust
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    widgets::Paragraph,
};
use tui_tree_widget::Tree;

use crate::render;
use crate::tasks::shortcuts::tree_footer_line;

use super::TreeView;

/// Draw the tree into `area`.
///
/// The items and the widget state are borrowed as separate fields rather than
/// through `items()` / `state_mut()`, because the widget holds the item slice
/// while the state is borrowed mutably.
pub(crate) fn draw_into(f: &mut Frame, view: &mut TreeView, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // header
            Constraint::Length(1), // separator
            Constraint::Min(1),    // tree
            Constraint::Length(1), // footer
        ])
        .split(area);

    let theme = &view.theme;
    let header = header_text(view.root(), view.brain_root());
    f.render_widget(
        Paragraph::new(render::tree_header_line(theme, &header, view.items().len())),
        chunks[0],
    );
    f.render_widget(
        Paragraph::new(render::separator_line(theme, area.width as usize)),
        chunks[1],
    );

    // Read before the field borrows below, because it needs the whole view.
    // One `Style` per frame, computed from the selected row's kind: no item
    // rebuild and nothing allocated to make the cursor's row its own colour.
    let highlight = view.selected_row_style();

    // `Tree::new` only errors on duplicate identifiers, which distinct
    // absolute paths cannot produce. Borrowing `view.items`/`view.state` as
    // separate fields (rather than through the `items()`/`state_mut()`
    // methods) keeps the tree's borrow of the item slice disjoint from the
    // mutable borrow of the widget state below.
    if let Ok(tree) = Tree::new(&view.items) {
        let tree = tree
            .highlight_style(highlight)
            .highlight_symbol(" ❯ ")
            .node_closed_symbol("▸ ")
            .node_open_symbol("▾ ")
            .node_no_children_symbol("  ");
        f.render_stateful_widget(tree, chunks[2], &mut view.state);
    }

    f.render_widget(
        Paragraph::new(tree_footer_line(theme, chunks[3].width)),
        chunks[3],
    );
```

with:

```rust
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};

use crate::render;
use crate::render::theme::lift_highlighted_text;
use crate::tasks::shortcuts::tree_footer_line;

use super::BrainTree;

#[cfg(test)]
mod tests;

pub(crate) fn draw_into(f: &mut Frame, tree: &mut BrainTree, area: Rect) {
    let [header, separator, rows, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(1),
    ])
    .areas(area);
    let theme = tree.theme;
    let place = header_text(tree.root(), tree.brain_root());
    let line = render::tree_header_line(&theme, &place, tree.num_top_rows());
    f.render_widget(line, header);
    let line = render::separator_line(&theme, usize::from(separator.width));
    f.render_widget(line, separator);
    f.render_widget(tree.state.to_widget_mut(&theme), rows);
    lift_highlighted_text(f, &theme, rows);
    f.render_widget(tree_footer_line(&theme, footer.width), footer);
```

In `src/tree/view.rs`, delete:

```rust

#[cfg(test)]
mod tests {
    use avandar_tui_kit::widgets::style::{Oklab, Role};

    use super::*;
    use crate::entry::{Bucket, Entry};
    use crate::render::theme::create_dark_theme;
    use crate::tree::kind::FileKind;
    use ratatui::{
        Terminal,
        backend::TestBackend,
        buffer::{Buffer, Cell},
        style::{Color, Modifier},
    };
    use std::path::PathBuf;

    /// `is_hidden` is derived from the name, exactly as `entry::collect`
    /// derives it, so a dotted fixture is hidden without a third argument.
    fn entry(path: &str, is_dir: bool) -> Entry {
        let path = PathBuf::from(path);
        let display = path.display().to_string();
        let is_hidden = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with('.'));
        Entry {
            path,
            display,
            bucket: Bucket::Projects,
            is_dir,
            is_hidden,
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

    /// Draw the panel and hand back the cells, so a test can read the style a
    /// row was painted with and not only its text.
    fn rendered_buffer(view: &mut TreeView, width: u16, height: u16) -> Buffer {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("test terminal");
        terminal
            .draw(|frame| draw_into(frame, view, frame.area()))
            .expect("draw the tree panel");
        terminal.backend().buffer().clone()
    }

    /// Render the panel and return its rows as plain strings, so the test
    /// asserts on what a reader would actually see.
    fn rendered_rows(view: &mut TreeView, width: u16, height: u16) -> Vec<String> {
        let buffer = rendered_buffer(view, width, height);
        (0..height)
            .map(|y| {
                (0..width)
                    .map(|x| buffer[(x, y)].symbol().to_owned())
                    .collect::<String>()
                    .trim_end()
                    .to_owned()
            })
            .collect()
    }

    /// The first cell of `needle` on screen. Matching cell-by-cell rather than
    /// through a joined string keeps the column honest whatever the glyphs are.
    fn cell_of(buffer: &Buffer, width: u16, height: u16, needle: &str) -> Cell {
        let wanted: Vec<String> = needle.chars().map(|c| c.to_string()).collect();
        for y in 0..height {
            let row: Vec<String> = (0..width)
                .map(|x| buffer[(x, y)].symbol().to_owned())
                .collect();
            if let Some(start) = row
                .windows(wanted.len())
                .position(|window| window == wanted.as_slice())
            {
                let column = u16::try_from(start).expect("a column inside the test terminal");
                return buffer[(column, y)].clone();
            }
        }
        panic!("{needle:?} is not on screen");
    }

    #[test]
    fn the_panel_draws_a_header_the_tree_and_a_footer() {
        let entries = vec![
            entry("/brain/projects/atlas", true),
            entry("/brain/projects/atlas/plan.md", false),
            entry("/brain/projects/loose.md", false),
        ];
        let mut view = TreeView::explored(
            &entries,
            Path::new("/brain"),
            Path::new("/brain/projects/atlas/plan.md"),
            false,
        );

        let rows = rendered_rows(&mut view, 48, 10);
        let screen = rows.join("\n");

        assert!(
            rows[0].contains("tree \u{b7} projects"),
            "header: {:?}",
            rows[0]
        );
        assert!(rows[0].contains("items"), "header count: {:?}", rows[0]);
        // The ../ row, the expanded directory, its child, and the loose file.
        assert!(screen.contains("../"), "{screen}");
        assert!(screen.contains("atlas"), "{screen}");
        assert!(screen.contains("plan.md"), "{screen}");
        assert!(screen.contains("loose.md"), "{screen}");
        assert!(rows[9].contains("open"), "footer: {:?}", rows[9]);
    }

    #[test]
    fn a_collapsed_directory_renders_closed_and_hides_its_children() {
        // Nothing is opened, so the child must not be on screen: that is what
        // makes the tree a tree rather than the flat search list.
        let entries = vec![
            entry("/brain/projects/atlas", true),
            entry("/brain/projects/atlas/plan.md", false),
        ];
        let mut view = TreeView::empty(Path::new("/brain"), create_dark_theme());
        view.rebuild(&entries, Path::new("/brain/projects"));

        let screen = rendered_rows(&mut view, 48, 10).join("\n");

        assert!(screen.contains("\u{25b8} atlas"), "closed marker: {screen}");
        assert!(
            !screen.contains("plan.md"),
            "child must stay hidden: {screen}"
        );
    }

    #[test]
    fn the_header_names_the_sub_view_and_the_current_root() {
        assert_eq!(
            header_text(Path::new("/brain/projects"), Path::new("/brain")),
            "tree · projects"
        );
    }

    #[test]
    fn at_the_brain_root_the_header_says_so_rather_than_showing_an_empty_path() {
        assert_eq!(
            header_text(Path::new("/brain"), Path::new("/brain")),
            "tree · all"
        );
    }

    #[test]
    fn a_nested_root_shows_its_full_brain_relative_path() {
        assert_eq!(
            header_text(Path::new("/brain/projects/atlas"), Path::new("/brain")),
            "tree · projects/atlas"
        );
    }

    #[test]
    fn a_root_outside_the_brain_falls_back_rather_than_rendering_nothing() {
        assert_eq!(
            header_text(Path::new("/etc"), Path::new("/brain")),
            "tree · all"
        );
    }

    #[test]
    fn every_row_is_coloured_by_what_it_is() {
        let entries = vec![
            entry("/brain/projects/atlas", true),
            entry("/brain/projects/plan.md", false),
            entry("/brain/projects/data.json", false),
        ];
        let mut view = TreeView::empty(Path::new("/brain"), create_dark_theme());
        view.rebuild(&entries, Path::new("/brain/projects"));

        let buffer = rendered_buffer(&mut view, 48, 10);

        assert_eq!(
            cell_of(&buffer, 48, 10, "atlas/").fg,
            color(Role::Accent),
            "a directory reads as one by its slash and its hue"
        );
        assert_eq!(cell_of(&buffer, 48, 10, "plan.md").fg, color(Role::Value));
        assert_eq!(
            cell_of(&buffer, 48, 10, "data.json").fg,
            color(Role::Warning)
        );
        assert_eq!(
            cell_of(&buffer, 48, 10, "../").fg,
            color(Role::Faint),
            "the ../ row is navigation, not content"
        );
    }

    #[test]
    fn a_hidden_row_is_dimmed_but_keeps_its_kind_colour() {
        // A hidden row is only on screen once it has been asked for, so the
        // colour test has to ask: the dimming is what it looks like *then*.
        let entries = vec![entry("/brain/projects/.config.json", false)];
        let mut view = TreeView::empty(Path::new("/brain"), create_dark_theme());
        view.set_show_hidden(true);
        view.rebuild(&entries, Path::new("/brain/projects"));

        let buffer = rendered_buffer(&mut view, 48, 10);
        let cell = cell_of(&buffer, 48, 10, ".config.json");

        assert_eq!(
            cell.fg,
            color(Role::Warning),
            "the hue still says what the thing is"
        );
        assert!(
            cell.modifier.contains(Modifier::DIM),
            "the dimming says it is normally out of sight"
        );
    }

    /// The perceived lightness of a painted cell's foreground.
    fn lightness_of(cell: &Cell) -> f64 {
        Oklab::from_color(cell.fg)
            .expect("the tree palette is all RGB")
            .lightness
    }

    /// Two directories and two notes, so each kind has an unselected row of
    /// the same kind to be compared against.
    fn pairs() -> Vec<Entry> {
        vec![
            entry("/brain/projects/atlas", true),
            entry("/brain/projects/beacon", true),
            entry("/brain/projects/plan.md", false),
            entry("/brain/projects/second.md", false),
        ]
    }

    #[test]
    fn the_selected_row_is_painted_a_brighter_version_of_its_kind_colour() {
        let entries = pairs();
        let mut view = TreeView::empty(Path::new("/brain"), create_dark_theme());
        view.rebuild(&entries, Path::new("/brain/projects"));
        view.state_mut()
            .select(vec![PathBuf::from("/brain/projects/plan.md")]);

        let buffer = rendered_buffer(&mut view, 48, 10);
        let selected = cell_of(&buffer, 48, 10, "plan.md");
        let unselected = cell_of(&buffer, 48, 10, "second.md");

        assert_eq!(
            unselected.fg,
            color(Role::Value),
            "an unselected note keeps the palette's own note colour"
        );
        assert!(
            lightness_of(&selected) > lightness_of(&unselected),
            "the cursor's row must be visibly lighter: {:?} vs {:?}",
            selected.fg,
            unselected.fg
        );
        assert_eq!(
            selected.fg,
            render::tree_row_selected_style(&create_dark_theme(), FileKind::Note, false)
                .fg
                .expect("the selected style names a foreground"),
            "the lift is the one the palette defines, not a second opinion"
        );
    }

    #[test]
    fn a_selected_directory_is_brighter_cyan_than_an_unselected_one() {
        // The case that motivated the change: a directory's base style is
        // already bold, so bolding the cursor's row said nothing. Only the
        // colour can.
        let entries = pairs();
        let mut view = TreeView::empty(Path::new("/brain"), create_dark_theme());
        view.rebuild(&entries, Path::new("/brain/projects"));
        view.state_mut()
            .select(vec![PathBuf::from("/brain/projects/atlas")]);

        let buffer = rendered_buffer(&mut view, 48, 10);
        let selected = cell_of(&buffer, 48, 10, "atlas/");
        let unselected = cell_of(&buffer, 48, 10, "beacon/");

        assert_eq!(unselected.fg, color(Role::Accent));
        assert_ne!(
            selected.fg,
            color(Role::Accent),
            "a highlighted directory that is still plain cyan is the bug"
        );
        assert!(
            lightness_of(&selected) > lightness_of(&unselected),
            "the cursor's directory must be lighter: {:?} vs {:?}",
            selected.fg,
            unselected.fg
        );
        assert!(
            selected.modifier.contains(Modifier::BOLD),
            "the weight the row already had is not taken away"
        );
    }

    #[test]
    fn only_the_selected_row_takes_the_selection_background() {
        let entries = pairs();
        let mut view = TreeView::empty(Path::new("/brain"), create_dark_theme());
        view.rebuild(&entries, Path::new("/brain/projects"));
        view.state_mut()
            .select(vec![PathBuf::from("/brain/projects/atlas")]);

        let buffer = rendered_buffer(&mut view, 48, 10);

        assert_eq!(cell_of(&buffer, 48, 10, "atlas/").bg, selected_background());
        assert_ne!(
            cell_of(&buffer, 48, 10, "beacon/").bg,
            selected_background()
        );
        assert_ne!(
            cell_of(&buffer, 48, 10, "plan.md").bg,
            selected_background()
        );
    }
}
```

Create `src/tree/view/tests.rs`:

```rust
use std::path::Path;

use avandar_tui_kit::widgets::style::{Oklab, Role};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::{Buffer, Cell};
use ratatui::style::{Color, Modifier};

use super::{draw_into, header_text};
use crate::render::theme::{create_dark_theme, create_theme};
use crate::tree::BrainTree;
use crate::tree::tests::{entries, entry, open_on};

const HEIGHT: u16 = 10;

fn drawn(tree: &mut BrainTree) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(48, HEIGHT)).unwrap();
    terminal
        .draw(|frame| draw_into(frame, tree, frame.area()))
        .unwrap();
    terminal.backend().buffer().clone()
}

fn rows(buffer: &Buffer) -> Vec<String> {
    let row = |y| (0..48).map(|x| buffer[(x, y)].symbol()).collect();
    (0..HEIGHT).map(row).collect()
}

/// The first cell of the row that shows `name`, after the marks.
fn cell_of(buffer: &Buffer, name: &str) -> Cell {
    let rows = rows(buffer);
    let y = rows.iter().position(|row| row.contains(name)).unwrap();
    let x = rows[y].chars().position(|one| name.starts_with(one));
    buffer[(
        u16::try_from(x.unwrap()).unwrap(),
        u16::try_from(y).unwrap(),
    )]
        .clone()
}

fn color(role: Role) -> Color {
    create_dark_theme().style(role).fg.unwrap()
}

fn lightness(color: Color) -> f64 {
    Oklab::from_color(color).unwrap().lightness
}

#[test]
fn the_panel_has_a_line_with_the_place_the_tree_and_the_keys() {
    let mut tree = open_on(&entries(), "/brain/projects/atlas/plan.md");
    let rows = rows(&drawn(&mut tree));

    assert!(rows[0].contains("BRAIN · tree · projects · 3 items"));
    assert!(rows[2].starts_with("    ../ "), "{rows:?}");
    assert!(rows[3].starts_with("  ▾ atlas/ "), "{rows:?}");
    assert!(rows[4].starts_with("›     plan.md "), "{rows:?}");
    assert!(rows[5].starts_with("    loose.md "), "{rows:?}");
    assert!(rows[9].contains("open"), "{rows:?}");
}

#[test]
fn the_way_up_is_muted() {
    let mut tree = open_on(&entries(), "/brain/projects/atlas/plan.md");
    let cell = cell_of(&drawn(&mut tree), "../");
    assert_eq!(cell.fg, color(Role::Muted));
}

#[test]
fn the_place_is_below_the_brain_root_and_all_at_it() {
    let brain = Path::new("/brain");
    let place = |root| header_text(Path::new(root), brain);
    assert_eq!(place("/brain"), "tree · all");
    assert_eq!(place("/brain/projects/atlas"), "tree · projects/atlas");
    assert_eq!(place("/elsewhere"), "tree · all");
}

#[test]
fn every_row_has_the_color_of_its_kind_and_a_hidden_one_is_dim() {
    let names = [
        "atlas/",
        "run.sh",
        "table.csv",
        "paper.pdf",
        "old.zip",
        ".note.md",
    ];
    let mut tree = open_on(&names.map(entry), "/brain/projects/atlas");
    drawn(&mut tree);
    tree.scroll_by(-1);
    let buffer = drawn(&mut tree);

    let expected = [
        ("atlas/", Role::Accent),
        ("run.sh", Role::Success),
        ("table.csv", Role::Warning),
        ("paper.pdf", Role::Info),
        ("old.zip", Role::Error),
        (".note.md", Role::Value),
    ];
    for (name, role) in expected {
        let cell = cell_of(&buffer, name);
        assert_eq!(cell.fg, color(role), "{name}");
        let is_dim = cell.modifier.contains(Modifier::DIM);
        assert_eq!(is_dim, name.starts_with('.'), "{name}");
    }
}

#[test]
fn the_highlighted_row_has_a_band_and_a_brighter_tone_of_its_own_color() {
    let band = create_dark_theme().style(Role::Selected).bg.unwrap();
    for (name, path, role) in [
        ("atlas/", "/brain/projects/atlas", Role::Accent),
        ("loose.md", "/brain/projects/loose.md", Role::Value),
    ] {
        let mut tree = open_on(&entries(), path);
        let buffer = drawn(&mut tree);
        let cell = cell_of(&buffer, name);
        assert_eq!(cell.bg, band, "{name}");
        assert_ne!(cell.fg, color(role), "{name}");
        assert!(lightness(cell.fg) > lightness(color(role)), "{name}");

        let with_band = |y| buffer[(47, y)].bg == band;
        assert_eq!((0..HEIGHT).filter(|y| with_band(*y)).count(), 1, "{name}");
    }
}

#[test]
fn without_a_known_background_or_color_the_highlighted_row_is_reversed() {
    for is_color_disabled in [false, true] {
        let mut tree = open_on(&entries(), "/brain/projects/loose.md");
        tree.set_theme(&entries(), create_theme(None, is_color_disabled));
        let buffer = drawn(&mut tree);
        let is_reversed = |name| {
            let cell = cell_of(&buffer, name);
            cell.modifier.contains(Modifier::REVERSED)
        };
        assert!(is_reversed("loose.md"), "{is_color_disabled}");
        assert!(!is_reversed("atlas/"), "{is_color_disabled}");
        if is_color_disabled {
            let has_color = |cell: &Cell| cell.fg != Color::Reset || cell.bg != Color::Reset;
            assert!(!buffer.content().iter().any(has_color));
        }
    }
}
```

In `src/render/mod.rs`, replace:

```rust
use self::theme::lifted;

fn primary_bold(theme: &Theme) -> Style {
    theme.style(Role::Value).add_modifier(Modifier::BOLD)
}

/// `style` on the row the cursor is on.
fn on_the_selection(theme: &Theme, style: Style) -> Style {
    theme.selected_over(style).add_modifier(Modifier::BOLD)
```

with:

```rust
fn primary_bold(theme: &Theme) -> Style {
    theme.style(Role::Value).add_modifier(Modifier::BOLD)
```

In `src/render/mod.rs`, delete:

```rust
/// The tree sub-view's fallback highlight, for when no row is selected.
///
/// Unlike the other line builders this returns a bare `Style` rather than a
/// `Line`, because `tui_tree_widget::Tree`'s builder API takes a `Style`
/// directly and the palette still has to be handed across as one. It sets **no
/// foreground** on purpose: the widget paints the highlight over the row it
/// already drew, so naming a colour here would repaint whatever row the
/// widget picked one hue and throw away what `tree_row_style` just said that
/// row is. With a row actually selected there *is* a kind to work from, and
/// `tree_row_selected_style` names a foreground derived from it.
#[must_use]
pub fn selected_row_background(theme: &Theme) -> Style {
    on_the_selection(theme, Style::new())
}

```

In `src/render/mod.rs`, delete:

```rust
        FileKind::ParentRow => theme.style(Role::Faint),
```

In `src/render/mod.rs`, delete:

```rust
}

/// The style for the selected tree row of `kind`.
///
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

In `src/render/mod.rs`, delete:

```rust
    use avandar_tui_kit::widgets::style::Oklab;
```

In `src/render/mod.rs`, replace:

```rust
    const EVERY_KIND: [FileKind; 8] = [
        FileKind::ParentRow,
```

with:

```rust
    const EVERY_KIND: [FileKind; 7] = [
```

In `src/render/mod.rs`, delete:

```rust
    fn the_no_selection_fallback_names_no_foreground() {
        let style = selected_row_background(&create_dark_theme());

        assert_eq!(
            style.fg, None,
            "with no kind to work from, a colour here would repaint whatever row \
             the widget picked"
        );
        assert_eq!(style.bg, create_dark_theme().style(Role::Selected).bg);
        assert!(style.add_modifier.contains(Modifier::BOLD));
    }

    /// The perceived lightness of a style's foreground.
    fn lightness_of(style: Style) -> f64 {
        Oklab::from_color(style.fg.expect("every kind names a foreground"))
            .expect("the palette is all RGB")
            .lightness
    }

    #[test]
    fn the_cursor_brightens_every_kind_of_row() {
        for kind in EVERY_KIND {
            let plain = tree_row_style(&create_dark_theme(), kind, false);
            let selected = tree_row_selected_style(&create_dark_theme(), kind, false);

            assert!(
                lightness_of(selected) > lightness_of(plain),
                "{kind:?} was not brightened: {} -> {}",
                lightness_of(plain),
                lightness_of(selected)
            );
        }
    }

    #[test]
    fn a_selected_directory_differs_from_an_unselected_one_in_colour() {
        // The whole point of the change: a directory is bold either way, so
        // bold was doing nothing to say where the cursor was.
        let plain = tree_row_style(&create_dark_theme(), FileKind::Directory, false);
        let selected = tree_row_selected_style(&create_dark_theme(), FileKind::Directory, false);

        assert_eq!(plain.fg, create_dark_theme().style(Role::Accent).fg);
        assert_ne!(
            selected.fg, plain.fg,
            "a highlighted directory must not look like an unhighlighted one"
        );
        assert!(plain.add_modifier.contains(Modifier::BOLD));
        assert!(selected.add_modifier.contains(Modifier::BOLD));
    }

    #[test]
    fn a_selected_row_carries_the_selection_background_and_bold() {
        for kind in EVERY_KIND {
            let selected = tree_row_selected_style(&create_dark_theme(), kind, false);

            assert_eq!(
                selected.bg,
                create_dark_theme().style(Role::Selected).bg,
                "{kind:?}"
            );
            assert!(selected.add_modifier.contains(Modifier::BOLD), "{kind:?}");
        }
    }

    #[test]
    fn a_hidden_row_stays_dimmed_under_the_cursor() {
        // Hiddenness describes the file, not the cursor. Dropping the dimming
        // on highlight would make a dotted row you are about to act on look
        // like an ordinary one — the one moment it matters most that it does
        // not. The lift is measured from the row's own dimmed colour, so it
        // still brightens relative to itself.
        for kind in EVERY_KIND {
            let hidden = tree_row_selected_style(&create_dark_theme(), kind, true);

            assert!(
                hidden.add_modifier.contains(Modifier::DIM),
                "{kind:?} lost its dimming when highlighted"
            );
            assert!(
                lightness_of(hidden)
                    > lightness_of(tree_row_style(&create_dark_theme(), kind, true)),
                "{kind:?} was not brightened while hidden"
            );
        }
    }

    #[test]
```

In `src/render/theme.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::{Palette, Role, Theme, shift_lightness};
```

with:

```rust
use avandar_tui_kit::widgets::style::{Palette, Role, Theme, shift_lightness};
use ratatui::Frame;
use ratatui::layout::Rect;
```

In `src/render/theme.rs`, replace:

```rust

/// The chosen button of a dialog: text on a fill in the role's color.
```

with:

```rust

/// Moves the text on the band away from the background, cell by cell, so that
/// the highlighted row reads warmer than its neighbors and every word keeps its
/// hue.
pub(crate) fn lift_highlighted_text(f: &mut Frame, theme: &Theme, area: Rect) {
    let Some(band) = theme.style(Role::Selected).bg else {
        return;
    };
    let buffer = f.buffer_mut();
    for position in area.intersection(buffer.area).positions() {
        let cell = &mut buffer[position];
        if cell.bg == band {
            cell.set_fg(lifted_color(theme, cell.fg));
        }
    }
}

/// The chosen button of a dialog: text on a fill in the role's color.
```

In `src/picker/mod.rs`, replace:

```rust
    /// Every entry of the scope, whatever the query is.
```

with:

```rust
    /// Every entry of the scope, whatever the query is.
    #[cfg(test)]
```

In `src/tui/draw/tasks_panel.rs`, replace:

```rust
use crate::render::theme::{lifted, lifted_color};
```

with:

```rust
use crate::render::theme::{lift_highlighted_text, lifted};
```

In `src/tui/draw/tasks_panel.rs`, delete:

```rust
/// Moves the text on the band away from the background, cell by cell, so that
/// the highlighted task reads warmer than its neighbors and every word keeps its
/// hue.
fn lift_highlighted_text(f: &mut Frame, theme: &Theme, area: Rect) {
    let Some(band) = theme.style(Role::Selected).bg else {
        return;
    };
    let buffer = f.buffer_mut();
    for position in area.intersection(buffer.area).positions() {
        let cell = &mut buffer[position];
        if cell.bg == band {
            cell.set_fg(lifted_color(theme, cell.fg));
        }
    }
}

```

- [ ] **Step 6: Keep one reading for both views**

`show_entries` keeps everything where it is, `refresh_entries` puts the search
over every bucket, and `show_scope` starts without a query.

In `src/tui/state/shell.rs`, replace:

```rust
use crate::entry::Entry;
```

with:

```rust
use crate::entry::{Bucket, Entry};
```

In `src/tui/state/shell.rs`, replace:

```rust
    search: crate::picker::App,
    brain_dir_view: BrainDirView,
    tree: crate::tree::TreeView,
```

with:

```rust
    /// The last reading of the brain directory: every bucket, and hidden files
    /// when they are shown. The search and the tree both show it.
    entries: Vec<Entry>,
    /// The bucket the search is over, or every one.
    scope: Option<Bucket>,
    is_showing_hidden: bool,
    search: crate::picker::App,
    brain_dir_view: BrainDirView,
    tree: crate::tree::BrainTree,
```

In `src/tui/state/shell.rs`, replace:

```rust
    /// Flip whether the tree shows dotted names, and re-walk for them.
```

with:

```rust
    /// Flip whether the tree shows dotted names, and read the disk for them.
```

In `src/tui/state/shell.rs`, delete:

```rust
    /// Move the tree's root to this directory and rebuild.
    Reroot(PathBuf),
```

In `src/tui/state/shell.rs`, replace:

```rust
    pub(crate) fn new(
        search: crate::picker::App,
        panel_side: PanelSide,
        brain_root: &Path,
        show_hidden_files: bool,
    ) -> Self {
        let theme = create_theme(None, false);
        let mut tree = crate::tree::TreeView::empty(brain_root, theme);
        // Seeded from portable config, so the tree opens in the state the
        // workspace chose and the palette toggle flips the same field.
        tree.set_show_hidden(show_hidden_files);
```

with:

```rust
    /// `entries` were read with hidden files when `is_showing_hidden` says so,
    /// which is what the workspace's config chose.
    pub(crate) fn new(
        entries: Vec<Entry>,
        panel_side: PanelSide,
        brain_root: &Path,
        is_showing_hidden: bool,
    ) -> Self {
        let theme = create_theme(None, false);
        let tree = crate::tree::BrainTree::new(brain_root, &entries, theme);
        let visible: Vec<Entry> = entries
            .iter()
            .filter(|entry| !entry.is_hidden)
            .cloned()
            .collect();
```

In `src/tui/state/shell.rs`, replace:

```rust
            search,
```

with:

```rust
            entries,
            scope: None,
            is_showing_hidden,
            search: crate::picker::App::new(&visible, ""),
```

In `src/tui/state/shell.rs`, replace:

```rust
        self.tree.set_theme(&self.search.entries(), theme);
```

with:

```rust
        self.tree.set_theme(&self.entries, theme);
```

In `src/tui/state/shell.rs`, replace:

```rust
                BrainDirView::Tree => {
                    let key = match (up, half_page) {
                        (true, false) => KeyCode::Up,
                        (false, false) => KeyCode::Down,
                        (true, true) => KeyCode::PageUp,
                        (false, true) => KeyCode::PageDown,
                    };
                    let _ = self.handle_tree_input(key, false, false);
                }
```

with:

```rust
                BrainDirView::Tree => self.scroll_tree(up, half_page),
```

In `src/tui/state/shell.rs`, delete:

```rust
    }

    pub(crate) fn replace_search_entries(&mut self, entries: &[Entry]) {
        self.search.set_entries(entries);
    }

    pub(crate) fn reload_search_entries(&mut self, entries: &[Entry]) {
        self.search.reload_entries(entries);
```

In `src/tui/state/shell.rs`, replace:

```rust
    use super::{BrainDirEffect, BrainDirView, ShellState};
```

with:

```rust
    use super::{BrainDirEffect, BrainDirView, ShellState};
    use crate::entry::{Bucket, Entry};
```

In `src/tui/state/shell.rs`, replace:

```rust
    fn construction_owns_main_view_focus_layout_search_and_logs() {
        let mut state = ShellState::new(
            crate::picker::App::new(&[], ""),
            PanelSide::Right,
```

with:

```rust
    fn construction_owns_main_view_focus_layout_search_and_logs() {
        let mut state = ShellState::new(
            Vec::new(),
            PanelSide::Right,
```

In `src/tui/state/shell.rs`, replace:

```rust
                crate::picker::App::new(&[], ""),
```

with:

```rust
                Vec::new(),
```

In `src/tui/state/shell.rs`, replace:

```rust
    fn active_tab_selection_resolves_only_open_tabs_and_focuses_the_panel() {
        let mut state = ShellState::new(
            crate::picker::App::new(&[], ""),
            PanelSide::Right,
```

with:

```rust
    fn active_tab_selection_resolves_only_open_tabs_and_focuses_the_panel() {
        let mut state = ShellState::new(
            Vec::new(),
            PanelSide::Right,
```

In `src/tui/state/shell.rs`, replace:

```rust
    fn tab_order_and_slots_stay_inside_shell_navigation() {
        let mut state = ShellState::new(
            crate::picker::App::new(&[], ""),
            PanelSide::Right,
```

with:

```rust
    fn tab_order_and_slots_stay_inside_shell_navigation() {
        let mut state = ShellState::new(
            Vec::new(),
            PanelSide::Right,
```

In `src/tui/state/shell.rs`, replace:

```rust
    fn search_input_stays_local_and_returns_only_external_effects() {
        let mut state = ShellState::new(
            crate::picker::App::new(&[], ""),
            PanelSide::Right,
```

with:

```rust
    fn search_input_stays_local_and_returns_only_external_effects() {
        let mut state = ShellState::new(
            Vec::new(),
            PanelSide::Right,
```

In `src/tui/state/shell.rs`, replace:

```rust
    fn entries_fixture() -> Vec<crate::entry::Entry> {
        vec![crate::entry::Entry {
            path: PathBuf::from("/brain/projects/plan.md"),
            display: "~/brain/projects/plan.md".to_owned(),
            bucket: crate::entry::Bucket::Projects,
```

with:

```rust
    fn entries_fixture() -> Vec<Entry> {
        vec![Entry {
            path: PathBuf::from("/brain/projects/plan.md"),
            display: "~/brain/projects/plan.md".to_owned(),
            bucket: Bucket::Projects,
```

In `src/tui/state/shell.rs`, replace:

```rust
            crate::picker::App::new(&entries_fixture(), ""),
```

with:

```rust
            entries_fixture(),
```

In `src/tui/state/shell.rs`, replace:

```rust
    /// A scope holding one other bucket, the shape a rescope leaves behind.
    fn capture_entries() -> Vec<crate::entry::Entry> {
        vec![crate::entry::Entry {
            path: PathBuf::from("/brain/capture/inbox.md"),
            display: "~/brain/capture/inbox.md".to_owned(),
            bucket: crate::entry::Bucket::Capture,
            is_dir: false,
            is_hidden: false,
        }]
```

with:

```rust
    /// What [`entries_fixture`] has, and one entry of another bucket.
    fn all_entries() -> Vec<Entry> {
        let mut entries = entries_fixture();
        entries.push(Entry {
            path: PathBuf::from("/brain/capture/inbox.md"),
            display: "~/brain/capture/inbox.md".to_owned(),
            bucket: Bucket::Capture,
            is_dir: false,
            is_hidden: false,
        });
        entries
```

In `src/tui/state/shell.rs`, replace:

```rust
        // The tree is built from the picker's own entries, so a search scoped
        // to one bucket opens a tree rooted at that bucket -- which is what
        // puts a `../` row at the top to widen back out. Rebuilding from a
        // fresh all-buckets walk instead would root at the brain root, and the
        // `../` row would never appear at all.
        let mut state = shell_state_with_entries();
```

with:

```rust
        // A search over one bucket opens a tree rooted at that bucket, which is
        // what puts a `../` row at the top to widen back out.
        let mut state = shell_state_with_entries();
        state.show_scope(Some(Bucket::Projects), all_entries());
```

In `src/tui/state/shell.rs`, replace:

```rust
    fn a_target_outside_the_scope_is_opened_from_a_wider_entry_set() {
        // The palette's target picker walks every bucket, so it hands back
        // paths the current scope does not hold. Built from the picker's own
        // entries, such a tree would root at the scoped bucket -- which the
        // target is not under, so nothing would be selected and a tree scoped
        // to an empty bucket would render blank.
        let mut state = ShellState::new(
            crate::picker::App::new(&capture_entries(), ""),
            PanelSide::Right,
            Path::new("/brain"),
            false,
        );

        assert!(state.scope_covers(Path::new("/brain/capture/inbox.md")));
        assert!(!state.scope_covers(Path::new("/brain/projects/plan.md")));

        let mut wide = capture_entries();
        wide.extend(entries_fixture());
        state.show_tree_from(&wide, Path::new("/brain/projects/plan.md"));
```

with:

```rust
    fn a_target_outside_the_scope_opens_the_tree_at_the_brain_root() {
        // The palette asks for an entry of every bucket, so it hands over paths
        // the search is not over.
        let mut state = shell_state_with_entries();
        state.show_scope(Some(Bucket::Capture), all_entries());

        state.show_tree(Path::new("/brain/projects/plan.md"));
```

In `src/tui/state/shell.rs`, replace:

```rust
        state.replace_search_entries(&capture_entries());
        state.resync_tree();

        assert_eq!(state.tree_root(), Path::new("/brain/capture"));
```

with:

```rust
        state.show_scope(Some(Bucket::Capture), all_entries());

        assert_eq!(state.tree_root(), Path::new("/brain/capture"));
        assert_eq!(state.search_entries().len(), 1, "only what is in the scope");
```

In `src/tui/state/shell.rs`, replace:

```rust
    fn a_refresh_moves_the_tree_root_when_the_walk_widened_the_scope() {
        // `Ctrl+R` re-walks every bucket, so the picker widens to the whole
        // brain. The tree has to follow: leaving it on the old narrow root was
        // the one place the two sub-views could disagree about what is loaded.
```

with:

```rust
    fn a_refresh_moves_the_tree_root_when_it_widens_the_scope() {
        // `Ctrl+R` puts the search over every bucket, and the tree follows it
        // with what is highlighted.
```

In `src/tui/state/shell.rs`, replace:

```rust
        let mut wide = entries_fixture();
        wide.extend(capture_entries());
        state.reload_search_entries(&wide);
        state.resync_tree();

        assert_eq!(state.tree_root(), Path::new("/brain"));
```

with:

```rust
        state.refresh_entries(all_entries());

        assert_eq!(state.tree_root(), Path::new("/brain"));
        assert_eq!(
            state.selected_tree_path(),
            Some(PathBuf::from("/brain/projects/plan.md"))
        );
        assert_eq!(state.search_entries().len(), 2);
```

In `src/tui/state/shell.rs`, replace:

```rust
        state.reload_search_entries(&entries_fixture());
        state.resync_tree();
```

with:

```rust
        state.refresh_entries(entries_fixture());
```

In `src/tui/state/shell.rs`, replace:

```rust
        state.select_tree_path(Path::new("/brain"));

        assert_eq!(state.selected_tree_path(), Some(PathBuf::from("/brain")));
```

with:

```rust
        state.handle_tree_input(&KeyCode::Home.into());

        assert_eq!(state.selected_tree_path(), None);
```

In `src/tui/state/shell.rs`, replace:

```rust

        state.show_tree_collapsed(&entries_fixture());
```

with:

```rust

        state.show_tree_closed();
```

In `src/tui/state/shell.rs`, replace:

```rust
    fn the_hidden_files_choice_is_the_trees_and_outlives_reopening_it() {
        let mut state = shell_state_with_entries();
        assert!(!state.tree_show_hidden());

        state.set_tree_show_hidden(true);

        state.show_tree(Path::new("/brain/projects/plan.md"));
        assert!(state.tree_show_hidden(), "exploring keeps the choice");
        state.show_tree_collapsed(&entries_fixture());
        assert!(state.tree_show_hidden(), "so does the explorer");
```

with:

```rust
    fn hidden_files_are_in_the_tree_and_never_in_the_search() {
        let mut state = shell_state_with_entries();
        let mut entries = all_entries();
        entries[0].is_hidden = true;
        state.set_showing_hidden(true);

        state.show_entries(entries);

        let searched = state.search_entries();
        assert_eq!(searched.len(), 1);
        assert_eq!(searched[0].bucket, Bucket::Capture);
        state.show_tree(Path::new("/brain/projects/plan.md"));
        assert_eq!(
            state.selected_tree_path(),
            Some(PathBuf::from("/brain/projects/plan.md"))
        );
        assert!(state.is_showing_hidden(), "exploring keeps the choice");
```

In `src/tui/state/shell.rs`, replace:

```rust
        let state = ShellState::new(
            crate::picker::App::new(&[], ""),
```

with:

```rust
        let state = ShellState::new(
            Vec::new(),
```

In `src/tui/state/shell.rs`, replace:

```rust
        assert!(state.tree_show_hidden());
```

with:

```rust
        assert!(state.is_showing_hidden());
```

In `src/tui/state/shell.rs`, replace:

```rust
    fn rebuilding_the_tree_keeps_its_root_and_its_cursor() {
        // What a hidden-files re-walk does: the entries are replaced, but the
        // reader stays where they were.
        let mut state = shell_state_with_entries();
        state.show_tree(Path::new("/brain/projects/plan.md"));

        state.rebuild_tree(&entries_fixture());

```

with:

```rust
    fn a_fresh_reading_keeps_the_scope_the_root_and_the_highlight() {
        let mut state = shell_state_with_entries();
        state.show_scope(Some(Bucket::Projects), all_entries());
        state.show_tree(Path::new("/brain/projects/plan.md"));

        state.show_entries(all_entries());

        assert_eq!(state.search_entries().len(), 1, "still one bucket");
```

In `src/tui/state/shell.rs`, replace:

```rust
    fn alt_enter_with_nothing_highlighted_does_nothing() {
        let mut state = ShellState::new(
            crate::picker::App::new(&[], ""),
            PanelSide::Right,
```

with:

```rust
    fn alt_enter_with_nothing_highlighted_does_nothing() {
        let mut state = ShellState::new(
            Vec::new(),
            PanelSide::Right,
```

In `src/tui/state/shell/tree.rs`, replace:

```rust
//! These sit on [`ShellState`] because they read the picker's entries and the
//! tree's widget state together, which nothing outside the aggregate may
//! touch. A child module of `shell` can reach those private fields, so the
//! sub-view surface lives here rather than growing `shell.rs`.
```

with:

```rust
//! These sit on [`ShellState`] because both show the same reading of the disk,
//! which it keeps. The search shows what is in its scope and not hidden, the
//! tree everything below its root.
```

In `src/tui/state/shell/tree.rs`, replace:

```rust
use crossterm::event::KeyCode;
use ratatui::{Frame, layout::Rect};

use crate::entry::Entry;

use crate::main_view::MainView;
```

with:

```rust
use crossterm::event::KeyEvent;
use ratatui::{Frame, layout::Rect};

use crate::entry::{Bucket, Entry};
use crate::main_view::MainView;
use crate::tree::root::{root_around, scope_root};
```

In `src/tui/state/shell/tree.rs`, replace:

```rust
    /// Open the tree sub-view on `target`.
    ///
    /// Built from the entries the search picker is already holding, which is
    /// what carries the current search scope into the tree and what makes
    /// entering it free of disk I/O.
    pub(crate) fn show_tree(&mut self, target: &Path) {
        self.tree.explore(&self.search.entries(), target);
```

with:

```rust
    /// Shows a fresh reading of the disk in both sub-views. The query, the
    /// scope, the tree's root and both highlights stay.
    pub(crate) fn show_entries(&mut self, entries: Vec<Entry>) {
        self.entries = entries;
        self.search.reload_entries(&self.entries_in_scope());
        self.tree.replace_entries(&self.entries);
    }

    /// Shows a fresh reading of the disk with the search over every bucket. The
    /// query stays, and the tree follows the search.
    pub(crate) fn refresh_entries(&mut self, entries: Vec<Entry>) {
        self.scope = None;
        self.show_entries(entries);
        self.follow_scope();
    }

    /// Shows a fresh reading of the disk with the search over `scope`, or over
    /// every bucket, and without a query. The tree follows, because the palette
    /// opens over it too.
    pub(crate) fn show_scope(&mut self, scope: Option<Bucket>, entries: Vec<Entry>) {
        self.scope = scope;
        self.entries = entries;
        self.search.set_entries(&self.entries_in_scope());
        self.tree.replace_entries(&self.entries);
        self.follow_scope();
    }

    /// Every entry of the last reading that is not hidden.
    pub(crate) fn visible_entries(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(|entry| !entry.is_hidden)
    }

    fn entries_in_scope(&self) -> Vec<Entry> {
        let is_in_scope = |entry: &&Entry| self.scope.is_none_or(|bucket| entry.bucket == bucket);
        self.visible_entries()
            .filter(is_in_scope)
            .cloned()
            .collect()
    }

    fn follow_scope(&mut self) {
        let root = scope_root(&self.entries_in_scope(), self.tree.brain_root());
        self.tree.move_to(&root);
    }

    /// Opens the tree on `target`, in the scope of the search or, when it is
    /// outside it, in the whole brain directory.
    pub(crate) fn show_tree(&mut self, target: &Path) {
        let root = root_around(target, &self.entries_in_scope(), self.tree.brain_root());
        self.tree.open_on(&root, target);
```

In `src/tui/state/shell/tree.rs`, replace:

```rust
    /// Whether the tree the current search scope would open contains `target`.
    ///
    /// A caller holding a path from outside that scope has to widen the entry
    /// set before opening the tree on it.
    pub(crate) fn scope_covers(&self, target: &Path) -> bool {
        crate::tree::root::covers(&self.search.entries(), self.tree.brain_root(), target)
    }

    /// Open the tree sub-view on `target` from `entries` rather than the
    /// picker's own, for a target the current search scope does not contain.
    pub(crate) fn show_tree_from(&mut self, entries: &[Entry], target: &Path) {
        self.tree.explore(entries, target);
        self.brain_dir_view = BrainDirView::Tree;
    }

    /// Open the tree sub-view at the brain root with everything collapsed.
    ///
    /// The cursor-free way in (`Ctrl+E`): it carries nothing over from the
    /// search scope or the old selection, so `entries` has to span every
    /// bucket.
    pub(crate) fn show_tree_collapsed(&mut self, entries: &[Entry]) {
        self.tree.collapse(entries);
```

with:

```rust
    /// Opens the tree at the brain root with every directory closed (`Ctrl+E`),
    /// whatever the search is over.
    pub(crate) fn show_tree_closed(&mut self) {
        self.tree.open_closed();
```

In `src/tui/state/shell/tree.rs`, replace:

```rust
    pub(crate) fn reroot_tree(&mut self, entries: &[Entry], root: &Path) {
        self.tree.reroot(entries, root);
    }

    /// Whether the tree is showing dotted names.
    pub(crate) const fn tree_show_hidden(&self) -> bool {
        self.tree.show_hidden()
    }

    /// Record the tree's hidden-files choice. The caller re-walks: the picker's
    /// entries hold no dotted names, so only a fresh walk can supply them.
    pub(crate) const fn set_tree_show_hidden(&mut self, show_hidden: bool) {
        self.tree.set_show_hidden(show_hidden);
    }

    /// Rebuild the tree in place from `entries`, keeping its root and cursor,
    /// after a walk the picker did not make.
    pub(crate) fn rebuild_tree(&mut self, entries: &[Entry]) {
        let root = self.tree.root().to_path_buf();
        self.tree.rebuild(entries, &root);
    }

    /// Move the tree to the scope the picker's entries now describe, after a
    /// rescope.
    ///
    /// A re-root rather than a rebuild: the rescope rows are palette rows and
    /// the palette opens over the tree too, so the sub-view behind it must
    /// follow the new scope instead of staying at a root the old scope chose.
    pub(crate) fn resync_tree(&mut self) {
        let root = crate::tree::root::scope_root(&self.search.entries(), self.tree.brain_root());
        if root == self.tree.root() {
            // The scope did not move, so this is a refresh in place: keep the
            // cursor, and let `rebuild` drop it only if the walk lost it.
            self.tree.rebuild(&self.search.entries(), &root);
        } else {
            self.tree.reroot(&self.search.entries(), &root);
        }
```

with:

```rust
    /// Whether hidden files are read, for the tree to show.
    pub(crate) const fn is_showing_hidden(&self) -> bool {
        self.is_showing_hidden
    }

    /// Records the choice. It counts from the next reading of the disk.
    pub(crate) const fn set_showing_hidden(&mut self, is_showing_hidden: bool) {
        self.is_showing_hidden = is_showing_hidden;
```

In `src/tui/state/shell/tree.rs`, replace:

```rust
    /// The tree's top-level row identifiers, so a test can see what a walk
    /// actually put on screen.
    #[cfg(test)]
    pub(crate) fn tree_identifiers(&self) -> Vec<PathBuf> {
        self.tree
            .items()
            .iter()
            .map(|item| item.identifier().clone())
            .collect()
    }

    /// Select a tree node directly. Tests need this because the widget's own
    /// navigation (`key_up`, `select_first`, ...) reads the identifier list it
    /// recorded on its last render, so it is inert until the tree has been
    /// drawn at least once.
    #[cfg(test)]
    pub(crate) fn select_tree_path(&mut self, path: &Path) {
        self.tree.state_mut().select(vec![path.to_path_buf()]);
    }

    pub(crate) fn handle_tree_input(
        &mut self,
        code: KeyCode,
        ctrl: bool,
        alt: bool,
    ) -> BrainDirEffect {
        crate::tree::input::handle_tree_input(&mut self.tree, code, ctrl, alt)
```

with:

```rust
    pub(crate) fn handle_tree_input(&mut self, key: &KeyEvent) -> BrainDirEffect {
        crate::tree::input::handle_tree_input(&mut self.tree, key)
    }

    /// Moves the tree's highlight for the mouse wheel, or by half of what the
    /// tree shows.
    pub(super) fn scroll_tree(&mut self, is_up: bool, half_page: bool) {
        let rows = if half_page {
            i32::from(self.tree.page_rows() / 2).max(1)
        } else {
            1
        };
        self.tree.scroll_by(if is_up { -rows } else { rows });
```

In `src/tui/state/shell/tree.rs`, replace:

```rust

    pub(crate) fn selected_tree_path(&self) -> Option<PathBuf> {
```

with:

```rust

    /// The highlighted entry of the tree. The `../` row is none.
    pub(crate) fn selected_tree_path(&self) -> Option<PathBuf> {
```

In `src/tui/state/shell/tree.rs`, replace:

```rust
    /// The highlighted tree node as palette context. The `../` row is
    /// navigation rather than an entry, so it offers nothing to act on.
    pub(crate) fn selected_tree_entry_context(&self) -> Option<crate::tui::palette::EntryContext> {
        let path = self.tree.selected_path()?;
        if self.tree.is_parent_row(&path) {
            return None;
        }
```

with:

```rust
    /// The highlighted entry of the tree as palette context.
    pub(crate) fn selected_tree_entry_context(&self) -> Option<crate::tui::palette::EntryContext> {
        let path = self.tree.selected_path()?;
```

In `src/tui/search_view.rs`, replace:

```rust

use crate::entry::{self, Bucket, Entry};
```

with:

```rust

use crate::confirm;
use crate::entry::{self, Bucket, Entry};
```

In `src/tui/search_view.rs`, delete:

```rust
use crate::{confirm, picker};
```

In `src/tui/search_view.rs`, replace:

```rust
        let mut entries = scan_brain_dir(self.context.workspace_root(), false);
        entries.retain(|entry| scope.is_none_or(|bucket| entry.bucket == bucket));
        self.shell.replace_search_entries(&entries);
        self.resync_brain_dir_tree();
```

with:

```rust
        self.shell.show_scope(scope, self.scan_brain_dir());
```

In `src/tui/search_view.rs`, replace:

```rust
        let entries = scan_brain_dir(self.context.workspace_root(), false);
        self.shell.reload_search_entries(&entries);
        self.resync_brain_dir_tree();
```

with:

```rust
        self.shell.refresh_entries(self.scan_brain_dir());
    }

    /// One reading of the disk, for the search and the tree alike.
    pub(crate) fn scan_brain_dir(&self) -> Vec<Entry> {
        scan_brain_dir(
            self.context.workspace_root(),
            self.shell.is_showing_hidden(),
        )
```

In `src/tui/search_view.rs`, delete:

```rust
        BrainDirEffect::Reroot(root) => app.reroot_tree(&root),
```

In `src/tui/search_view.rs`, delete:

```rust

/// Build the search picker for the brain-directory view over the full bucket
/// set. Called once at startup by `run_tui`.
pub(crate) fn build_search(brain_root: &Path) -> picker::App {
    picker::App::new(&scan_brain_dir(brain_root, false), "")
}
```

In `src/tui/tree_view.rs`, delete:

```rust
use crossterm::event::KeyEvent;

use crate::entry::Entry;
```

In `src/tui/tree_view.rs`, delete:

```rust
use crate::tui::search_view::scan_brain_dir;
use crate::tui::state::{BrainDirEffect, ShellState};

pub(crate) fn handle_tree_view_key(
    shell: &mut ShellState,
    k: &KeyEvent,
    ctrl: bool,
    alt: bool,
) -> BrainDirEffect {
    shell.handle_tree_input(k.code, ctrl, alt)
}
```

In `src/tui/tree_view.rs`, replace:

```rust
        if self.shell.scope_covers(target) {
            self.shell.show_tree(target);
        } else {
            // The palette's target picker walks every bucket, so its pick can
            // sit outside the current search scope. Widen rather than open a
            // tree the target is not in.
            let entries = self.brain_dir_entries();
            self.shell.show_tree_from(&entries, target);
        }
        self.restore_hidden_rows();
```

with:

```rust
        self.shell.show_tree(target);
```

In `src/tui/tree_view.rs`, replace:

```rust
    /// Open the tree at the brain root, collapsed (`Ctrl+E`).
    ///
    /// Depends on no cursor, so it never carries the search scope: the brain
    /// root needs entries from every bucket, which is a walk of its own.
    pub(crate) fn open_file_explorer(&mut self) {
        let entries = self.brain_dir_entries();
        self.shell.show_tree_collapsed(&entries);
```

with:

```rust
    /// Open the tree at the brain root, collapsed (`Ctrl+E`), after a fresh
    /// look at the disk.
    pub(crate) fn open_file_explorer(&mut self) {
        self.shell.show_entries(self.scan_brain_dir());
        self.shell.show_tree_closed();
```

In `src/tui/tree_view.rs`, replace:

```rust
    /// Flip whether the tree shows dotted names, persist the choice, and
    /// re-walk for the rows the flip needs.
    ///
    /// The search picker is deliberately untouched: it never shows hidden
    /// entries, so this is the tree's state alone.
    pub(crate) fn toggle_hidden_files(&mut self) {
        let show_hidden = !self.shell.tree_show_hidden();
        self.shell.set_tree_show_hidden(show_hidden);
        let entries = self.brain_dir_entries();
        self.shell.rebuild_tree(&entries);
```

with:

```rust
    /// Flip whether the tree shows dotted names, persist the choice, and read
    /// the disk for the rows the flip needs. The search never shows them.
    pub(crate) fn toggle_hidden_files(&mut self) {
        let show_hidden = !self.shell.is_showing_hidden();
        self.shell.set_showing_hidden(show_hidden);
        self.shell.show_entries(self.scan_brain_dir());
```

In `src/tui/tree_view.rs`, replace:

```rust
            if self.shell.tree_show_hidden() {
```

with:

```rust
            if self.shell.is_showing_hidden() {
```

In `src/tui/tree_view.rs`, delete:

```rust

    /// Move the tree to the scope the picker's entries now describe, then put
    /// back the rows only a hidden-files walk can supply.
    pub(crate) fn resync_brain_dir_tree(&mut self) {
        self.shell.resync_tree();
        self.restore_hidden_rows();
    }

    /// Re-walk and rebuild when the tree is showing hidden files.
    ///
    /// A tree built from the picker's entries is missing every dotted name, so
    /// only a fresh walk can put them back. A no-op otherwise, which is the
    /// common case.
    fn restore_hidden_rows(&mut self) {
        if !self.shell.tree_show_hidden() {
            return;
        }
        let entries = self.brain_dir_entries();
        self.shell.rebuild_tree(&entries);
    }

    /// Move the tree's root and rebuild it there (the `../` row).
    pub(crate) fn reroot_tree(&mut self, root: &Path) {
        let entries = self.brain_dir_entries();
        self.shell.reroot_tree(&entries, root);
    }

    /// The full bucket set, for the paths that widen past the current scope.
    ///
    /// A re-root, the explorer, exploring a target the scope does not hold,
    /// and any walk that has to include hidden entries.
    fn brain_dir_entries(&self) -> Vec<Entry> {
        scan_brain_dir(self.context.workspace_root(), self.shell.tree_show_hidden())
    }
```

In `src/tui/app_actions/targets.rs`, replace:

```rust
            show_hidden_files: self.shell.tree_show_hidden(),
```

with:

```rust
            show_hidden_files: self.shell.is_showing_hidden(),
```

In `src/tui/app_actions/targets.rs`, replace:

```rust
        let root = self.context.workspace_root();
        let entries = crate::tui::search_view::scan_brain_dir(root, false);
```

with:

```rust
        self.shell.show_entries(self.scan_brain_dir());
        let entries: Vec<_> = self.shell.visible_entries().cloned().collect();
```

In `src/tui/app_state/construct.rs`, replace:

```rust
    pub(crate) search: crate::picker::App,
```

with:

```rust
    /// What is in the brain directory, with hidden files when `config` shows
    /// them.
    pub(crate) entries: Vec<crate::entry::Entry>,
```

In `src/tui/app_state/construct.rs`, replace:

```rust
            db,
            search,
```

with:

```rust
            db,
            entries,
```

In `src/tui/app_state/construct.rs`, replace:

```rust
        let shell = ShellState::new(
            search,
```

with:

```rust
        let shell = ShellState::new(
            entries,
```

In `src/tui/runtime/builder.rs`, replace:

```rust
use crate::tui::search_view::build_search;
```

with:

```rust
use crate::tui::search_view::scan_brain_dir;
```

In `src/tui/runtime/builder.rs`, replace:

```rust
        let search = build_search(&brain_root);
```

with:

```rust
        let entries = scan_brain_dir(&brain_root, config.show_hidden_files);
```

In `src/tui/runtime/builder.rs`, replace:

```rust
            search,
```

with:

```rust
            entries,
```

In `src/tui/event_loop/run.rs`, delete:

```rust
use crate::tui::tree_view::handle_tree_view_key;
```

In `src/tui/event_loop/run.rs`, delete:

```rust
    let alt = k.modifiers.contains(KeyModifiers::ALT);
```

In `src/tui/event_loop/run.rs`, replace:

```rust
                BrainDirView::Tree => handle_tree_view_key(&mut app.shell, k, ctrl, alt),
```

with:

```rust
                BrainDirView::Tree => app.shell.handle_tree_input(k),
```

- [ ] **Step 7: Take the old widget out**

In `Cargo.toml`, delete:

```toml
# The brain-directory tree sub-view. 0.24 is the line built on ratatui 0.30's
# crates, so the two move together. The widget is state-only (TreeState exposes
# key_up/key_down/key_left/key_right, open/close/toggle, selected) with no
# event handling and no filesystem access, which is what lets brain keep the
# walk, the keymap, and every decision in its own pure functions.
# See docs/decisions.md and docs/architecture.md.
tui-tree-widget = "0.24"
```

```sh
cargo metadata --format-version 1 > /dev/null
```

- [ ] **Step 8: Follow in the tests**

In `src/tasks/shortcuts/tests.rs`, replace:

```rust
use crate::state::PanelSide;
use crate::tasks::view::View;
use crate::tree::TreeView;
```

with:

```rust
use crate::render::theme::create_dark_theme;
use crate::state::PanelSide;
use crate::tasks::view::View;
use crate::tree::BrainTree;
```

In `src/tasks/shortcuts/tests.rs`, replace:

```rust
    let search = crate::picker::App::new(&[plan()], "");
    let mut shell = ShellState::new(search, PanelSide::Right, Path::new("/brain"), false);
```

with:

```rust
    let mut shell = ShellState::new(vec![plan()], PanelSide::Right, Path::new("/brain"), false);
```

In `src/tasks/shortcuts/tests.rs`, replace:

```rust
    let mut tree = TreeView::explored(&[plan()], Path::new("/brain"), &plan().path, false);
    let has_ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let has_alt = key.modifiers.contains(KeyModifiers::ALT);
    command_of(&handle_tree_input(&mut tree, key.code, has_ctrl, has_alt))
```

with:

```rust
    let brain_root = Path::new("/brain");
    let mut tree = BrainTree::new(brain_root, &[plan()], create_dark_theme());
    tree.open_on(brain_root, &plan().path);
    command_of(&handle_tree_input(&mut tree, key))
```

In `src/tasks/shortcuts/tests.rs`, delete:

```rust
        | BrainDirEffect::Reroot(_)
```

In `src/tui/app_brain/tests/brain_directory_tree.rs`, replace:

```rust
    // `Ctrl+E` carries nothing over: no scope and no cursor. The picker in
    // this shell holds no entries at all, so a row on screen proves the
    // explorer walked the disk for itself.
```

with:

```rust
    // `Ctrl+E` carries nothing over: no scope and no cursor. Nothing has been
    // read in this shell yet, so a row proves the explorer looked for itself.
```

In `src/tui/app_brain/tests/brain_directory_tree.rs`, replace:

```rust
    assert_eq!(app.shell.tree_identifiers(), vec![root.join("projects")]);
```

with:

```rust
    assert_eq!(app.shell.tree_root(), root);
```

In `src/tui/app_brain/tests/brain_directory_tree.rs`, replace:

```rust
    let mut app = app_with_brain_files(&temporary);
    assert!(!app.shell.tree_show_hidden());
```

with:

```rust
    let mut app = app_with_brain_files(&temporary);
    assert!(!app.shell.is_showing_hidden());
```

In `src/tui/app_brain/tests/brain_directory_tree.rs`, replace:

```rust
    assert!(app.shell.tree_show_hidden());
```

with:

```rust
    assert!(app.shell.is_showing_hidden());
```

In `src/tui/app_brain/tests/brain_directory_tree.rs`, replace:

```rust

    assert!(!app.shell.tree_show_hidden());
```

with:

```rust

    assert!(!app.shell.is_showing_hidden());
```

In `src/tui/app_brain/tests/colors.rs`, replace:

```rust
        app.shell.select_tree_path(std::path::Path::new("/nowhere"));
```

with:

```rust
        frame(&mut app);
        for code in [KeyCode::Right, KeyCode::Down] {
            app.shell.handle_tree_input(&code.into());
        }
```

In `src/tui/app_brain/tests/fixtures.rs`, replace:

```rust
        search: crate::picker::App::new(&[], ""),
```

with:

```rust
        entries: Vec::new(),
```

In `src/tui/state/brain/selection_tests.rs`, replace:

```rust
        crate::picker::App::new(&[], ""),
```

with:

```rust
        Vec::new(),
```

In `tests/tui_state_aggregates_architecture/support/constants.rs`, replace:

```rust
    "last_terminal_area",
```

with:

```rust
    "last_terminal_area",
    "entries",
    "scope",
    "is_showing_hidden",
```

- [ ] **Step 9: Watch them pass**

```sh
cargo test --profile fast-test --lib -- tree:: tests::tree brain_directory state::shell shortcuts tests::colors tests::search tests::hints render:: picker selection_tests command_targets
cargo test --profile fast-test --test tui_state_aggregates_architecture --test tui_dependencies_architecture --test tui_construction_boundary --test color_boundary --test module_structure
```

Expected: PASS.

- [ ] **Step 10: Bring the docs along**

In `docs/README.md`, replace:

```markdown
  picker/        : the search over the brain directory, on the toolkit's picker
```

with:

```markdown
  picker/        : the search over the brain directory, on the toolkit's picker
  tree/          : the tree of the brain directory, on the toolkit's tree
```

In `docs/architecture.md`, replace:

```markdown
The brain-directory view's **tree sub-view**, the search picker's sibling.
Everything here is pure — it reads `Entry::is_dir` rather than the filesystem —
so the shape of the tree, its root, and its keymap are all testable without a
temp dir.

- `mod.rs` — `TreeView`, the state: the root it is showing, the brain root that
  ceilings it, the built `TreeItem`s, the widget's own `TreeState`, the
  directory the synthetic `../` row re-roots to, and whether dotted names are
  rows (`show_hidden`). `explore` builds it from a target (root, opened
  ancestors, selection); `collapsed` builds the cursor-free explorer (`Ctrl+E`)
  at the brain root with nothing expanded and the first row selected; `reroot`
  moves the root and drops the selection; `rebuild` refreshes in place, keeping
  the cursor unless the new entry set no longer renders it (a refresh after a
  delete must not leave the cursor naming the trashed path, and hiding dotted
  names must not leave it on a row that is no longer drawn).
  `select_first_sibling` / `select_last_sibling` are `H` / `L`.
- `root.rs` — where the tree opens and how far up it may walk. `scope_root`
  derives the root from the entries' buckets (one bucket → that bucket's
  directory, several or none → the brain root), so there is no stored scope to
  drift from the entries; a bucket's directory name comes from
  `Bucket::dir_name`, the one bucket-to-directory mapping. `covers` answers
  whether a target sits inside the tree a given entry set would open, which is
  what tells `explore_entry` to widen instead of opening a tree the target is
  not in. `ascend` is the single place the "never above the brain root" rule
  lives; `shows_parent_row` is defined in terms of it, so the `../` row can
  never offer a move the model would refuse.
- `build.rs` — the flat entry list to nested `TreeItem`s: children keyed by
  parent (each one a `Node` carrying `is_dir` plus the hidden flag),
  directories sorted before files (each case-insensitively), the `../`
  leaf prepended off-root. Every row's text is a styled `Line`, not a bare
  `String`: `label_for` names it (directories gain a trailing `/`) and
  `row_line` colours it through `render::tree_row_style`. `group_children` is
  also where the hidden-files choice is applied — dropping a hidden entry
  there drops the ancestors it would have synthesized — and synthesized
  ancestors, which have no `Entry`, take their own flag from the toolkit's
  `is_hidden_below`, the same rule the walk uses. Also `identifier_path` /
  `opened_for`, which address a node by its full root-relative identifier path
  the way the widget does.
- `siblings.rs` — `sibling_bounds`, the pure search for the first and last row
  of the selected node's own level, over the built items rather than over
  `TreeState` (whose navigation reads the identifier list from its last render
  and is inert before the first draw). Backs `H` / `L`.
- `kind.rs` — `FileKind` and `classify(path, is_dir)`, the pure colour class of
  a row: directory, runnable, note, data, rendered, archive, other, plus the
  synthetic `ParentRow`. Extension-driven and case-insensitive, with `is_dir`
  winning over the extension and an extensionless name reading as a note. The
  colours themselves live only in `render::tree_row_style`.
- `input.rs` — `handle_tree_input`, one keystroke to one `BrainDirEffect`.
  Movement mutates the widget state and yields `BrainDirEffect::None`, because
  navigating is not a command. `navigate` also restores the previous selection
  whenever a move would empty it, so no keystroke can leave the tree without a
  cursor.
- `view.rs` — `draw_into`: header / separator / `Tree` widget / footer, in the
  same bordered sub-rect the search panel uses, so the two sub-views are
  visually interchangeable. Its `highlight_style` is
  `render::selected_row_background()`, which names no foreground: the widget
  paints the highlight over the row it already drew, so a colour there would
  erase the kind hue of whatever the cursor is on.

Glue lives in `tui/tree_view.rs` (below), and the sub-view axis itself is
`tui::state::BrainDirView` on `ShellState`. The methods that read the picker's
entries and the tree's widget state together sit in
`tui/state/shell/tree.rs` — a child module of `shell`, so it can reach those
private fields without widening the aggregate's surface.
```

with:

```markdown
The brain-directory view's **tree sub-view**, the search picker's sibling. The
toolkit's `TreeState` has the rows, the open directories, the highlight, the
scrolling and the keys that move it. brain adds what its entries are and what a
key does to a file. Nothing here reads the disk, so all of it is tested without a
directory.

- `mod.rs`: `BrainTree`, the toolkit's tree with brain's settings. The brain root
  is its ceiling, so `../` never leaves the workspace. `replace_entries` shows a
  fresh reading of the disk: the root, the open directories and the highlight
  stay, and a highlight that lost its row goes to the nearest one. `open_on`
  opens the directories around one path and highlights it, `open_closed` shows
  the brain root with everything closed (`Ctrl+E`), and `move_to` follows the
  scope of the search. A row is painted when the entries come in, with the style
  of its kind.
- `root.rs`: where the tree opens. `scope_root` answers the directory of the one
  bucket the search is over, or the brain root. `root_around` answers the brain
  root as well when the path to show is not below that.
- `kind.rs`: `FileKind` and `classify(path, is_dir)`, the pure colour class of
  a row: directory, runnable, note, data, rendered, archive, other.
  Extension-driven and case-insensitive, with `is_dir` winning over the extension
  and an extensionless name reading as a note. The colours themselves live only
  in `render::tree_row_style`.
- `input.rs`: `handle_tree_input`, one keystroke to one `BrainDirEffect`. brain
  answers its own keys first, `Enter` among them: the toolkit would open a
  directory in the tree, brain opens it in Finder. Every other key moves in the
  tree and yields `BrainDirEffect::None`.
- `view.rs`: `draw_into`, a header, a rule, the tree and a footer, at the places
  the search has its own.

Glue lives in `tui/tree_view.rs` (below), and the sub-view axis itself is
`tui::state::BrainDirView` on `ShellState`. `tui/state/shell/tree.rs`, a child
module of `shell`, keeps the one reading of the disk that both sub-views show.
```

In `docs/architecture.md`, replace:

```markdown
`Line`s. Each takes the theme first, and none has state or reads anything. The
tree sub-view's two row styles live here as bare
`Style`s rather than `Line`s, because `tui_tree_widget`'s builder API takes a
`Style` directly: `tree_row_style(theme, kind, hidden)` is the only place a
kind of file gets its role, and `tree_row_selected_style(theme, kind, hidden)`
derives the cursor's row from it.
```

with:

```markdown
`Line`s. Each takes the theme first, and none has state or reads anything.
`tree_row_style(theme, kind, hidden)` is the only place a kind of file gets its
role.
```

In `docs/architecture.md`, replace:

```markdown
`tree::TreeView` plus which of the two `BrainDirView` is showing, the
logs view, and the selected brain-tab identity. Both expose semantic
```

with:

```markdown
`tree::BrainTree`, the one reading of the disk both show, which of the two
`BrainDirView` is showing, the logs view, and the selected brain-tab identity. Both expose semantic
```

In `docs/architecture.md`, replace:

```markdown
enum — `Open`, `Reveal`, PDF, delete, refresh, palette, and quit are shared
rather than duplicated into a parallel `TreeEffect`, and the tree adds
`Explore`, `OpenExplorer`, `ToggleHiddenFiles`, `BackToSearch`, and `Reroot`
to it — so one applier
(`apply_search_view_effect`) serves the whole main view. Four paths re-walk,
all because they widen past the entries the picker holds: a re-root, an
`Explore` whose target the current scope does not contain (which
`ShellState::scope_covers` decides and only the palette's every-bucket target
picker can produce), `OpenExplorer` (rooted at the brain root, so it needs
every bucket), and any rebuild while the tree is showing hidden files, which
`App::restore_hidden_rows` does after the picker-fed resync because the
picker's entry set holds no dotted names. `OpenExplorer` and
`ToggleHiddenFiles` are applied by running the matching `GlobalAction`, so the
key and the palette row are the same code. A palette rescope feeds both sub-views the way a refresh
does (`search_rescope` → `replace_search_entries` + `rescope_tree`). The remaining
```

with:

```markdown
enum: `Open`, `Reveal`, PDF, delete, refresh, palette, and quit are shared,
and the tree adds `Explore`, `OpenExplorer`, `ToggleHiddenFiles`, and
`BackToSearch`. One applier (`apply_search_view_effect`) serves the whole main
view. `ShellState` keeps the last reading of the brain directory, every bucket of
it, and both sub-views show it: the search what is in its scope and not hidden,
the tree what is below its root. Going up, exploring a path and switching to the
tree read nothing. A refresh, a rescope, `Ctrl+E` and the hidden-files toggle read
the disk once, for both. `OpenExplorer` and
`ToggleHiddenFiles` are applied by running the matching `GlobalAction`, so the
key and the palette row are the same code. A palette rescope feeds both sub-views the way a refresh
does (`search_rescope` → `ShellState::show_scope`). The remaining
```

In `docs/architecture.md`, replace:

```markdown
- `tui-tree-widget` (`0.24`) — the brain-directory **tree sub-view**'s
  widget. It is **state-only**: `TreeState` exposes `key_up`/`key_down`/
  `key_left`/`key_right`, `open`/`close`/`toggle`, and `selected`, with no event
  handling and no filesystem access of its own. That is exactly what lets brain
  keep the walk, the keymap, and every decision in its own pure functions
  (`src/tree/`) and hand the widget nothing but built items and a selection.
  `0.24` is the line built on ratatui 0.30's crates, so it moves together with
  `ratatui`.
  The rejected alternatives were `ratatui-explorer` (a single-directory `cd`
  in/out list rather than a tree, which owns its own filesystem reads, input
  handling, and theme — duplicating `entry`, `open_target`, and `keymap` — and
  showing a directory its own way) and hand-rolling (~150 lines the widget
  already provides and tests). See [decisions.md](decisions.md).
  One gotcha the tests have to know: `TreeState`'s navigation reads the
  identifier list the widget recorded on its **last render**, so it is inert
  until the tree has been drawn once. Harmless in the running app (a frame is
  drawn between keystrokes); in tests, select directly rather than navigate.
- `pulldown-cmark` (`default-features = false`, `html`) — CommonMark parsing for
  the email channel's HTML part (`src/server/reply/html.rs`). The agent answers
  in markdown and a mail client renders HTML, so the two have to be bridged;
  a correct CommonMark implementation is not something to hand-roll for an
  email body. Default features are off to drop the crate's bundled CLI and
  `getopts`. The *outbound SMS* direction stays on brain's own line-oriented
  `reply/plain_text/` pass, which is intentionally not a parser — see
  `docs/decisions.md`.
```

with:

```markdown
- The brain-directory **tree sub-view** is the toolkit's `TreeState`. It reads
  nothing and runs nothing: brain hands it entries and gets back what a key meant.
  A test draws the tree once before it moves by a page, because only a draw knows
  how many rows there is room for.
```

In `docs/data-model.md`, replace:

````markdown
The brain-directory view's second sub-view renders the **same `Entry` list**
the picker holds, nested instead of ranked. No second walk, and therefore no
second source of truth about what exists.

```rust
struct TreeView {
    root: PathBuf,                        // what the tree is currently showing
    brain_root: PathBuf,                  // the ceiling; never ascended past
    items: Vec<TreeItem<'static, PathBuf>>,
    nodes: HashMap<PathBuf, Node>,        // what each drawn row *is*, for the cursor's colour
    state: TreeState<PathBuf>,            // the widget's own selection + opened set
    parent_row: Option<PathBuf>,          // where the synthetic `../` row re-roots to
    show_hidden: bool,                    // are dotted names rows at all?
````

with:

````markdown
The brain-directory view's second sub-view shows the **same reading of the disk**
the search does, nested instead of ranked. `ShellState` keeps it:

```rust
struct ShellState {
    entries: Vec<Entry>,       // the last reading: every bucket
    scope: Option<Bucket>,     // what the search is over; none is every bucket
    is_showing_hidden: bool,   // are dotted names read at all?
    // ...
}

struct BrainTree {
    state: TreeState,                       // the toolkit's: rows, open directories, highlight
    brain_root: PathBuf,                    // the ceiling: `../` never goes above it
    num_rows_in: HashMap<PathBuf, usize>,   // for the count in the header
    theme: Theme,
````

In `docs/data-model.md`, replace:

```markdown
  `Data`, `Rendered`, `Archive`, `Other`, plus the synthetic `ParentRow`) from
  the lowercased extension alone, with `is_dir` winning over it and an
  extensionless name (`README`, and a bare dotfile like `.gitignore`, for which
  `Path::extension` returns `None`) reading as a note. `build::row_line` turns
  that kind plus the hidden flag into a styled `Line` through the one
  function `render::tree_row_style`; no view module names a colour itself.
- **The selected row is coloured from its own kind.** `build::build_tree`
  returns a `BuiltTree { items, nodes }`: the rows, plus a `HashMap<PathBuf,
  Node>` of the `{ is_dir, hidden }` behind every path those rows draw (the
  `../` row excepted — it is navigation, and `is_parent_row` identifies it).
  Both come out of one call so they cannot describe different builds, and
  `TreeView` refreshes them together in `rebuild`. From it,
  `TreeView::selected_row_style()` answers with
  `render::tree_row_selected_style(theme, kind, hidden)`, the row's own colour
  moved away from the background by `render::theme::lifted`. `view::draw_into`
  hands it to `Tree::highlight_style` each frame. One style reaches only the
  selected row, so a style derived from that row's kind needs no item rebuild
  and no per-frame allocation.
- **Identifiers are absolute paths.** Each `TreeItem`'s identifier is the
  entry's own `path`, so identifiers are unique by construction (the widget's
  `TreeItem::new` / `Tree::new` only error on duplicates, which distinct
  absolute paths cannot produce) and a selection converts back to a path with
  no lookup table. The widget addresses a node by the **full path of
  identifiers** from the root down to it, which is what `build::identifier_path`
  builds and `build::opened_for` slices into the ancestor set that must be open
  for a target to be visible.
- **The root is derived, not stored.** `picker::App` keeps entries, not a
  scope, so `root::scope_root` reads the scope back off the entries' buckets:
  exactly one bucket means a scoped search and roots at that bucket's
  directory; several buckets or none roots at the brain root. Deriving it keeps
  one source of truth rather than a stored scope that could drift from the
  entries themselves.
- **A target outside the derived root has to widen the entries.**
  `root::covers` answers whether a path sits inside the tree a given entry set
  would open. The palette's target picker walks *every* bucket, so its pick can
  be a path the current search scope does not contain; opening the tree from
  the picker's entries anyway would root it at the scoped bucket, select
  nothing (the identifier path would be empty), and render blank whenever that
  bucket is empty. `App::explore_entry` therefore takes the free path only when
  `covers` says the scope holds the target, and otherwise re-walks the full
  bucket set for that one open.
- **The `../` row is a synthetic leaf carrying its target.** Off the brain root
  the item list opens with a leaf labelled `../` whose *identifier is the
  directory it re-roots to*. A selection is therefore told apart from a real
  entry by identity (`is_parent_row`), not by label, and acting on it needs no
  extra state. `root::ascend` is the single place the ceiling rule lives — it
  returns `None` at or above the brain root, and for any path that was never
  inside it — and `shows_parent_row` is defined in terms of `ascend`, so the row
  can never offer a move the model would refuse.
- **Ordering** is directories before files, then name, each case-insensitively.
- **`show_hidden` decides what the items *are*.** It lives on `TreeView`
  because every build reads it, and `build::group_children` applies it in the
  one place that already filters by root: dropping a hidden entry there drops
  the ancestor directories it would have synthesized, so `.obsidian/` cannot
  reappear to hold a child that survived. It is seeded from the portable
  `show_hidden_files` config at startup and flipped by the `.` key and its
  palette row, which write the same field *and* the same config. Setting it
  never rebuilds by itself: the picker's entries hold no dotted names, so the
  rows only exist after a fresh `scan` with hidden names, which `App` owns.
- **Siblings are read off the items, not the widget.** `siblings::sibling_bounds`
  walks the built `TreeItem`s down the selection's parent identifiers and
  returns the first and last child of that level as full identifier paths
  (`None` when the selection addresses nothing). `TreeState`'s own navigation
  reads the identifier list it recorded on its last render, so it is inert
  before the first draw; a pure search over the items is not. At the top level
  the `../` row is genuinely the first of the list, so `H` lands on it.
- **A re-root drops the selection** (`reroot` resets `TreeState`), because a
  different root is a different tree and an old selection could name a node
  that is no longer there. A refresh in place (`rebuild`) keeps the cursor,
  **unless the new entry set no longer renders it**: a selection survives only
  if it is the `../` row's target, an entry's own path, or a directory some
  entry sits under. Otherwise a refresh after a delete would leave the cursor
  naming the trashed path, and every entry command would act on it.
- **No movement may clear the selection.** The widget's `key_left` pops the
  last identifier when there is nothing open to close, and its vertical moves
  fall back to an empty identifier until a render has recorded the visible
  rows; `input::navigate` restores the previous selection whenever a move
  empties it, so the tree always has a cursor to draw and `Enter` always has a
  target.
```

with:

```markdown
  `Data`, `Rendered`, `Archive`, `Other`) from
  the lowercased extension alone, with `is_dir` winning over it and an
  extensionless name (`README`, and a bare dotfile like `.gitignore`, for which
  `Path::extension` returns `None`) reading as a note. `render::tree_row_style`
  turns that kind plus the hidden flag into the style each row is painted with;
  no view module names a colour itself.
- **The selected row keeps the colour of its kind**, one step away from the
  background, on the band of the selection. The row is painted once, and
  `render::theme::lift_highlighted_text` lifts what the draw left on the band.
- **A row is its path.** The highlight and the open directories are absolute
  paths, so both survive a fresh reading of the disk, and nothing has to be
  looked up to act on a row.
- **The root is derived, not stored.** `root::scope_root` reads it off the
  entries the search is over: those of one bucket root the tree at that bucket's
  directory, those of several, or none, at the brain root.
- **A target outside the scope opens the whole brain directory.** The palette asks
  for an entry of every bucket, so the path to show can be outside the bucket the
  search is over. `root::root_around` answers the brain root then.
- **The `../` row is no entry.** It is there while the root is below the brain
  root, and `BrainTree::selected_path` answers nothing for it, so no command of a
  file can reach the directory above. `Enter` goes up and highlights the directory
  the tree came from.
- **Ordering** is directories before files, then name, each case-insensitively.
- **`is_showing_hidden` decides what is read.** It is on `ShellState`, starts from
  the portable `show_hidden_files` config, and the `.` key and its palette row
  write the same field *and* the same config. The tree shows every entry of the
  reading. The search leaves the hidden ones out.
- **There is always a highlight while there is a row.** A row that is gone, after a
  delete or with its hidden files, hands the highlight to the row that took its
  place, or to the last one. Without a row nothing is highlighted, and nothing
  can be acted on.
```

In `docs/decisions.md`, replace:

```markdown
(re-walk the current `scope`, keep the query via `reload_entries`), and
```

with:

```markdown
(read every bucket, keep the query via `reload_entries`), and
```

In `docs/decisions.md`, replace:

```markdown
## Why the tree is built from the collected entries, not a lazy `read_dir`

The obvious implementation of a directory tree reads each directory when the
user expands it. We build from `picker::App::entries()` instead — the list the
search sub-view already walked.

Three things follow, all of them properties we wanted rather than happy
accidents:

- **Entering the tree costs no disk I/O.** `Alt+Enter` is a state change over
  data already in memory, so it is instant and cannot fail.
- **The tree shows exactly what search showed.** Same scope, same hidden-file
  exclusion, same entries. A lazy `read_dir` would quietly disagree with the
  list the user was just looking at — showing dotfiles the picker hides, or
  material outside the current scope — and "the tree found something search
  didn't" is a bug report, not a feature.
- **The shape of the tree is a pure function.** `build.rs` reads `Entry::is_dir`
  (recorded during the walk) rather than the filesystem, so every question about
  nesting, ordering, and the `../` row is answered by a unit test with no temp
  dir. That is what let the whole model land before the sub-view that drives it.

The cost is that the tree is as fresh as the walk, which is why `Ctrl+R` now
rebuilds **both** sub-views from one walk: a refresh from the tree must not
leave the search list holding a deleted entry, or the other way round.

The single exception is the `../` row. Re-rooting deliberately widens **past**
the current scope, so it is the one action the picker's entries cannot answer
and the one that re-walks. `root::ascend` still ceilings it at the brain root,
so widening can never leave the workspace.

## Why `tui-tree-widget`

The widget is **state-only**, which is the whole reason to take it: `TreeState`
exposes `key_up`/`key_down`/`key_left`/`key_right`, `open`/`close`/`toggle`, and
`selected`, and does no event handling and no filesystem access. Brain keeps the
walk, the keymap, and every decision in its own pure functions (`src/tree/`) and
hands the widget nothing but built items and a selection — which is exactly the
pure/impure split the rest of this codebase follows.

Rejected alternatives:

- **`ratatui-explorer`** — not a tree at all but a single-directory list you
  `cd` in and out of, and it owns its own filesystem reads, input handling, and
  theme. That duplicates `entry`, `open_target`, and `keymap` and would give
  brain a second, differently-behaved idea of what a directory contains.
- **Hand-rolling it** — roughly 150 lines of flattening, opened-set bookkeeping,
  and scroll math that the widget already provides and tests.

It moves together with ratatui: `0.24` is built on ratatui 0.30's split crates,
and each later ratatui line will need its own. See the next section.

**One gotcha, recorded because it costs an hour to rediscover:** `TreeState`'s
navigation (`key_up`, `key_down`, `select_first`, `select_last`) reads the
identifier list the widget recorded on its **last render**, so it is inert until
the tree has been drawn at least once. This is harmless in the running app,
where a frame is drawn between keystrokes, but it means a test must **select
directly** (`ShellState::select_tree_path`, `TreeState::select`) rather than
navigate to the node it wants to act on. A navigation-based test passes
vacuously against an unrendered tree.

The same gotcha is why `input::navigate` restores the previous selection
whenever a move empties it (see below), and why a test that wants to observe
where a vertical move *lands* renders the panel once first
(`tree::input::tests::render_once`) instead of asserting on an unrendered tree.
```

with:

```markdown
## Why the search and the tree show one reading of the disk

The obvious implementation of a directory tree reads each directory when the
user expands it. brain reads the whole brain directory once, keeps the entries in
`ShellState`, and shows them twice.

- **Moving costs no disk I/O.** Switching to the tree, exploring a path, opening a
  directory and going up are changes over data in memory: instant, and none of
  them can fail.
- **The two never disagree.** Reading for each on its own let the tree hold a file
  the search had seen deleted, or the other way round. One reading replaces both.
- **The shape of the tree is a pure function** of the entries, so nesting, order
  and the `../` row are tested without a directory.

The cost is that the tree is as fresh as the last reading, which is why a refresh,
a rescope, `Ctrl+E`, a delete, a new PDF and the hidden-files toggle read again.

## Why the tree is the toolkit's

The toolkit's tree has the rows, the open directories, the highlight, the paging
and the way up, and reads and runs nothing. brain keeps what is its own: which
entries there are, which kind of file a row is, and what a key does to it. The
widget brain used before remembered its rows from the last draw, so a test had to
draw before it could move, and brain had to restore a highlight that a key had
emptied and to look for the first and last row of a level by itself.

`ratatui-explorer` was looked at as well: a single-directory list to `cd` in and
out of, with its own reading of the disk, its own keys and its own theme.

`Enter` stays brain's. In the toolkit it opens a directory in the tree. In brain it
opens the entry wherever it is shown, which for a directory means Finder, and
`Space` and `→` open it in the tree.
```

In `docs/decisions.md`, replace:

```markdown
`ratatui`, `crossterm`, `tui-tree-widget` and `avandar-tui-kit` name each
```

with:

```markdown
`ratatui`, `crossterm` and `avandar-tui-kit` name each
```

In `docs/decisions.md`, replace:

```markdown
ratatui 0.30, crossterm 0.29, tui-tree-widget 0.24 and a toolkit built on them.
```

with:

```markdown
ratatui 0.30, crossterm 0.29 and a toolkit built on them.
```

In `docs/decisions.md`, replace:

```markdown
`App::explore_entry` has two paths, and the asymmetry is the point.

`Alt+Enter` explores the entry the search sub-view has highlighted, which by
construction is one of the picker's own entries, so the tree can be built from
what is already in memory: no disk I/O, and the scope carried over intact. But
**Explore is also a palette command**, and the palette's target picker is built
from a fresh walk of *every* bucket (`open_entry_target_picker`), precisely so
it can offer a target when nothing is in context. Rescope the search to one
bucket and pick a path in another and the two disagree: `root::scope_root`
would root the tree at the scoped bucket, `build::identifier_path` would return
an empty identifier for a target that is not under it, and the tree would open
on the wrong bucket with **nothing selected** (blank, if the scoped bucket is
empty).

Neither half can be dropped. Always re-walking would cost the free `Alt+Enter`
entry and lose the scope the user chose; always trusting the scope would break
the promise that "the chosen path is what the tree opens to and selects". So
`root::covers` asks the question once, and only a `false` re-walks. Keeping the
check in `root.rs` next to `scope_root` is what makes it impossible for the two
to disagree about where a given entry set puts the tree.

## Why no movement may leave the tree with nothing selected

`TreeState::key_left` closes the selected node when it is open, and otherwise
**pops the last identifier** to move to the parent. On a depth-0 row there is
no parent, so it pops the selection empty; the vertical moves do the same thing
by a different route, falling back to an empty identifier whenever the widget
has no rendered identifier list to search. An empty selection is not a neutral
state: the widget reserves the highlight gutter only when something is
selected, so the whole tree shifts three columns, there is no cursor to read,
and `Enter` does nothing until an arrow key happens to recover.

`input::navigate` therefore captures the selection before the move and restores
it if the move emptied it. It sits in `navigate` rather than in the `Collapse`
arm because every arm can produce the same state, and because "a movement keeps
a cursor" is a property of movement, not of one key.

## Why a refresh drops a selection the new walk no longer holds

`rebuild` deliberately keeps the widget state, so a `Ctrl+R` that changes
nothing leaves the cursor where the user left it. After a delete that is
exactly wrong: the selection still names the trashed path, the palette offers
`Open '<gone>'`, and `Enter` acts on a file that no longer exists. So `rebuild`
now clears a selection the new entry set does not render: one that is neither
the `../` row's target, nor an entry's own path, nor a directory some entry
sits under (the synthesized levels are rows too, and
`entry::scan` emits no `Entry` for a bucket).

The check reads the entries rather than the built items because that is the
same input `build_items` renders from, so "is this still a row?" cannot drift
from what is on screen.
```

with:

```markdown
`Alt+Enter` explores the entry the search has highlighted, which is in the scope
of the search, so the tree opens at that scope. But **Explore is also a palette
command**, and the palette asks for an entry of *every* bucket. Rescope the search
to one bucket and pick a path in another, and a tree at the scope's root would not
have the path at all. `root::root_around` answers the brain root for such a path,
and the scope's root for every other. Always opening the brain root would lose the
scope the person chose. Always trusting the scope would break the promise that the
chosen path is what the tree opens to.

## Why a highlight without its row goes to the nearest one

After a delete, or when hidden files go out of sight, the highlighted row is gone.
Keeping its path would offer `Open '<gone>'` and act on a file that is not there.
Dropping the highlight, which brain did before, left the tree without a cursor
until the next arrow. The row that takes the place is what the person looks at
already, so it gets the highlight. Nothing is opened or confirmed by that: a
question on the screen keeps the path it was asked about.
```

In `docs/decisions.md`, replace:

```markdown
foreground again — it is a foreground computed from the row the cursor is
actually on.

**One style can still be per-row.** `highlight_style` is a single `Style`, but
only the selected row receives it (`if is_selected { buf.set_style(…) }`), so a
style derived from *that* row's kind is exactly right. `TreeView` keeps a
`HashMap<PathBuf, Node>` beside `items`, both returned from one
`build::build_tree` call so they cannot describe different builds, and
`selected_row_style()` answers with `render::tree_row_selected_style(kind,
hidden)` each frame. No item rebuild, no per-frame allocation, and nothing
re-walked.

**Oklab, not an sRGB multiply.** `render::theme::lifted` moves the row's colour by
```

with:

```markdown
foreground again: it is a foreground computed from the row the cursor is
actually on. The toolkit draws the row in its own color on the band, and
`render::theme::lift_highlighted_text` lifts every color it finds there, so the
search and the tree look the same.

**Oklab, not an sRGB multiply.** The row's colour moves by
```

In `docs/decisions.md`, replace:

```markdown
0.18 the two commonest rows — notes and directories — are far enough outside
```

with:

```markdown
0.18 the two commonest rows, notes and directories, are far enough outside
```

In `docs/decisions.md`, delete:

```markdown
- **`selected_row_background()` survives as the no-selection fallback.** With
  no row selected there is no kind to take a colour from, and the widget is
  free to paint whatever row it considers current, so naming a foreground would
  be the original bug again. Its absent foreground is still the load-bearing
  part and still has its own test.
```

In `docs/decisions.md`, replace:

```markdown
## Why showing hidden files is a second walk, not a wider one

`entry::scan` leaves dotted names out unless it is asked for them, so the picker's
entry set does not contain them — not filtered at render time, *absent*. That
left three ways to let the tree show them, and only one of them is honest.

Always asking for them would have been the smallest diff and the worst
outcome: the fuzzy picker is the one surface where a `.git/` subtree is pure
noise, and every entry the walk emits is a row the picker can rank and open.
Ranking a workspace's `.obsidian/workspace.json` above the note the user meant
is the search view getting worse so the tree can get better. Loading both sets
always and filtering per sub-view would pay the walk cost — in a brain with a
`.git/` directory, by far the biggest part of it — on every launch and every
`Ctrl+R`, to serve a mode that is off by default.

So the picker asks for a scan without them, and the tree's toggle owns the
extra walk: flipping `show_hidden` re-walks every bucket and rebuilds the tree where it
```

with:

```markdown
## Why hidden files are read only when they are shown

The fuzzy picker is the one surface where a `.git/` subtree is pure noise, so the
search never lists a dotted name. The tree shows them on request. Reading them
always and leaving them out per sub-view would pay for the walk of a `.git/`, by far
the biggest part of it, on every launch and every `Ctrl+R`, for a mode that is off
by default.

So the reading includes them only while the tree shows them, and the search
leaves them out of what it lists. Flipping the toggle reads the disk again and
shows the tree where it
```

In `docs/decisions.md`, delete:

```markdown
The same reasoning is why `App::restore_hidden_rows` re-walks after a rescope
or refresh instead of teaching `resync_tree` to carry hidden entries: the
picker-fed path stays the cheap one, and the tree tops itself up only when it
is actually showing them.
```

In `docs/decisions.md`, replace:

```markdown
- **Hidden means any dotted component below the walk root**, not just the final
  segment. The tree synthesizes the directories its entries nest under, so a
  visible-looking `.obsidian/notes.md` would drag `.obsidian/` back on screen
  as its parent — hiding the directory while showing its contents is not a
  state a reader can make sense of. One rule (the toolkit's `is_hidden_below`) serves
  both `Entry::is_hidden` and the synthesized ancestors, so the two cannot
  disagree. Re-rooting *into* a dotted directory still shows its contents,
  because the rule is relative to the root you asked for.
```

with:

```markdown
- **Hidden means any dotted component below the bucket**, not just the final
  segment. A visible-looking `.obsidian/notes.md` would drag `.obsidian/` back on
  screen as its parent. One rule (the toolkit's `is_hidden_below`) serves the tree,
  `brain search` and `brain stats`.
```

In `docs/features.md`, replace:

```markdown
  are looking for. Unlike `Alt+Enter` it carries no scope, so it re-walks every
  bucket for the one open.
```

with:

```markdown
  are looking for. Unlike `Alt+Enter` it carries no scope, and it reads the disk
  again on the way.
```

In `docs/features.md`, replace:

```markdown
- **What it shows.** Exactly the entries the search picker already collected:
  the same scope, the same hidden-file exclusion (until you ask for them), no
  second walk of the disk.
  Entering the tree therefore costs no disk I/O. (Four paths deliberately widen
  past the picker's entries, and only those re-walk: the `../` row, a
  palette-picked Explore target from outside the current scope, `Ctrl+E`, and
  a tree that is showing hidden files — the picker holds none of those.) It
  also means the tree is refreshed the way the list is: `Ctrl+R` re-walks the brain
  directory and rebuilds **both** sub-views from that one walk, so a refresh
  from either side can never leave the other holding a deleted entry. A
  refresh keeps the cursor where it was, unless the walk came back without it
  (you just trashed it), in which case the selection is dropped rather than
  left naming a path that is gone.
- **Rescoping follows.** The palette's *Search capture* / *Search projects* /
  … / *Global search* rows re-walk one bucket (or all of them) into the
  brain-directory view, and the tree moves to the new scope's root with them.
```

with:

```markdown
- **What it shows.** The same reading of the brain directory the search has, so
  opening the tree, exploring a path and going up cost no disk I/O. `Ctrl+R`
  reads the disk again, once, for **both** sub-views, and so do `Ctrl+E`, a
  rescope, the hidden-files toggle, a delete and a new PDF. A refresh keeps the
  query and the highlight. When the highlighted file is gone, the nearest row is
  highlighted.
- **What cannot be read.** A directory that is closed to brain costs only what is
  in it: everything beside it is there. The log (`Ctrl+P`, **Show brain logs**)
  names each path that could not be read and why, and says how many entries were
  found, so an empty brain directory and an unreadable one can be told apart.
- **Rescoping follows.** The palette's *Search capture* / *Search projects* /
  … / *Global search* rows put the search over one bucket (or all of them), and
  the tree moves to the new scope's root with them.
```

In `docs/features.md`, replace:

```markdown
  way. Showing them **re-walks**, because the search picker's entry set holds
  no dotted names at all — and the search sub-view is deliberately left that
  way: this is the tree's state, not the picker's. Hiding them again drops a
  cursor that was sitting on a dotted row rather than leaving it on a node
  nothing draws.
- **The cursor strengthens the row, it does not repaint it.** The selected row
  takes the selection background, bold weight, and a **stronger version of its
  own colour**, lighter on a dark background and darker on a light one, so moving
```

with:

```markdown
  way. Showing them reads the disk again. The search never lists a dotted name:
  this is the tree's state, not the picker's. Hiding them again moves a highlight
  that was on a dotted row to the nearest row that is left.
- **The cursor strengthens the row, it does not repaint it.** The selected row
  takes the selection background and a **stronger version of its own
  colour**, lighter on a dark background and darker on a light one, so moving
```

In `docs/features.md`, replace:

```markdown
  search), a synthetic `../` row sits at the top. `Enter` on it re-roots the
  tree one level up, re-walking because it deliberately widens past what the
  picker is holding. It disappears at the brain root, and
  the model refuses to return a parent at or above it, so the tree can never
  walk out of the workspace. `Ctrl+G` / `Ctrl+D` skip the row rather than
  acting on it.
- **Acting on a node.** `Enter` opens it exactly as the search sub-view would
  (text → editor tab, blob → system `open`, directory → Finder); `Ctrl+Enter`
```

with:

```markdown
  search), a `../` row sits at the top. `Enter` on it goes one directory up and
  highlights the one you came from. It disappears at the brain root, so the tree
  never leaves the workspace. `Ctrl+Enter`, `Ctrl+G` and `Ctrl+D` do nothing on it.
- **Acting on a node.** `Enter` opens it exactly as the search sub-view would
  (text → editor tab, blob → system `open`, directory → Finder); to open a
  directory in the tree, press `Space` or `→`. `Ctrl+Enter`
```

In `docs/features.md`, replace:

```markdown
- **Navigating.** `↑`/`↓` (or `Ctrl+K`/`Ctrl+J`), `PgUp`/`PgDn`, `Home`/`End`,
  `→`/`←` to expand and collapse, `Space` to toggle. With no query line to type
  into, the vim keys are free and alias the arrows: `h` collapses, `j` moves
  down, `k` moves up, `l` expands. Shifted, they are about the **level**
  instead: `H` and `L` jump to the first and last row among the selected node's
  own siblings — the children of its parent, at its own depth — where
  `Home`/`End` take the first and last row of the whole visible tree. At the
  top level the `../` row is genuinely the first of that list, so that is where
  `H` lands. **A movement never clears the highlight**: `←` on a top-level row
  has nothing to collapse, and leaves the row selected rather than leaving the
  tree with no cursor at all.
```

with:

```markdown
- **Navigating.** `↑`/`↓` (or `Ctrl+K`/`Ctrl+J`), `PgUp`/`PgDn` by the rows on
  the screen, `Alt+U`/`Alt+D` by half of them, `Home`/`End`, `→` to open a
  directory and then go to what is in it, `←` to close it and then go to the one
  around it, `Space` to toggle. With no query line to type
  into, the vim keys are free and alias the arrows: `h` is `←`, `j` moves
  down, `k` moves up, `l` is `→`. Shifted, they are about the **level**
  instead: `H` and `L` go to the first and last entry in the directory the
  highlighted one is in, where `Home`/`End` take the first and last row of the
  whole tree, `../` among them. While there is a row, one is highlighted.
- **Long names** end in `…` where the panel does. Every command acts on the whole
  path.
```

In `docs/features.md`, replace:

```markdown
contains the path, and otherwise from the full bucket set, because the target
picker offers every bucket while the search may be scoped to one. (Entering the
tree with `Alt+Enter`, or on a target the scope already holds, still costs no
disk I/O.) Its gray hint is `Alt+Enter`. Both wordings name the destination, so a
reader who knows they want "the explorer" and not "explore" still finds the
```

with:

```markdown
contains the path, and otherwise it is the brain root, because the target
picker offers every bucket while the search may be scoped to one. Its gray hint
is `Alt+Enter`. Both wordings name the destination, so a reader who knows they want "the explorer" and not "explore" still finds the
```

In `docs/glossary.md`, replace:

```markdown
| **tree sub-view** / **the tree** / **the file explorer** | The brain-directory view's directory tree: the entries the search picker already collected, nested under the current search scope, with a synthetic `../` row that re-roots one level up and never climbs above the brain root. "File explorer" is the same thing under the name its palette rows use — `Alt+Enter` opens it on the highlighted entry, `Ctrl+E` at the brain root with nothing expanded. | `tree::TreeView` (`src/tree/`); glue in `src/tui/tree_view.rs`; `EntryCommand::Explore`, `GlobalAction::OpenFileExplorer` |
| **hidden row** | A tree row whose path has a dotted component below the walk root — the dotted name itself *and* anything inside it. Out of sight by default; `.` (or the palette's Show / Hide hidden files row) brings them in, dimmed, and writes the choice to the portable `show_hidden_files` config. The search picker never lists them. | `Entry::is_hidden` (`src/entry.rs`), the toolkit's `is_hidden_below`; `TreeView::show_hidden`; `GlobalAction::ToggleHiddenFiles` |
```

with:

```markdown
| **tree sub-view** / **the tree** / **the file explorer** | The brain-directory view's directory tree: the same reading of the disk the search has, nested, opened at the current search scope, with a `../` row that goes one directory up and never above the brain root. "File explorer" is the same thing under the name its palette rows use — `Alt+Enter` opens it on the highlighted entry, `Ctrl+E` at the brain root with nothing expanded. | `tree::BrainTree` (`src/tree/`); glue in `src/tui/tree_view.rs`; `EntryCommand::Explore`, `GlobalAction::OpenFileExplorer` |
| **hidden row** | A tree row whose path has a dotted component below the walk root — the dotted name itself *and* anything inside it. Out of sight by default; `.` (or the palette's Show / Hide hidden files row) brings them in, dimmed, and writes the choice to the portable `show_hidden_files` config. The search picker never lists them. | `Entry::is_hidden` (`src/entry.rs`), the toolkit's `is_hidden_below`; `ShellState::is_showing_hidden`; `GlobalAction::ToggleHiddenFiles` |
```

In `docs/keybindings.md`, replace:

```markdown
| `Ctrl+R` | Refresh the list (re-walk the current scope, keep the query) |
```

with:

```markdown
| `Ctrl+R` | Read the brain directory again, every bucket of it. The query and the highlight stay |
```

In `docs/keybindings.md`, replace:

```markdown
The same entries the search sub-view collected, nested under the current search
scope instead of listed flat. It has no query line, so a printable character is
```

with:

```markdown
The same reading of the disk the search has, nested instead of listed flat, and
opened at the scope of the search. It has no query line, so a printable character is
```

In `docs/keybindings.md`, replace:

```markdown
| `PgUp` / `PgDn` / `Home` / `End` | Page / first / last row of the whole tree |
| `H` / `L` | First / last row among the selected node's **siblings** — its own level, inside its own directory |
| `→` / `←` (`l` / `h`) | Expand / collapse the selected node |
| `Space` | Toggle the selected node |
```

with:

```markdown
| `PgUp` / `PgDn` | Up / down by as many rows as the tree shows |
| `Home` / `End` | First / last row of the whole tree, `../` among them |
| `H` / `L` | First / last entry in the directory the highlighted one is in |
| `→` (`l`) | Open the directory, or go to the first thing in an open one |
| `←` (`h`) | Close the directory, or go to the one around a closed one or a file |
| `Space` | Open / close the directory |
```

In `docs/keybindings.md`, replace:

```markdown
| `Enter` on `../` | Re-root the tree one level up (never above the brain root) |
```

with:

```markdown
| `Enter` on `../` | Go one directory up (never above the brain root) and highlight the one you came from |
```

In `docs/keybindings.md`, replace:

```markdown
| `Ctrl+R` | Re-walk the brain directory (refreshes **both** sub-views from one walk) |
```

with:

```markdown
| `Ctrl+R` | Read the brain directory again, once for **both** sub-views. The query and the highlight stay |
```

In `docs/keybindings.md`, replace:

```markdown
run, on whichever path the tree has selected. The `../` row is the exception: it
carries the directory it re-roots to rather than an entry, so `Ctrl+G` and
`Ctrl+D` skip it rather than acting on it.
```

with:

```markdown
run, on whichever path the tree has highlighted. The `../` row is no entry, so
`Ctrl+Enter`, `Ctrl+G` and `Ctrl+D` do nothing on it. Moving the highlight never
opens anything, and a question on the screen keeps the file it was asked about.
```

In `docs/keybindings.md`, replace:

```markdown
dimmed on top of it. The tree re-walks for them, because the search picker's
entry set never holds a dotted name — and the search sub-view keeps it that
way.
```

with:

```markdown
dimmed on top of it. The tree reads the disk again for them. The search never
lists a dotted name.
```

In `docs/testing.md`, replace:

```markdown
- **The rows of the directory tree** (`render/mod.rs`). Every kind of file has
  its own color, a hidden one is dimmed, and the row of the cursor stands out
  from itself.
```

with:

```markdown
- **The rows of the directory tree** (`render/mod.rs`, `tree/view/tests.rs`).
  Every kind of file has its own color, a hidden one is dimmed, and the row of the
  cursor stands out from itself.
- **The tree in the shell** (`tui/app_brain/tests/tree.rs`). Pages of what is on the
  screen, the highlight after a delete, after hidden files go and after going up,
  long names, and an empty tree, each through the keys a person presses.
```

- [ ] **Step 11: Commit**

```sh
perl -0pi -e 's/^(version = "\d+\.\d+\.)(\d+)/$1 . ($2 + 1)/me' Cargo.toml
cargo metadata --format-version 1 > /dev/null
git add -A Cargo.toml Cargo.lock src tests docs
git commit -m "feat: show the brain directory in the toolkit's tree (v$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1))"
```

### Task 3: Finish

**Files:** none.

- [ ] **Step 1: Check what is left**

```sh
git diff --diff-filter=D --name-only --no-renames origin/main... | wc -l
rg -n 'tui.tree.widget' Cargo.toml src
rg -n 'collect_with|hidden_below\(|Hidden::' src/entry.rs src/tui src/tree
rg -n 'mod (build|siblings)\b|TreeView\b' src/tree src/tui
```

Expected: `2`, and nothing from the three searches.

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
  --supported-dir "$SUPPORTED" --results "$RESULTS/toolkit-tree-m1.jsonl"
python3 -B scripts/check_m2_sessions.py --matrix all --brain target/release/brain \
  --lease-brain target/test-leases/fast-test/brain \
  --supported-dir "$SUPPORTED" --results "$RESULTS/toolkit-tree-m2.jsonl"
```

Expected: every case `PASS`. For one flaky case, `--cases <name>` runs it alone.

- [ ] **Step 4: Needs a person: look at it once**

This holds nothing back. Someone opens brain on a workspace of their own in a
terminal 100 columns wide, with `target/release/brain -w <workspace>`, and

- finds a file in the search, presses Alt+Enter, and goes up with `../` as far as
  it goes;
- presses Enter on a directory, which opens Finder, and Space on it, which opens
  it in the tree;
- presses `.` twice, and looks for the entry `brain directory scan` in the log.

- [ ] **Step 5: Push**

```sh
git push -u origin HEAD
git log --oneline origin/main..HEAD
```

Expected: two commits, each with its version. The repository has no CI
workflow, so Steps 2 and 3 are the checks.

Landing means the search and the tree of brain agree on what is there, and every
list and tree a person moves in is the toolkit's.
