# Roadmap spec

How the rest of the toolkit gets built and adopted: every remaining milestone
of [`../milestones.md`](../milestones.md) as one deliverable, cut into slices
that can each be built, reviewed and landed alone.

[`architecture.md`](architecture.md) holds the design, and
[`../milestones.md`](../milestones.md) holds the order and the exit criteria.
This spec adds what they leave open: the signatures that cross a crate
boundary, the rules a slice follows, which slice delivers which milestone, and
the steps only a person can take. Each remaining crate has its own spec with
its full public API:

| Crate | Spec | Milestones |
| --- | --- | --- |
| `avandar-tui-term` | [`avandar-tui-term.md`](avandar-tui-term.md) | M3 |
| `avandar-tui-widgets` | [`avandar-tui-widgets.md`](avandar-tui-widgets.md) | M4, M10, M11, M12 |
| `avandar-tui-charts` | [`avandar-tui-charts.md`](avandar-tui-charts.md) | M5 |
| `avandar-tui-tasks` | [`avandar-tui-tasks.md`](avandar-tui-tasks.md) | M6 |
| `avandar-tui-pty` | [`avandar-tui-pty.md`](avandar-tui-pty.md) | M7 |
| `avandar-tui-agent` | [`avandar-tui-agent.md`](avandar-tui-agent.md) | M8 |
| `avandar-tui-document` | [`avandar-tui-document.md`](avandar-tui-document.md) | M9.a, M9.b |

Where this spec and a crate spec both show a signature, they show the same
one. If they ever differ, this spec is right for anything in
[Shared interfaces](#shared-interfaces-and-invariants), and the crate spec for
everything else.

## Outcome

- Eight building-block crates and the umbrella exist, each passing the layers
  the architecture spec's testing table gives it.
- dif, huckleberry-cli and brain run on them. Each app has deleted the copies
  the toolkit replaced, and its own tests pass.
- brain is on ratatui 0.30 and crossterm 0.29.
- The workspace can be published by one reviewed step, and nothing is
  published before a person authorizes it. Once it is, every app depends on
  one published version.

## Non-goals

- Everything under "Not planned" in [`../milestones.md`](../milestones.md) and
  "What is left out" in [`architecture.md`](architecture.md).
- Tasks ATK-15 and ATK-17, quickstarter's `rust-tui` template, and
  huckleberry-cli's move from `jiff` 0.2 to `jiff` 1. Its time dial therefore
  stays its own (see [M12](#m12-widgets-input)).
- New features in the apps. An adoption changes behavior only where a
  milestone names a bug to fix, or where this spec's decisions say so.
- Preparing any app for a crate it does not adopt.
- 1.0, versioning crates apart, and a ninth crate unless M12's check finds a
  reason.

## Constraints

| Constraint | Effect |
| --- | --- |
| This repository is public | No local paths, private notes or personal data in anything committed. Published READMEs, manifests and rustdoc never name personal apps. |
| `unsafe` is forbidden, Rust 1.88 is the floor | Platform calls go through maintained crates. A dependency with a higher floor needs a decision first. |
| crossterm is the only backend | Terminal replies are read through its events, not from raw bytes, in library code. |
| iTerm2, xterm.js, tmux in both, on macOS, Linux and Windows | A default never relies on something one of them lacks. |
| Windows runs only on CI | Anything that touches Windows needs a pushed branch before it can be called done. |
| dif takes pull requests into `develop` | Each dif slice is one pull request, merged only after the maintainer approves that pull request. |
| huckleberry-cli publishes a release on every push to `main` | A push there is a release boundary. A judgment that applies to a change is made before the push. |
| brain's milestone gate includes live session checks | They run after each brain slice, in that repository's own harness. |
| Publishing is not authorized yet | No slice waits for a release except the ones that switch an app to the published crates. |

## Architecture

The crate map, dependency graph, module lists, feature lists and platform
table in [`architecture.md`](architecture.md) stand. Four amendments come from
planning, and the architecture spec carries them:

1. **Text rows are available as lines.** A part whose layout is rows of text
   returns those rows as ratatui `Line`s, and its widget draws exactly the
   same rows. See [Rows as lines](#rows-as-lines).
2. **The pty crate also owns** answers to a child's terminal queries, two
   environment modes, allowlist prefixes, and a staged shutdown that can be
   retried.
3. **Dependency versions**: `process-wrap` 11 (its floor is 1.88), `nix` 0.28
   for the pty crate on Unix, to match `portable-pty`.
4. **Apps pin a commit until a release exists.** See
   [How apps depend on the toolkit](#how-apps-depend-on-the-toolkit).

How the workspace grows:

| Step | What a slice does |
| --- | --- |
| Create a crate | Adds `crates/<name>` with `publish = false` unless the same slice completes it, its `[workspace.dependencies]` rows with one-line reasons in `docs/architecture.md`, and its row in the crate table. |
| Extend a crate | Adds modules, with the features they need. Items that exist never change behavior. |
| Complete a crate | The slice that makes the crate's testing row pass removes `publish = false`, adds the umbrella feature with its pass-through features and glue, and moves the spec to `docs/archive/` when no later milestone extends the crate. |

`publish = false` is what keeps a half-built crate out of a release that
happens between two slices. The umbrella never depends on such a crate, so the
umbrella can always be packaged.

## Data flow

The app owns the loop. A frame and an event go through the crates like this:

```
start     term::guard borrows the terminal
          term::colors asks for the background ---> style::theme picks a palette

draw      app state ---> widgets, charts, document, pty::render ---> Frame
          each part records its areas -----------> HitAreas<Target>

event     crossterm event
            mouse ---> ratatui_mouse controller ---> MouseOutcome
            key -----> modal, then focused part, then command::motion
            paste ---> focused input, or pty::paste into the pane
          every handler returns an outcome, and the app acts on it

time      the smallest next_deadline() of all parts ---> the poll timeout
          tick(now) on every pass

work      tasks::* threads or futures ---> collected without waiting, per pass
          pty reader thread ---> the pane's screen ---> "output arrived"

agent     adapter: intent ---> InputSequence ---> transport ---> pane writer,
          which waits each write's settle time before it writes

stop      term::guard restores in reverse order, on every path
          the pane stops its process group, tasks stop their children
```

Three flows cross repositories:

- **Code**: a toolkit slice lands on `main`, and the app slice pins that
  commit.
- **Findings**: an adoption that needs a toolkit change sends it back as a
  toolkit slice of its own, with its tests, before the adoption lands. An app
  never patches its pinned copy.
- **Releases**: see [Release flow](#release-flow).

### How apps depend on the toolkit

Until a release holds every part an app uses, the app pins **one full commit
SHA** of toolkit `main` for every toolkit crate, and commits its lockfile:

```toml
avandar-tui-kit = { git = "https://github.com/AvandarLabs/avandar-tui-kit", rev = "<40-character commit>", features = ["term", "widgets"] }
```

- The commit has landed on `main` and can be fetched by anyone. Never a
  branch, a tag invented for the purpose, or a commit that exists on one
  machine.
- Every toolkit crate in one app has the same `rev`. Two would compile two
  copies whose types do not mix.
- An adoption slice moves the pin forward when it needs something newer. It
  runs all of the app's tests, not only the ones near the new part.
- Apps depend on the umbrella. dif is the exception until M7: it needs
  `ratatui-mouse` with `vt100`, which the umbrella turns on only with `pty`.
  It uses the single crates until the pane arrives, then moves to the
  umbrella.
- The last slice in each app replaces the pin with one published version that
  has every API the app uses, and checks a locked build.

### Release flow

release-plz is configured in M2 and stays off until a person turns it on.

1. A push to `main` runs CI. Packaging checks run on every push, released or
   not.
2. When the repository variable `RELEASES_ENABLED` is `true` and CI passed on
   that exact commit, release-plz opens or updates a release pull request with
   the next version and the changelog.
3. A person reviews the version, does the release checklist in
   [`../testing.md`](../testing.md), and merges.
4. CI runs on the merge commit. Only after it passes, a second job confirms
   that the commit came from the release pull request, by asking GitHub which
   merged pull request it belongs to and checking the branch, the base and the
   author. It then publishes in dependency order and makes one tag and one
   GitHub release for the workspace.

No other push publishes. The first version is a candidate, not a promise: tag
`v0.1.0` exists, so a first release without a breaking change is 0.1.1. The
release pull request's own diff decides, and any manual bump is made there.

## Shared interfaces and invariants

These are the signatures more than one crate or app relies on. A slice that
needs to change one raises it first, because plans in other slices name it.

### Handlers, time and scrolling

The conventions in the architecture spec, as every crate writes them:

```rust
// A part that reads keys. A key release is always `Ignored`.
pub fn handle_key(&mut self, key: &KeyEvent) -> {Part}Outcome;

// A part that takes text accepts a whole paste. Line breaks are the part's
// rule: a single-line editor replaces them with spaces, a pane forwards them.
pub fn handle_paste(&mut self, text: &str) -> {Part}Outcome;

// A part that waits.
pub fn next_deadline(&self) -> Option<Instant>;
pub fn tick(&mut self, now: Instant) -> {Part}Outcome;

// A part that scrolls. Negative rows are toward the start.
pub fn scroll_by(&mut self, rows: i32) -> i32;
pub fn scroll_to_start(&mut self);
pub fn scroll_to_end(&mut self);
pub fn page_rows(&self) -> u16;
```

- Every outcome enum has `Ignored`, meaning the app handles the event as if
  the part were not there. `Consumed` means there is nothing for the app to
  do. A type that answers a question instead of handling an event
  (`TaskStatus`, `PaneStatus`) is named `{Part}Status` and has neither.
- Pasted text has `\n` line breaks on every platform when it reaches a part.
  The pane turns them into what its child expects.
- A handler never draws, writes to the terminal, sends to a child, or reads a
  clock. A form's handlers also take the app's own context, which they pass to
  its controls and never keep.
- `write_` names the exception: `Pane::write_key` and `Pane::write_paste` send
  to the child, because sending is their whole purpose.
- A key held down moves and edits, and never confirms.
- Drawing records only what drawing produces: areas, the visible row count, a
  clamped offset.

### Style

`avandar_tui_widgets::style` is what charts, document and pty share. It
imports nothing from its sibling modules.

```rust
// style::theme
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    Heading, Accent, Value, Selected, Muted, Faint,
    Success, Warning, Error, Info, Prompt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Palette { Dark, Light, Unknown, NoColor }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme { /* private */ }

impl Theme {
    /// A theme for a palette the app chose itself. Selected rows are
    /// reversed, since no background color is known.
    pub const fn from_palette(palette: Palette) -> Self;

    /// The theme for what the terminal answered. `None`, or a color that is
    /// not `Color::Rgb`, gives the unknown palette. `is_color_disabled` wins
    /// over any color.
    pub fn from_background(background: Option<Color>, is_color_disabled: bool) -> Self;

    pub const fn palette(&self) -> Palette;
    pub fn style(&self, role: Role) -> Style;

    /// `base` as it looks on a selected row, keeping its own text color.
    pub fn selected_over(&self, base: Style) -> Style;

    /// This theme with one role drawn differently, for an app that keeps a
    /// look of its own.
    #[must_use]
    pub fn with_role(self, role: Role, style: Style) -> Self;
}

/// A role of the theme, or a style the app made for a role of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paint { Role(Role), Style(Style) }
impl Paint {
    pub fn to_style(self, theme: &Theme) -> Style;
}

// style::width
/// The cells `text` takes, grapheme cluster by grapheme cluster, as ratatui
/// places them.
pub fn cell_width(text: &str) -> usize;
/// `text` with the clusters terminals disagree on rewritten. Borrows when
/// there is nothing to rewrite.
pub fn text_to_portable(text: &str) -> Cow<'_, str>;

/// How wide a part may lay its rows out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidthLimit {
    /// As wide as the content needs, for output that is not a screen.
    Natural,
    /// At most this many cells.
    Cells(u16),
}

// style::wrap
/// Breaks at whitespace and drops it there. A word longer than `width` is
/// split between grapheme clusters.
pub fn wrap_line(line: &Line<'_>, width: u16) -> Vec<Line<'static>>;
/// The byte range of each row `wrap_line` makes from the same text.
pub fn wrap_ranges(text: &str, width: u16) -> Vec<Range<usize>>;
pub fn wrapped_height(lines: &[Line<'_>], width: u16) -> usize;

// style::fit
pub fn truncate_to_width(text: &str, width: usize) -> Cow<'_, str>;
pub fn truncate_line(line: &Line<'_>, width: usize) -> Line<'static>;
pub fn allocate_column_widths(natural_widths: &[u16], available_width: u16) -> Vec<u16>;

// style::glyph
/// The first character of `text` that no terminal measurement covers.
pub fn find_unmeasured_glyph(text: &str) -> Option<char>;
```

- `cell_width(text)` always equals the cells ratatui uses to draw `text`.
- Text that came from the app goes through `text_to_portable` before it is
  measured or drawn. What the app stores is never rewritten.
- Every drawing crate runs `find_unmeasured_glyph` over its own glyph
  constants in a test.

### Rows as lines

Applies to charts, tables, listings, menus, documents, questions and notices:
any part whose layout is rows of text.

```rust
// Height follows from the content.
pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
// The part fills a given box.
pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
```

- A function of its arguments: same values in, same lines out.
- ratatui passes no theme to a widget, so a part makes one that has it.
  `to_widget(&self, theme: &Theme)` is for a part that drawing changes nothing
  in. `to_widget_mut(&mut self, theme: &Theme)` is for one that remembers its
  last draw: areas, the page height, the first row shown. Both return a
  borrowing `Widget`. Where content and view state are two types, as in the
  data table, the widget is a `StatefulWidget` over the state.
- The widget draws these rows and no others. A test in each crate renders the
  widget into a buffer, renders the lines into another, and compares every
  cell.
- No line is wider than the limit, by `cell_width`.
- The toolkit stops at `Line`. Turning lines into ANSI codes, choosing a
  stream, plain output, moving the cursor and clearing rows are the app's.
- `Natural` never truncates.

### Mouse areas

A widget that records areas has, under its crate's `mouse` feature:

```rust
/// Adds the areas of the last draw, bottom first.
pub fn register_hit_areas<T>(
    &self,
    hit_areas: &mut HitAreas<T>,
    to_target: impl FnMut({Part}Target) -> T,
);
```

`{Part}Target` names what was under the pointer (`Row(index)`, `Tab(id)`), and
the app wraps it in its own target type.

### Terminal color to theme

`avandar-tui-term` never names a role and `avandar-tui-widgets` never asks the
terminal. A ratatui color is what passes between them:

```rust
// avandar_tui_term::colors
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BackgroundColor { pub red: u8, pub green: u8, pub blue: u8 }

impl BackgroundColor {
    /// WCAG relative luminance, 0.0 to 1.0.
    pub fn luminance(self) -> f64;
    /// Whether the luminance is below 0.179.
    pub fn is_dark(self) -> bool;
}
impl From<BackgroundColor> for ratatui::style::Color; // Color::Rgb

// avandar_tui_term::environment
/// `NO_COLOR` is present and not empty.
pub fn is_color_disabled(no_color: Option<&OsStr>) -> bool;
```

The two crates cannot share the luminance function without depending on each
other, so a test in the umbrella compares them: for a grid of colors,
`BackgroundColor::is_dark` and the palette `Theme::from_background` picks
agree.

### Editing and motions

```rust
// avandar_tui_widgets::input::line, shared by fields, palette and pickers
pub struct LineEditor { /* private */ }
impl LineEditor {
    pub fn new() -> Self;
    pub fn from_text(text: impl Into<String>) -> Self;
    pub fn text(&self) -> &str;
    /// The cursor as a byte offset on a grapheme boundary.
    pub fn cursor(&self) -> usize;
    pub fn handle_key(&mut self, key: &KeyEvent) -> LineOutcome;
    pub fn handle_paste(&mut self, text: &str) -> LineOutcome;
}

// avandar_tui_widgets::command::motion
/// Keys to the app's own motion type. An app may use the toolkit's `Motion`
/// or its own enum.
pub struct MotionTable<M> { /* private */ }
impl<M: Clone> MotionTable<M> {
    pub fn new(bindings: impl IntoIterator<Item = (KeyChord, M)>) -> Self;
    pub fn motion_for(&self, key: &KeyEvent) -> Option<&M>;
}
```

A cursor moves by grapheme cluster and never lands inside one. Selection
indexes a part returns are positions in the data the app gave it, never in
the filtered or grouped view.

### Pane and agent

The agent crate's core does not depend on the pty crate. Its `pty` feature
turns one write type into the other.

```rust
// avandar_tui_pty
/// Bytes for the child, and how long to wait before writing them. `Debug`
/// shows the wait and the number of bytes, never the bytes.
#[derive(Clone, PartialEq, Eq)]
pub struct PaneWrite { pub settle: Duration, pub bytes: Vec<u8> }

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaneStatus {
    Running,
    /// The child ended with this status.
    Exited(PaneExit),
    /// The system could not say. The child may still be running.
    Unknown,
}

// avandar_tui_agent
/// The same rule for `Debug`: what a person typed never reaches a log.
#[derive(Clone, PartialEq, Eq)]
pub struct InputWrite { pub settle: Duration, pub bytes: Vec<u8> }

/// Writes in order. Built from text and keys, never from raw bytes the app
/// has not cleaned.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputSequence { /* private */ }
impl InputSequence {
    pub fn writes(&self) -> &[InputWrite];
}
```

- Writes reach the child in order, each after its settle time, and two
  sequences never interleave.
- Submitting is its own write, later than the text it submits.
- Text for a child is one bracketed paste, when the child asked for bracketed
  paste, with control characters removed. A paste can never end itself early.
- `vt100` types stay out of every public signature except
  `ratatui-mouse`'s `vt100` feature.
- Dropping a pane, a task or a child leaves no process behind.
- A child's environment, an agent's launch values and typed text never appear
  in `Debug` output or errors.
- No default launch skips an agent's permission prompts.
- Only a panic on the thread that owns the terminal gives it back. A worker's
  panic that a task turns into a value leaves the screen alone.

### Dependencies between crates

| Shared version | Held at | Because |
| --- | --- | --- |
| `vt100` | 0.16 | `tui-term` 0.3 and `ratatui-mouse` share its types |
| `nix` | 0.28 for pty | `portable-pty` 0.9 uses it. `process-wrap` brings its own newer copy only with the optional `process` feature. |
| `jiff`, `clap` | 1, 4 | An app shares their types with the feature that needs them |
| `ratatui` | 0.30, no default features | Only `ratatui-mouse` moves to `ratatui-core` |
| `rustix` | 1 | The labs use it already, and `process` sees an exit with it before the child is collected |

These types stay private: `portable-pty`, `nix`, `process-wrap`, `tui-term`,
`nucleo-matcher`, `tui-tree-widget`, `walkdir`, `pulldown-cmark` and `open`.

## Error cases

Every crate spec lists its own errors. These cross crates or repositories:

| Case | What happens |
| --- | --- |
| A terminal step fails partway through startup | The guard undoes the steps that worked, in reverse, and returns the first error with what it could not undo |
| Restoring fails | Every remaining step still runs. `restore()` reports the failures, and a drop ignores them. |
| No answer to the background query | The unknown palette. A late answer is swallowed and reported as a color. |
| A kitty flag push on Windows | Skipped, and listed as skipped in the guard's report |
| A child dies while a write is waiting | The write is dropped and the pane reports an error value, never a panic |
| A child ignores the first shutdown signal | The next stage runs. If members of the group are still alive at the end of the budget, shutdown says so and can be called again. |
| The system cannot say whether a child ended | `Unknown`, which no caller may treat as exited |
| An agent refuses to resume | Remembered only on proof: the child ended early and its output names the refusal. Otherwise the session is kept. |
| A file an agent owns changed format | No evidence, so the session starts fresh |
| A plan's assumption about earlier code is wrong when the slice starts | The plan is corrected against the landed code before any implementation |
| An adoption needs something the toolkit lacks | A toolkit slice first, then the pin moves |
| A toolkit change breaks an app that pins an older commit | Nothing breaks until that app moves its pin, and its slice deals with it |
| A release job runs on a commit that is not a merged release pull request | It stops and publishes nothing |
| Part of a release publishes and the rest fails | A published version is permanent, so the job is rerun and continues with what is missing. Nothing is yanked automatically. |

## Verification

[`../testing.md`](../testing.md) defines the layers. The architecture spec's
table says which crate needs which. In addition:

- **Red first.** Each behavior has a failing test before its code.
- **Checks at the end of a slice**, once, not after each task:

  ```sh
  cargo fmt --all --check
  cargo clippy --workspace --all-targets --all-features -- -D warnings
  cargo test --workspace --all-features
  RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps
  just lint-targets
  ./scripts/ci/check-features.sh
  ```

- **CI on the pushed branch** passes on all three platforms before a slice
  lands. Windows evidence comes from there only.
- **Layers 5 and 6** run in the slice that completes a crate's terminal
  behavior, from the machine that has them, never on its desktop.
- **Harness programs are found, not listed.** From M3 on, a lab program is
  described by one file in the xterm harness, which the harness and CI read.
  Adding a lab edits no shared list.
- **An adoption runs the app's whole suite**, with the commands that app's own
  docs give, and its own terminal checks where it has them.
- **No flaky test.** A failure is explained and fixed. Nothing is retried
  until it passes, and nothing sleeps for a fixed time.

| Repository | Checks before a slice lands |
| --- | --- |
| This one | The commands above, and CI on the pushed branch |
| `AvandarLabs/avandar`, in `apps/difit-wrapper` | `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, and that repository's CI on the pull request |
| `jpsyx/huckleberry-cli` | `just check`, `cargo test --locked`, and its interactive terminal scenarios when a slice touches the shell, prompts, lists or forms |
| `jpsyx/brain` | Its offline suite, clippy in release mode, and both of its live session matrices, as its testing docs say |

## Integrated acceptance criteria

The deliverable is done when all of these hold, each shown by a command or a
recorded run:

1. All eight crates and the umbrella are publishable. Each passes its layers,
   and the packaging check passes for each.
2. An app that turns on only `charts` compiles no terminal emulator,
   pseudo-terminal library, markdown parser, async runtime or command-line
   parser, as `cargo tree` shows. An app with `mouse` alone compiles no
   terminal emulator.
3. Every feature compiles alone and all compile together, on three platforms,
   at Rust 1.88.
4. `term_lab`, `pane_lab`, `widget_lab` and `mouse_lab` pass in xterm.js on
   three platforms, in stock and full tmux, and in iTerm2 alone and in tmux.
5. No lab leaves a terminal mode set after a clean exit, an error or a panic,
   and no pane, task or agent leaves a process behind, on three platforms.
6. dif, huckleberry-cli and brain each build from one toolkit version. No
   local copy of a replaced module is left, which each app's last slice
   checks file by file against the adoption tables in the milestones.
7. The brain bugs listed under M13 are each covered by a test that failed
   before its slice.
8. The same key, paste or wheel movement gives the same outcome in each app as
   before its adoption, except for the changes listed under
   [Behavior that changes on purpose](#behavior-that-changes-on-purpose).
9. After authorization, one release holds every API the three apps use, and a
   locked build of each app from crates.io passes its tests.

Items 1 to 8 need no release. Item 9 waits for the maintainer.

### Behavior that changes on purpose

| App | Change | Milestone |
| --- | --- | --- |
| dif | Colors follow the terminal's background and `NO_COLOR` | M4 |
| dif | Copying over SSH fills the clipboard of the machine in front of the person, not the remote one. Text too long for that route is refused with a message and not cut. | M3 |
| dif | A multi-line paste reaches the agent as one paste, function keys and modified arrows work in it, and closing dif ends programs that ignored a hang-up | M7 |
| dif | A queued prompt is submitted by a separate key press, 400 ms after its text instead of 200 ms | M8 |
| dif | Links and files open on Linux and Windows too, and `file:12:5` opens line 12 | M9.a |
| dif | Markdown: quotes get a bar, blank lines in code blocks stay, wide tables share the width, a copied paragraph is one line, and moving up or down keeps the column | M9.a |
| dif | The palette filters by words, not by substring, and Enter with no row left keeps it open | M10 |
| dif | Arrow keys in the start-review dialog follow the order of the buttons | M12 |
| huckleberry-cli | Colors follow the terminal's background, and `NO_COLOR` also covers the full-screen interface | M4 |
| huckleberry-cli | Hours beside dashboard stripes align right, summary notes wrap at spaces, separators take their row's color, and one misaligned plot axis row is fixed | M5 |
| brain | Dragging is reported to brain, so the wheel works in iTerm2 | M13 |
| brain | A paste reaches the agent as one bracketed paste | M13 |
| brain | A pane whose child's state the system cannot tell stays open, where it closes today | M13 |
| brain | A crash restores the terminal before its message prints | M13 |
| brain | Colors that a shared role covers follow the terminal's background. Its priority, due and status colors stay its own. | M13 |
| All three | Emoji sequences the terminals disagree on are drawn in a plainer form. Stored and copied text keeps them. | M4 on |

## Slices

A slice is one reviewable change to one repository that leaves it working.
Names are stable: a milestone, then what the slice delivers. Counts are an
estimate, and a slice found too large when its turn comes may be split if its
outcome and interfaces stay the same.

### Rules for slices

- **Toolkit first, adoption soon after.** The first real caller of a part
  moves to it as soon as the part works, before the next family is built on
  assumptions about it.
- **One app, one slice at a time.** Slices in one app share its manifest,
  version, lockfile and docs, so each needs the one before it.
- **Rows are not a dependency.** Two toolkit slices may run at the same time
  when the only files both touch are the root manifest, the lockfile, the
  umbrella's manifest and `lib.rs`, and the tables of `docs/architecture.md`,
  and each only adds its own rows. Anything else in common gives them an
  order: a shared feature key, glue between two blocks, shared code, or a
  test that needs both.
- **Each slice passes alone** on the base it started from.
- **The second one to land** rebases onto the first, keeps both sets of rows,
  regenerates the lockfile and reads its diff, and runs every check again on
  the result.
- **Plans** are in `docs/plans/`, one per slice, with an index. The
  change that finishes a toolkit slice deletes its plan. The plan of a slice
  in an app is deleted here by a docs change once the slice has landed there.

### M2: publishing

| Slice | Outcome | Boundary | Needs |
| --- | --- | --- | --- |
| `m2-publish-ready` | `ratatui-mouse` builds on `ratatui-core`. Both crates have metadata, READMEs and docs.rs settings. CI packages every publishable crate, and checks the features of every crate, published or not. release-plz is configured and does nothing. | No publish, no version bump, no tag | none |
| `m2-first-release` | The workspace is on crates.io, and the docs say how to depend on it | Starts only when the maintainer authorizes publishing and adds the credential | `m2-publish-ready` |
| `dif-published-crates` | dif builds from one published version | The dependency switch only | `m2-first-release`, `m12-dif-confirm` |
| `huckleberry-published-crates` | huckleberry-cli builds from one published version | The dependency switch only | `m2-first-release`, `m4-huckleberry-background` |

brain's switch is part of `m13-brain-closeout`. Each switch needs a release
that already holds every API the app uses, which may be a later one than the
first.

### M3: `avandar-tui-term`

| Slice | Outcome | Boundary | Needs |
| --- | --- | --- | --- |
| `m3-term-guard` | The crate exists with `error`, `environment`, `screen`, `keyboard`, `guard` and `panic`, and the guard's mouse step | No input reading, no color query, no lab | `m2-publish-ready` |
| `m3-term-input` | `input`, `colors` and `clipboard` | Pure parts and thin shells, layer 1 and CI | `m3-term-guard` |
| `m3-term-labs` | `capability_probe` lives in the crate, `term_lab` passes layers 3 to 7, `rig/probe` is gone, the harness finds labs from files, the umbrella has `term` and its `mouse` glue | Completes the crate | `m3-term-input`, `m4-style` |
| `m3-dif-term` | dif's setup, teardown, panic hook and clipboard are the toolkit's | Bracketed paste stays off until M7 | `m3-term-labs` |
| `m3-huckleberry-term` | The session owner, the inline prompts' raw mode, key-or-paste waits and the panic hook are the toolkit's. The declared Rust version is 1.88. | No drawing change | `m3-term-labs` |

### M4: widgets, style

| Slice | Outcome | Boundary | Needs |
| --- | --- | --- | --- |
| `m4-style` | `avandar-tui-widgets` with the whole `style` family, the isolation test, the glyph check with every glyph the later crates draw measured in all thirteen configurations, the umbrella's `widgets` | No other module family | `m2-publish-ready` |
| `m4-dif-theme` | dif draws through roles, asks for the background and honors `NO_COLOR` | Color and width only. The maintainer judges the colors in the pull request. | `m4-style`, `m3-dif-term` |
| `m4-huckleberry-width` | Column fitting, wrapping, truncation and every character count use `style` | No color change | `m4-style`, `m3-huckleberry-term` |
| `m4-huckleberry-theme` | The eleven generic roles come from the toolkit. The app's eleven own roles have a value in all four palettes. `NO_COLOR` covers the full-screen interface. | A dark terminal looks the same. Detection stays off. | `m4-huckleberry-width` |
| `m4-huckleberry-background` | The background is asked for, and the app's docs drop the rule that assumes a dark terminal | Pushed only after the maintainer has judged the palettes | `m12-huckleberry-prepared` |

`m3-term-labs` needs `m4-style` because both change the probe: the first moves
it, the second adds width samples to it. It also compares the two crates' idea
of a dark background.

`m4-huckleberry-background` is last in its app on purpose. Its judgment needs
a person, and a push there publishes, so nothing else may wait behind it.

### M5: `avandar-tui-charts`

| Slice | Outcome | Boundary | Needs |
| --- | --- | --- | --- |
| `m5-charts-series` | The crate with `format`, `bar`, `sparkline`, `stripes` and `columns` | No plot, no tables | `m4-style` |
| `m5-charts-tables` | `plot` and `table`, the dashboard and version recipes, the umbrella's `charts` | Completes the crate | `m5-charts-series` |
| `m5-huckleberry-text-charts` | Format helpers, trends, stripes and the receipt table | Output that is not a terminal stays byte for byte the same | `m5-charts-tables`, `m4-huckleberry-theme` |
| `m5-huckleberry-plots` | The daily columns, the comparison line plot and the curve smoothing under it | The metric catalog stays | `m5-huckleberry-text-charts` |
| `m5-huckleberry-data-table` | The browsable table with grouped headers | The metric catalog stays | `m5-huckleberry-plots` |

### M6: `avandar-tui-tasks`

| Slice | Outcome | Boundary | Needs |
| --- | --- | --- | --- |
| `m6-tasks-core` | The crate with `task`, `last_good`, `watch`, `debounce`, `jobs` and `input_queue` on threads | No child processes, no async | `m2-publish-ready` |
| `m6-tasks-process` | `process` and the `tokio` forms, proved with real children on three platforms, the umbrella's `tasks` | Completes the crate | `m6-tasks-core` |
| `m6-dif-watchers` | The git watcher, the review-server poller, the take-once slot and the settle debounce | The wording of alerts stays dif's | `m6-tasks-core`, `m4-dif-theme` |
| `m6-huckleberry-tasks` | The version check, the facts and data holders and the input queue | The hosted output still travels as strings until M9.a | `m6-tasks-process`, `m5-huckleberry-data-table` |

### M7: `avandar-tui-pty`

| Slice | Outcome | Boundary | Needs |
| --- | --- | --- | --- |
| `m7-pty-pane` | The crate with `pane`, `env`, `keys`, `paste`, `screen`, `queries`, `shutdown` and `supervise`, proved with real children. A `.cmd` shim starts on the Windows runner. | No drawing, no lab | `m2-publish-ready` |
| `m7-pty-render` | `render`, the `mouse` feature, `pane_lab` through layers 3, 4, 6 and 7, the umbrella's `pty` and its `mouse` glue | Completes the crate | `m7-pty-pane`, `m4-style`, `m3-term-labs` |
| `m7-dif-panes` | dif's agent pane and log pane are the toolkit's, pastes are forwarded, and dif depends on the umbrella | Prompt typing stays until M8 | `m7-pty-render`, `m6-dif-watchers` |

### M8: `avandar-tui-agent`

| Slice | Outcome | Boundary | Needs |
| --- | --- | --- | --- |
| `m8-agent-core` | The crate with `input`, `quote`, `launch`, `adapter`, `adapters`, `resume` and `registry` | Pure parts, no transport | `m2-publish-ready` |
| `m8-agent-control` | `transport`, `controller`, `queue`, the `pty` feature, the stub agent, a `.cmd` agent launched with every argument intact, the umbrella's `agent` | Completes the crate | `m8-agent-core`, `m7-pty-render` |
| `m8-dif-agent` | dif launches, resumes, types and queues through the toolkit | The prompt wording and the comment snapshot stay dif's | `m8-agent-control`, `m7-dif-panes` |

### M9.a: `avandar-tui-document`, viewing and opening

| Slice | Outcome | Boundary | Needs |
| --- | --- | --- | --- |
| `m9a-document-view` | A survey of ratatui viewer and editor crates, recorded with the choice it leads to. Then the crate with `markdown` and `document`. | The survey is the first task and may change the buffer, cursor and settings contracts before any code | `m4-style` |
| `m9a-document-open` | `log`, `target` and `open`, the umbrella's `document` | Read-only. Completes the first release of the crate. | `m9a-document-view` |
| `m9a-dif-documents` | dif's markdown, guide view and opener | dif keeps reading its files itself | `m9a-document-open`, `m8-dif-agent` |
| `m9a-huckleberry-pager` | The pager is `document` without a cursor. Hosted frames, output, notices and summaries travel as ratatui lines. | Old ANSI producers are converted at one boundary | `m9a-document-open`, `m6-huckleberry-tasks` |

### M9.b: `avandar-tui-document`, editing

| Slice | Outcome | Boundary | Needs |
| --- | --- | --- | --- |
| `m9b-document-editing` | Opt-in nano and vim editing, undo, dirty state, save and cancel reported to the app | Nothing waits for it. Saving is the caller's. | `m9a-document-open`, `m10-widget-lab` |

Its plan assumes a small private text buffer. If the survey in
`m9a-document-view` picks an upstream crate, this plan is rewritten before the
slice starts.

### M10: widgets, layout and command

| Slice | Outcome | Boundary | Needs |
| --- | --- | --- | --- |
| `m10-layout` | `layout::{rect, split, tabs, modal, frame, status}` | No keys beyond what tabs and splits name | `m4-style` |
| `m10-command` | `command::{catalog, palette, shortcuts, motion, keys}` and `input::line` | Layers 1 and 2 | `m10-layout` |
| `m10-widget-lab` | Hit-area registration behind `mouse`, `widget_lab` through layers 3 to 7, the umbrella's `mouse` with `widgets` glue | No new widget | `m10-command`, `m3-term-labs`, `m7-pty-render` |
| `m10-dif-commands` | dif's palette, shortcuts, help, vim motions and capture order, with the parity checks in its tests | No layout change | `m10-widget-lab`, `m9a-dif-documents` |
| `m10-dif-layout` | dif's split, tabs, status line and modal rectangles | Tabs become clickable | `m10-dif-commands` |
| `m10-huckleberry-keys` | The key table, chord classifiers and modal precedence | The one-handed key map keeps every binding | `m10-widget-lab`, `m9a-huckleberry-pager` |
| `m10-huckleberry-frame` | The shell frame, drawer, modal rectangles and dashboard tabs | No menu change | `m10-huckleberry-keys` |

`m10-widget-lab` needs `m7-pty-render` only because both add glue to the
umbrella's `mouse` feature, and `m9b-document-editing` reuses its key
fixtures.

### M11: widgets, pick and tree

| Slice | Outcome | Boundary | Needs |
| --- | --- | --- | --- |
| `m11-pick` | `pick::{menu, select, listing, list, filter, quick}` and the `clap` feature | No fuzzy matching | `m10-widget-lab` |
| `m11-fuzzy-tree` | `pick::fuzzy` behind `fuzzy`, `tree` behind `tree`, the walker behind `tree-walk` | No adopter until brain | `m11-pick` |
| `m11-huckleberry-menus` | The menu stack and the menus built from the command definition, with the coverage walk kept as a test | Menus only | `m11-pick`, `m10-huckleberry-frame` |
| `m11-huckleberry-select` | The numbered selection prompt, on screen, hosted and as plain text | The prompt only | `m11-huckleberry-menus` |
| `m11-huckleberry-listing` | The searchable, grouped listing, on screen, hosted and as plain text | The listing only | `m11-huckleberry-select` |

### M12: widgets, input

| Slice | Outcome | Boundary | Needs |
| --- | --- | --- | --- |
| `m12-fields` | `input::{text, compose, confirm, choice, question, dial}` and the time dial behind `jiff` | No form engine | `m11-pick` |
| `m12-form` | `input::form` with open controls and result hold, the hub and gate patterns in the docs, the ninth-crate check | Completes the widgets crate | `m12-fields`, `m11-fuzzy-tree`, `m5-charts-tables` |
| `m12-dif-confirm` | The start-review dialog | Its three answers and their keys stay | `m12-fields`, `m10-dif-layout` |
| `m12-huckleberry-fields` | Text, secret and question prompts, and typed cancel and home outcomes | Error markers stay at the command boundary, for scripts that read exit codes | `m12-fields`, `m11-huckleberry-listing` |
| `m12-huckleberry-dials` | The dial core and the amount dial. Dead loops go, and docs that describe them are corrected. | Hosted and inline forms still turn at once. The time dial, typed time flags and local calendar rules stay. | `m12-huckleberry-fields` |
| `m12-huckleberry-forms` | The form engine and its control adapters | The time step is the app's own control inside the engine | `m12-form`, `m12-huckleberry-dials` |
| `m12-huckleberry-prepared` | Prepared commands, result hold and retry. The ANSI parser is deleted with its last producer. | Ends the app's M12 | `m12-huckleberry-forms` |

### M13: brain

| Slice | Outcome | Boundary | Needs |
| --- | --- | --- | --- |
| `brain-ratatui-030` | ratatui 0.30, crossterm 0.29, `tui-tree-widget` 0.24, `tui-term` 0.3 and `vt100` 0.16, in one change | No toolkit crate, no change a person would see | none |
| `m13-brain-guard` | The guard with its mouse step, the panic hook, drawing on the controlling terminal | Fixes the dead iTerm2 wheel and the missing restore after a crash | `brain-ratatui-030`, `m3-term-labs` |
| `m13-brain-pane` | The pane with its environment, keys, paste, drawing, supervision and shutdown | brain's agent controller keeps its shape around it. Fixes the unbracketed paste. | `m13-brain-guard`, `m7-pty-render` |
| `m13-brain-agent-input` | Input sequences, quoting, launch specs, adapters and resume evidence | Whichever agents the app has at that point keep their saved names and launch rules | `m13-brain-pane`, `m8-agent-control` |
| `m13-brain-agent-control` | The controller, transport and registry | Two-phase launch with its checks stays possible | `m13-brain-agent-input` |
| `m13-brain-style` | Roles, Oklab, wrapping, truncation and width math | Fixes width math | `m13-brain-agent-control`, `m4-style` |
| `m13-brain-layout` | Splits, tabs, modal host, status line and frame helpers | Fixes the help modal's scroll limit | `m13-brain-style`, `m10-widget-lab` |
| `m13-brain-commands` | Catalog, palette, shortcuts, help, motions and key decoding | Fixes footer hints that name the wrong keys | `m13-brain-layout` |
| `m13-brain-pickers` | The fuzzy picker, filter, quick-pick, checklist and variable-height list | The second matcher stays out of the toolkit | `m13-brain-commands`, `m11-fuzzy-tree` |
| `m13-brain-tree` | The file tree and its walker | The tree only | `m13-brain-pickers` |
| `m13-brain-inputs` | Inputs, compose, confirms, choice dialog and the wizard as a form | Input dialogs only | `m13-brain-tree`, `m12-form` |
| `m13-brain-documents` | Log viewer, log tail, links, openers and clipboard | Fixes the log modal's stuck `k` | `m13-brain-inputs`, `m9a-document-open` |
| `m13-brain-background` | The debouncer, job lanes and process worker | A lane whose worker died restarts by checking what was done, never by repeating it | `m13-brain-documents`, `m6-tasks-process` |
| `m13-brain-closeout` | brain on one published version, leftovers deleted, architecture guards on the new boundaries, every listed bug covered | Needs a release with every API it uses | `m13-brain-background`, `m2-first-release` |

### Closing

| Slice | Outcome | Boundary | Needs |
| --- | --- | --- | --- |
| `roadmap-closeout` | The integrated acceptance criteria are checked and recorded, the milestones are closed, this spec and the architecture spec move to `docs/archive/` | Documentation only, in this repository | `m13-brain-closeout`, `dif-published-crates`, `huckleberry-published-crates`, `m9b-document-editing` |

### Tentative waves

Slices in one wave have no order between them. The plan index and its
machine-readable manifest in `docs/plans/` are the current
version of this table, and this one only shows the shape.

| Wave | Slices |
| --- | --- |
| 1 | `m2-publish-ready`, `brain-ratatui-030` |
| 2 | `m2-first-release`, `m3-term-guard`, `m4-style`, `m6-tasks-core`, `m7-pty-pane`, `m8-agent-core` |
| 3 | `m3-term-input`, `m5-charts-series`, `m6-tasks-process`, `m9a-document-view`, `m10-layout` |
| 4 | `m3-term-labs`, `m5-charts-tables`, `m9a-document-open`, `m10-command` |
| 5 | `m7-pty-render`, `m3-dif-term`, `m3-huckleberry-term`, `m13-brain-guard` |
| 6 | `m8-agent-control`, `m10-widget-lab`, `m4-dif-theme`, `m4-huckleberry-width`, `m13-brain-pane` |
| 7 | `m11-pick`, `m9b-document-editing`, `m6-dif-watchers`, `m4-huckleberry-theme`, `m13-brain-agent-input` |
| 8 | `m11-fuzzy-tree`, `m12-fields`, `m7-dif-panes`, `m5-huckleberry-text-charts`, `m13-brain-agent-control` |
| 9 | `m12-form`, `m8-dif-agent`, `m5-huckleberry-plots`, `m13-brain-style` |
| 10 and later | One slice per app at a time, in the order of the tables above, then `roadmap-closeout` |

## Steps that need a person

Everything not in this table is done without one.

| Step | Slice | What waits for it |
| --- | --- | --- |
| Authorize publishing, create the registry credential, store it as a repository secret, set `RELEASES_ENABLED` | `m2-first-release` | The first release and the slices that switch an app to it |
| Review and merge each release pull request, after the release checklist | `m2-first-release` and later releases | The same |
| Judge how the light, dark and unknown palettes read | `m4-dif-theme` (in its pull request), `m4-huckleberry-background` (before its push), and the release that first carries `style` | Those two landings and that release |
| Judge how scrolling feels in panes and lists | Any release that changes it | That release |
| Approve each dif pull request | Every dif slice | That merge. Later dif slices build on the open branch. |
| Check the signed-in brain app once after a launch change | `m13-brain-pane`, `m13-brain-agent-input`, `m13-brain-agent-control` | Nothing |

## Decisions

### Made by the user

| ID and scope | Question and options | Recommended and why | User chose | Rejected | Followed recommendation? | Rationale and impact |
| --- | --- | --- | --- | --- | --- | --- |
| Scope | Which milestones, and a stop point | Every remaining milestone | Every remaining milestone in order, plus brain's move to ratatui 0.30, with no stop point | A shorter scope | Yes | This spec covers M2 to M13 and one added prerequisite. |
| A1, delivery | How changes land | Direct landing except where the repository requires review | Pull requests in `AvandarLabs/avandar` only | Pull requests everywhere | Yes | Other repositories land by fast-forward onto `main`. |
| A3, pushing | Whether slices may push | Yes, or Windows cannot be tested | Pushing `main` and branches in the other three repositories | Local work only | Yes | CI on a pushed branch is part of every toolkit slice. |

### Made for the user, not by them

These were settled on the user's behalf during planning. The user has not
confirmed them one by one and may reverse any of them.

| ID and scope | Question and options | Recommended and why | Chosen for the user | Rejected alternatives | Followed recommendation? | Rationale and impact |
| --- | --- | --- | --- | --- | --- | --- |
| PX1, slices | About 60 slices, one per milestone and repository (33), or all crates before any adoption | About 60: each can be reviewed alone | About 60. Large crates split by module family, first callers move early, one slice at a time in each app. | 33 large ones; adoption at the end | Yes | API mistakes surface while they are cheap. The count is an estimate. |
| PX2, parallel work | Registration rows are not a dependency, or they are | Not a dependency, or the toolkit is one long chain | Not a dependency when the rows are disjoint. Shared feature keys, glue, code and tests get an explicit order. | One serial chain | Yes, narrowed | The second to land regenerates the lockfile and reruns everything. |
| PX3, pins | A commit, a release, or a tag per milestone | One commit for all toolkit crates | One full SHA already on `main`, lockfile committed. The umbrella, except in dif until M7. One switch to a published version at the end. | Waiting for releases; extra tags | Yes, narrowed | Adoption does not wait for publishing. |
| PX4, releases | Set up but off, publish on every push, or by hand | Set up but off | Off until enabled with a credential. Then only a verified merge of the release pull request on a green commit publishes. 0.1.1 is a candidate. | Publishing on push; no automation | Yes, narrowed | The version is rechecked against the release diff. |
| PX5, rows as lines | Return lines, widgets only, or emit ANSI | Return lines: one app prints most of these parts | Lines at a requested width, natural width for piped output, and a test that the widget draws the same cells | Widgets only; ANSI from the toolkit | Yes, narrowed | The app keeps ANSI, streams and cursor movement. |
| PX6, hosted output | Lines from M9.a on, or keep ANSI | Lines, converted at one boundary | Lines, with the queue generic over its frame. Notices, output, summaries and temporary dial steps are part of the move. The parser goes in M12. | ANSI in the channel for good | Yes, extended | The round trip through ANSI ends. |
| PX7, huckleberry-cli's colors | Detect the background, or pin dark | Detect: terminals do report it | Detect. All eleven app roles get four mappings. `NO_COLOR` covers the whole interface. Selection, bars and averages keep a cue besides color. | Pinned dark | Yes, extended | Replaces that app's dark-only rule, tests and docs. |
| PX8, old dial loops | Correct the docs and delete, or restore | Delete what nothing reaches | Delete after tracing callers and exported names. Hosted and inline forms keep turning at once. | Restoring the animation | Yes, narrowed | `input::dial` has no animation. |
| PX9, M7's scope | Four additions, or leave them in the apps | Add them: neither app can move without them | Added: bounded query replies, two environment modes with the cleared one as default, prefixes, staged and retryable shutdown that keeps an ended leader until its group is empty | Two copies of the hardest code | Yes, extended | Windows cleanup must be equivalent, and each is tested with real children. |
| PX10, versions | `nix` 0.28 and `process-wrap` 11, or `process-wrap` 10 | The current one, whose floor matches | `vt100` 0.16, `walkdir` 2, `nix` 0.28, `process-wrap` 11.1 | `process-wrap` 10 | Yes | Their types stay private, and the Rust floor is checked with every feature. |
| PX11, editing | A small private buffer, `ratatui-textarea`, or `edtui` | Plan on our own, survey first | Our own is only a planning assumption. The survey decides before the contracts are final. | Choosing now | Yes, narrowed | The plan for M9.b may be rewritten. Source text is never altered. |
| PX12, brain's agents | Work with what is there, or merge or remove agents first | What is there | Four reference adapters. brain adopts the agents it has when the slice starts, through an open registry, and keeps saved names. | Waiting for either pending change | Yes | Neither pending change in brain is a prerequisite. |
| PX13, judgments by eye | On the release checklist, or holding each slice | The checklist | The checklist. A push that publishes is a release, so its judgments come first. | Holding every slice | Yes, narrowed | Shapes `m4-huckleberry-background`. |
| PX14, the design | Approve, or change | Approve | Approved for drafting, with the dependencies between crates, a Rust floor of 1.88 in each app, and the survey and platform proofs marked as pending | | Yes | The written specs need their own approval. |

### Open, with the default the plans use

| ID | Question | Default | If the answer differs |
| --- | --- | --- | --- |
| A2 | Who publishes, when, and with which credential | Nothing is published. Everything else goes ahead. | `m2-first-release` starts, or is dropped along with the switches |
| B8 | Whether huckleberry-cli may publish one release per slice | Yes, as patch versions, with a `feat:` commit only where users see a change | Its slices gather on a branch and land together |
| U1 | Whether drag reporting may be on in brain, which reverses its recorded choice to leave dragging to the terminal | On. The wheel fix needs the full mouse setup. | `m13-brain-guard` keeps the guard without its mouse step, and the wheel bug stays |
| U2 | Who opens the signed-in brain app after a launch change | The user, afterwards. It holds nothing. | The slice does it itself, sending no prompt |

## Pending proofs

Designs that a measurement can still change. Each is the first task of its
slice, so a surprise arrives before the code that depends on it.

| Proof | Slice | If it fails |
| --- | --- | --- |
| A `.cmd` shim keeps every argument when it is started inside a pseudo-console | `m7-pty-pane` | The pty crate returns `Unsupported` for such arguments, and the agent spec says which |
| A Windows child's request for bracketed paste reaches the pane | `m7-pty-pane` | Text is typed there instead of pasted |
| The end of the Windows console's output means no attached process is left | `m7-pty-pane` | The child is terminated as well, and what may survive is documented |
| Ending a job on the Windows runner ends a grandchild | `m6-tasks-process` | The limit is documented |
| A background reply crosses the Windows pseudo-console through crossterm's events. It did not in M0's measurement. | `m3-term-labs` | The unknown palette stays the documented result there |
| Long, multi-line and non-ASCII pastes on Windows arrive as one burst. One short line did in M0. | `m3-term-labs` | Such a paste is documented as arriving key by key |
| Glyphs the charts and documents draw and the probe never measured are one cell wide everywhere | `m4-style` | The spec that draws the glyph names its replacement |
| crossterm's raw mode works while drawing goes to `CONOUT$` | `m3-term-guard` | `screen` reports `Unsupported` for that choice on Windows |
| Which viewer or editor crate fits, if any | `m9a-document-view` | The document spec and M9.b's plan change before code |
| What release-plz does with a crate that was never published while its tag exists | `m2-publish-ready` | The release configuration names the first version itself |
| The clean build cost of `style` for a charts-only app | `m12-form` | `style` becomes its own crate, re-exported at the same path |
