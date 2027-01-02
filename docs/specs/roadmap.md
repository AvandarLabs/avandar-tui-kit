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
  published before a person authorizes it. Everything above is finished and
  checked without a release. Once there is one, every app moves to one
  published version as its last change.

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
| huckleberry-cli publishes a release on every push to `main` | A push there is a release. Until the maintainer decides how often it may release, its slices land on one pushed branch, `feat/toolkit`, and its `main` does not move. |
| brain's milestone gate includes live session checks | They run after each brain slice, in that repository's own harness. |
| Publishing is not authorized | The first release, the switches to it and the closeout wait for that. No other slice does. |

## Architecture

The crate map, dependency graph, module lists, feature lists and platform
table in [`architecture.md`](architecture.md) stand. Six amendments come from
planning, and the architecture spec carries them:

1. **Text rows are available as lines.** A part whose layout is rows of text
   returns those rows as ratatui `Line`s, and its widget draws exactly the
   same rows. See [Rows as lines](#rows-as-lines).
2. **The pty crate also owns** answers to a child's terminal queries, two
   environment modes, allowlist prefixes, and a staged shutdown that can be
   retried.
3. **Process calls**: `rustix` 1 with `process` on Unix, in the pty and tasks
   crates, with no direct `nix` dependency. On Windows a job object holds a
   child: through `win32job` 2.1 for a pane, whose child `portable-pty` starts,
   and through `process-wrap` 11 in the tasks crate, which starts its own.
4. **A cleanup succeeds only on evidence.** See
   [Process life](#process-life).
5. **Drawn rows are not the text.** Copying goes through a mapping from cells
   to source. See [Style](#style).
6. **Apps pin a commit until a release exists.** See
   [How apps depend on the toolkit](#how-apps-depend-on-the-toolkit).

How the workspace grows:

| Step | What a slice does |
| --- | --- |
| Create a crate | Adds `crates/<name>` with `publish = false` unless the same slice delivers a complete capability, its `[workspace.dependencies]` rows with one-line reasons in `docs/architecture.md`, its row in the crate table, and its own page `docs/<short name>.md`. |
| Extend a crate | Adds modules, with the features they need. Items that exist never change behavior. |
| Complete a first capability | The slice in which a part an app can use on its own passes every check removes `publish = false` and adds the umbrella feature with its pass-through features and glue. `style` alone and read-only documents alone are such parts. |
| Complete a crate | The slice that makes the crate's whole testing row pass runs the full matrix. The crate's spec stays in `docs/specs/`, because it also holds the adoptions that are still to come. |

`publish = false` is what keeps half a capability out of a release that happens
between two slices. The umbrella never depends on such a crate, so the umbrella
can always be packaged. Being publishable is not permission to publish.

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
          pane writer ---> written, not sent or partly sent ---> prompt queue

copy      selected cells ---> source ranges ---> a slice of the original text

stop      term::guard restores in reverse order, on every path
          panes and tasks stop their children and say what they saw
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
  has every API the app uses, runs a locked build and the app's tests, and
  changes nothing else. Leftovers, inventories and architecture checks are done
  before it, so an app is finished in every other way with nothing published.

### Release flow

`m2-publish-ready` left the workflow inactive. After the maintainer
authorizes publishing, `m2-first-release` verifies the [terminal proof](../tmux-color-answers.md#completion-bar)
and closure of ATK-30, ATK-32 and ATK-72 alongside the ATK-69 repair and Windows
results from `m3-term-labs`, even on the early path.
On Windows each guard restores its own initial console input mode even
on a late retry. Prove this with a raw and mouse guard followed by a
mouse-only guard in the same process, also starting with raw input.
Then land one reviewed change for
package licenses (ATK-18), release action revisions (ATK-19) and the
single-parent release rule (ATK-21). CI checks the license text in each
publishable package. Every action in the release workflow names a full
commit and both Rust installs request stable. Only after these checks and
the separate version commit land does the maintainer store the registry
credential and set `RELEASES_ENABLED` to `true`.

1. A push to `main` runs CI. It packages every publishable crate together with
   the workspace crates it depends on
   (`cargo publish --workspace --dry-run` on stable), which works before any of
   them is in the registry. This runs on every push, released or not.
2. With releases enabled and CI successful on that commit, release-plz opens or
   updates one release pull request with the next version and the changelog.
   `release_always` is `false`.
3. A person reviews the version and changelog, approves the workflow runs
   in the merge box, completes the [checklist](../testing.md#releasing)
   and selects **Squash and merge**. After the first release, any manual
   version bump belongs in that pull request.
4. CI must pass on the resulting `main` commit. The decision checks that
   exactly one merged release pull request matches its SHA, repository,
   branch, base and author. The commit must have exactly one parent and
   its version must have no tag. The job packages, publishes and tags that
   same commit, with one GitHub release for the workspace. Keep `main`
   still until CI and Release finish and check for cancelled runs.

The decision in step 4 is one script that takes the facts as arguments and
prints whether to publish. Its tests cover the automation being off, an ordinary
push, failed CI, a different SHA, any parent count other than one, and an
existing tag. A two-parent merge is refused with identical or different
trees. A squash still qualifies when `main` advanced before the merge.
Dry runs show the dependency order for first and later releases.

The first version is set by hand. release-plz takes a crate's last version from
the registry, and it stops with an error when a crate is not there while the
tag of its version exists, as `v0.1.0` does (measured with 0.5.1). So
`m2-first-release` moves the workspace to the first version in an ordinary
commit, which publishes nothing, and then turns releases on. The candidate is
0.1.1, or 0.2.0 if a public API broke since the tag. The release pull request's
own diff decides, and every later version is proposed inside such a pull
request.

A late release delays nothing but the switches. `m2-first-release` comes after
the last toolkit slice in the plan, and if it is authorized sooner it runs
between two waves, after `m6-tasks-reaping` and `m7-pty-render` and while
no other slice has the manifests open. An early authorization cannot waive
ATK-30, ATK-32, ATK-34, ATK-44, ATK-69 or ATK-72.

## Shared interfaces and invariants

These are the signatures more than one crate or app relies on. A slice that
needs to change one raises it first, because plans in other slices name it.

A function shown here or in a crate spec as `pub fn` may be `pub const fn` in the
code, and a type may derive `Eq` beside `PartialEq`, where the workspace's lints
ask for it. No caller notices.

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

    /// `base` as it looks on a selected row, keeping its own text color
    /// unless the app gave `Role::Selected` one.
    pub fn selected_over(&self, base: Style) -> Style;

    /// This theme with one role drawn differently, for an app that keeps a
    /// look of its own. Every theme starts without such changes, so an app has
    /// one function that makes its theme and calls it again on a late answer.
    #[must_use]
    pub fn with_role(self, role: Role, style: Style) -> Self;
}

/// A role of the theme, or a style the app made for a role of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paint { Role(Role), Style(Style) }
impl Paint {
    pub fn to_style(self, theme: &Theme) -> Style;
}
impl From<Role> for Paint;
impl From<Style> for Paint;

// style::width
/// The cells `text` takes, grapheme cluster by grapheme cluster, as ratatui
/// places them.
pub fn cell_width(text: &str) -> usize;
/// `text` with the clusters terminals disagree on rewritten, for drawing only.
/// A joined emoji family becomes its first person. Borrows when there is
/// nothing to rewrite.
pub fn text_to_portable(text: &str) -> Cow<'_, str>;
/// The same for a styled line. Clusters are found over the whole line, so one
/// that is split between two spans is still one.
pub fn line_to_portable(line: &Line<'_>) -> Line<'static>;

/// How wide a part may lay its rows out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidthLimit {
    /// As wide as the content needs, for output that is not a screen. Nothing
    /// is wrapped, cut or rewritten.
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
/// The rows of `wrap_line`, each with where its cells come from.
pub fn wrap_line_to_rows(line: &Line<'_>, width: u16) -> Vec<WrappedRow>;

/// One drawn row and its source. Offsets are bytes into the line's spans
/// joined together.
#[derive(Clone, PartialEq, Eq)]
pub struct WrappedRow { /* private */ }
impl WrappedRow {
    pub fn line(&self) -> &Line<'static>;
    pub fn into_line(self) -> Line<'static>;
    /// The source this row draws. A cluster that draws nothing belongs to the
    /// one before it, or to the first one of the row.
    pub fn source_range(&self) -> Range<usize>;
    /// Where the next row starts. What lies between is whitespace the wrap
    /// dropped.
    pub fn next_start(&self) -> usize;
    /// The whole cluster drawn at `column`. Past the last cell: the empty range
    /// at the end of the row.
    pub fn source_at(&self, column: u16) -> Range<usize>;
    /// The column where the cluster holding `offset` starts.
    pub fn column_of(&self, offset: usize) -> u16;
}

pub fn wrapped_height(lines: &[Line<'_>], width: u16) -> usize;

// style::fit
pub fn truncate_to_width(text: &str, width: usize) -> Cow<'_, str>;
pub fn truncate_line(line: &Line<'_>, width: usize) -> Line<'static>;
pub fn allocate_column_widths(natural_widths: &[u16], available_width: u16) -> Vec<u16>;

// style::glyph
/// The first character of `text` that no terminal measurement covers.
pub fn find_unmeasured_glyph(text: &str) -> Option<char>;
```

- `cell_width(text)` sums cells per grapheme. Advance spans by those
  cells and check positions directly in the buffer, including a red
  U+0644 U+0627 followed by a blue X in the third cell.
- Text that came from the app goes through `text_to_portable` before it is
  measured or drawn on a screen. What the app stores, edits and gets back is
  never rewritten.
- **Drawn rows are not the text.** Wrapping drops whitespace and the portable
  form drops characters, so nothing copies from drawn cells. A copy between two
  cells is one slice of the source, from `source_at` of the first to the end of
  `source_at` of the last, including the whitespace between rows. Each
  drawn grapheme has one contiguous range with UTF-8 character boundaries.
  After a rewrite a boundary may fall inside an original grapheme. Document
  copy widens the combined range once to whole original graphemes. Editing
  uses the original boundaries throughout. The document, compose and
  other parts that wrap selectable text share this mapping.
- A width of 0 gives no rows.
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
- No line is wider than the limit, by `cell_width`. `Cells(0)` gives no lines.
- The toolkit stops at `Line`. Turning lines into ANSI codes, choosing a
  stream, plain output, moving the cursor and clearing rows are the app's.
- `Natural` never wraps, truncates or rewrites: every text an app passes in
  comes out byte for byte. The spaces a part puts between columns follow
  `cell_width`, so they can differ from an app that counted characters.
- An app that uses only the lines tells a part that pages its size, with
  `record_size(&mut self, size: Size)`. The widget calls the same method when it
  draws. A document does it in `lay_out`, together with its layout. None of
  them changes a selection, an answer or a query, at the same size or at another
  one.
- A form and any part whose rows depend on the app's context has
  `refresh(&mut self, context)`, which the app calls before it draws. Drawing
  itself then only reads.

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
// avandar_tui_widgets::input::line, shared by fields, palette and pickers.
// `Debug` shows the length and the cursor, never the text.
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

### Terminal guard

```rust
// avandar_tui_term::guard
/// Writes a step's bytes. A plain function, because it also runs in a panic
/// hook, and one that may run twice.
pub type AppStepFunction = fn(&mut dyn Write) -> io::Result<()>;

impl TerminalSettings {
    /// A step the app brings: taken last, undone first, also after a panic.
    pub const fn with_app_step(self, enter: AppStepFunction, leave: AppStepFunction) -> Self;
}
impl TerminalGuard {
    /// Turns whole pastes on or off while the guard is held. It undoes them.
    pub fn set_paste_enabled(&mut self, is_enabled: bool) -> Result<(), TermError>;
}
```

An app whose panes cannot forward a paste yet starts without the paste step and
turns it on when they can. brain does, between `m13-brain-guard` and
`m13-brain-pane`. Its present mouse setup is an app step until U1 is answered.

### Process life

The pty crate's panes and the tasks crate's processes follow the same rules and
use the same words.

| Known about a child | Means | What may be done |
| --- | --- | --- |
| Alive | It runs | Signal it, wait |
| Ended and still ours | It ended and nobody has collected it, so its id cannot be reused | Signal what is left of its group, then collect it |
| Unknown | The system gave no clear answer. We still own it. | Ask again. Never report it as ended. |
| Lost | Something else collected it | Never signal its id again. Report it. |

- **Attached** means: for a process of the tasks crate, in the child's process
  group on Unix. For a pane, in the child's whole session, because an
  interactive shell gives every command a group of its own. On Windows, in the
  container that holds the child, in both crates. What left on its own is not
  attached.
- Signaling, asking who is left and the final collection never overlap: they
  share one lock, or one thread does all three. So no signal can follow the
  collection.
- **Success needs evidence** that the child and every attached descendant are
  gone. A survivor (`StillRunning` in a pane), an unclear answer
  (`CleanupUncertain`) and a spent budget are errors. They keep ownership, and
  the call can be made again. The tasks crate reports all of them as
  `CleanupIncomplete` and says which it was.
- The answer to a signal is not evidence. Linux reports success as long as the
  ended child is uncollected, and macOS says "not permitted" both when nobody is
  left and when a survivor belongs to another user. The system's list of
  processes is asked instead.
- A drop returns within its bound and claims nothing. A background reaper takes
  over what is left and follows the same rules.
- **ATK-34, Unix tasks only.** After `m6-tasks-process`, the
  `m6-tasks-reaping` slice implements the
  [abandonment rules](avandar-tui-tasks.md#process-life).
  Only after explicit abandonment and exhaustion of the cleanup budget may
  the keeper collect once and exit without proving the group empty. It must
  have issued a group `SIGKILL` while ownership was confirmed and verified
  that the direct child ended and is still owned. Only success or macOS
  `EPERM` counts for this exception. A skipped call, an unknown result or
  any other error does not qualify. A signal that reached a live member on
  macOS requires an independent recheck. A later refusal or unavailable
  list cannot clear that evidence. Neither signal outcome establishes that
  the group is empty. The only remaining uncertainty must be an unavailable
  or restricted process list. Keep `CleanupIncomplete` with `Unknown`.
  Never report success. Never query or signal a released id. A live
  owner, a known survivor or conflicting evidence preserves retries.
  Lost ownership still stops all signaling.
  Windows jobs and panes keep their existing rules.
- On Windows the evidence is an empty job that held the child before it ran
  anything. A closed pseudo-console alone proves nothing.
- A process that an app detaches on purpose goes through another call. It is
  never counted, signaled or waited for.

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
    /// Something else collected the child. How it ended is not known.
    Lost,
}

/// Names one tracked sequence of writes within its pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WriteId(/* private */);

#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteOutcome {
    /// The pseudo-terminal took every byte. Not that the child read them.
    Written,
    /// Not one byte left.
    NotSent,
    /// Some bytes left. Never send it again without asking.
    PartlySent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WriteResult { pub id: WriteId, pub outcome: WriteOutcome }

impl Pane {
    /// Queues a sequence whose result nobody waits for.
    pub fn write(&mut self, writes: &[PaneWrite]) -> Result<(), PtyError>;
    /// Queues a sequence and names it.
    pub fn write_tracked(&mut self, writes: &[PaneWrite]) -> Result<WriteId, PtyError>;
    /// The results since the last call, in the order the sequences were queued,
    /// also those of an earlier child.
    pub fn take_write_results(&mut self) -> Vec<WriteResult>;
    /// Ends the pane as a drop does and returns what became of its writes.
    /// Says nothing about processes: `shutdown` does.
    pub fn close(self) -> Vec<WriteResult>;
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

/// The agent crate's own form of a pane's write results, for any transport.
/// Never used twice within one transport.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SendId(/* private */);
impl SendId {
    pub const fn new(number: u64) -> Self;
}

#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendOutcome { Written, NotSent, PartlySent }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SendResult { pub id: SendId, pub outcome: SendOutcome }

pub trait AgentTransport: Send {
    /// Queues a sequence and names it.
    fn send(&mut self, input: InputSequence) -> Result<SendId, AgentError>;
    /// Queues a sequence that nobody waits for, such as a key.
    fn forward(&mut self, input: InputSequence) -> Result<(), AgentError>;
    /// The results since the last call, also those of an earlier agent.
    fn take_send_results(&mut self) -> Vec<SendResult>;
    // Its other methods are in the crate spec.
}

pub struct LaunchSpec {
    /// Whether the command carries a first prompt.
    pub has_first_prompt: bool,
    // Its other fields are in the crate spec.
}
```

- **Queued, written and processed are three facts.** The toolkit reports the
  first two and never claims the third.
- Every tracked sequence gets exactly one result, also when the child dies
  while a write waits for its settle time and when the pane is shut down. A
  dropped pane has nobody left to tell, so an app that wants its last results
  calls `close`. `WriteId` counts on across the children of one pane.
- The prompt queue holds the items of a prompt back while its result is
  pending, marks them sent on `Written`, puts them back on `NotSent`, and hands
  `PartlySent` to the app without sending again. It promises no exactly-once
  receipt.
- A launch says whether it carried a first prompt, from the launch spec to the
  pane, for a direct start and for one through a shell. Nothing reads the
  command text to find out.
- Text waits a bounded time for a child to ask for bracketed paste, and then
  goes out in the plain form.
- Writes reach the child in order, each after its settle time, and two
  sequences never interleave.
- Submitting is its own write, 400 ms after the text it submits unless an
  adapter says otherwise.
- Text for a child is one bracketed paste, when the child asked for bracketed
  paste, with control characters removed. A paste can never end itself early.
- `vt100` types stay out of every public signature except
  `ratatui-mouse`'s `vt100` feature.
- Typed and pasted text, prompts, a child's arguments and environment, resume
  facts and the text of a refusal never appear in `Debug` output, `Display` or
  errors. Counts, lengths, ids and names may. Every such type has a test that
  formats it with a marker inside and looks for the marker. A dependency that
  writes such text to the `log` crate by itself (`portable-pty` does, on Windows)
  is named in the crate's docs with the target an app turns off, and the
  adopting slice turns it off.
- No default launch skips an agent's permission prompts.
- Only a panic on the thread that owns the terminal gives it back. A worker's
  panic that a task turns into a value leaves the screen alone.

### Dependencies between crates

| Shared version | Held at | Because |
| --- | --- | --- |
| `vt100` | 0.16 | `ratatui-mouse` has its types in its API |
| `jiff`, `clap` | 1, 4 | An app shares their types with the feature that needs them |
| `ratatui` | 0.30, no default features | Only `ratatui-mouse` moves to `ratatui-core` |
| `rustix` | 1, with `process`, on Unix | The labs use it already. The pty and tasks crates see an exit with it before the child is collected, and signal groups with it. |

`nix` is no direct dependency of any crate. `portable-pty` brings 0.28.

These types stay private: `portable-pty`, `rustix`, `process-wrap`, `win32job`,
`nucleo-matcher`, `tui-tree-widget`, `walkdir`, `pulldown-cmark` and `open`.

Each crate depends on what this table and its own spec name and nothing else.
The graph between the crates:

| Crate | Needs always | Needs with a feature |
| --- | --- | --- |
| `ratatui-mouse` | `ratatui-core`, `crossterm`, `unicode-segmentation` | `vt100`: the emulator, whose screen type is public there and nowhere else |
| `avandar-tui-term` | `ratatui`, `crossterm` | `mouse`: `ratatui-mouse` |
| `avandar-tui-widgets` | `ratatui`, `crossterm`, `unicode-segmentation` | `mouse`: `ratatui-mouse`. `fuzzy`, `tree`, `tree-walk`, `clap`, `jiff`: one library each. |
| `avandar-tui-charts` | `ratatui`, `avandar-tui-widgets` with no features | |
| `avandar-tui-document` | `ratatui`, `crossterm`, `unicode-segmentation`, `open`, `avandar-tui-widgets` with no features | `markdown`: `pulldown-cmark`. `mouse`: `ratatui-mouse`. |
| `avandar-tui-tasks` | the standard library | `process`: `rustix` on Unix, `process-wrap` on Windows. `tokio`: `tokio`. |
| `avandar-tui-pty` | `ratatui`, `crossterm`, `unicode-segmentation`, `portable-pty`, `vt100`, `rustix` on Unix, `win32job` on Windows, `avandar-tui-widgets` with no features | `mouse`: `ratatui-mouse` with `vt100` |
| `avandar-tui-agent` | the standard library | `pty`: `avandar-tui-pty`. `resume-evidence`: `serde_json`. `uuid`: `uuid`. |

## Error cases

Every crate spec lists its own errors. These cross crates or repositories:

| Case | What happens |
| --- | --- |
| A terminal step fails partway through startup | The guard undoes the steps that worked, in reverse, and returns the first error with what it could not undo |
| Restoring fails | Every remaining step still runs. `restore()` reports the failures, and a drop ignores them. |
| No answer to the background query | The unknown palette. A late answer is swallowed and reported as a color. |
| A kitty flag push on Windows | Skipped, and listed as skipped in the guard's report |
| A child dies while a write is waiting | Every queued sequence gets a result: not sent, or partly sent. The pane reports it as a value, never a panic. |
| Part of a prompt was written and then the pane ended | The app is told. The prompt is not sent again on its own, because the agent may have read it. |
| A child ignores the first shutdown signal | The next stage runs. If an attached descendant is still alive at the end of the budget, shutdown is an error, keeps ownership and can be called again. |
| The system cannot say whether a child ended, or whether a group is empty | Unknown. No caller may treat it as ended, and shutdown does not succeed on it. |
| Something else collected the child | The handle says the child was lost and never signals its id again |
| A handle is dropped before its processes ended | The drop returns within its bound and claims nothing. The reaper keeps trying, with only the Unix task exception in ATK-34. |
| Two producers add to the send-now list while the app takes it | Both batches arrive, whole and once |
| No clipboard route over SSH, or text over 74,000 bytes | Refused with a message before the first byte is written. What is sent is reported as sent and unconfirmed. |
| An agent refuses to resume | Remembered only on proof: the child ended early and its output names the refusal. Otherwise the session is kept. |
| A file an agent owns changed format | No evidence, so the session starts fresh |
| A plan's assumption about earlier code is wrong when the slice starts | The plan is corrected against the landed code before any implementation |
| An adoption needs something the toolkit lacks | A toolkit slice first, then the pin moves |
| A toolkit change breaks an app that pins an older commit | Nothing breaks until that app moves its pin, and its slice deals with it |
| A required behavior fails its proof on a platform | The slice fixes it and proves it again. If it cannot, that one requirement is held and this spec is changed openly first. A written fallback is not a pass. |
| The release commit lacks a successful CI run on its own SHA, a matching merged release pull request or exactly one parent | The job publishes and tags nothing, even if a merge commit has the release branch's tree |
| Some crates have been published and others are outstanding | Rerun the failed job on the same commit for the outstanding crates. Nothing is yanked automatically. |
| The umbrella is on crates.io but the tag or GitHub release is missing | Follow the final Publish check's recovery instructions and verify the tag points to the published commit. |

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
- **Evidence lands with the behavior.** The first slice that reads or writes
  the terminal in a new way proves it in every configuration it applies to,
  before it lands: layers 3 to 7, with the smallest lab that drives it. Layers 5
  and 6 run from the machine that has them, never on its desktop. A slice of
  pure functions needs layers 1 and 2. The table below says which slice proves
  what first, and the slice that completes a crate runs its full matrix again.
- **An assertion follows what was measured.** A lab expects the answer
  [`../terminals.md`](../terminals.md) records for that configuration (no color
  reply through the Windows console, for one), not one answer everywhere.
- **Each driver discovers its labs.** Since `m3-lab-files`, the xterm.js
  descriptor provides the build arguments for all drivers. Orca and iTerm2
  use their own scenario files. CI runs the xterm.js registry seven times.
- **An adoption runs the app's whole suite**, with the commands that app's own
  docs give, and its own terminal checks where it has them.
- **No flaky test.** A failure is explained and fixed. Nothing is retried
  until it passes, and nothing sleeps for a fixed time.

Which slice first proves each behavior in the terminal:

| Behavior | First proved in | Lab |
| --- | --- | --- |
| Every mode is set and given back after a clean exit, an error, a panic and a partial start | `m3-term-guard` | `term_lab` |
| Pastes, drained input, the background color and the clipboard | `m3-term-input` | `term_lab` |
| Glyphs, the portable forms and the first person of a family are as wide as claimed | `m4-style` | `capability_probe` |
| A child gets keys, pastes and resizes, answers its queries, and is gone after a successful shutdown. A `.cmd` child keeps every argument. | `m7-pty-pane` | `pane_lab` |
| A pane is drawn, selected, copied and scrolled, and gets mouse events | `m7-pty-render` | `pane_lab` |
| Chords, Option glyphs and Alt keys decode to the same motions | `m10-keys` | `widget_lab` |
| A prompt is one paste, then a separate submit. A `.cmd` agent keeps every argument. | `m8-agent-control` | `pane_lab` with a stub agent |
| Clicks and the wheel reach the right widget | `m10-widget-lab` | `widget_lab` |
| The keys editing adds | `m9b-document-editing` | its own fixtures |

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
   and the packaging check passes for all of them together, with nothing
   published.
2. An app that turns on only `charts` compiles no terminal emulator,
   pseudo-terminal library, markdown parser, async runtime or command-line
   parser, as `cargo tree` shows. An app with `mouse` alone compiles no
   terminal emulator. With defaults off, `charts` and `document` each
   expose the widget theme needed to draw through the umbrella. Verify
   both independently. The document test needs no markdown parser.
3. Every feature compiles alone and all compile together, on three platforms,
   at Rust 1.88.
4. `mouse_lab`, `term_lab`, `pane_lab`, `widget_lab` and `document_lab` pass in
   xterm.js on three platforms, in stock and full tmux, in Orca, and in iTerm2
   alone and in tmux. Check each driver's supported scenarios. Orca runs
   mouse and pane directly, with their tmux checks in xterm.js and iTerm2.
5. No lab leaves a terminal mode set after a clean exit, an error or a panic.
   Every cleanup of a pane, a task or an agent that reports success has left
   neither the child nor an attached descendant alive, each checked by itself,
   on three platforms. A survivor, an unclear answer and a spent budget are
   reported as errors and can be retried while owned. After a drop the reaper
   continues, except that ATK-34 permits collection of the ended child without
   claiming cleanup of its group. Processes an app detached on purpose are not counted.
6. dif, huckleberry-cli and brain each build from one toolkit commit. No local
   copy of a replaced module is left, which the last engineering slice of each
   app checks file by file against the adoption tables in the milestones and
   that app's inventory page: `m12-dif-confirm`, `m4-huckleberry-background` and
   `m13-brain-cleanup`. brain's architecture guards pass on its new boundaries.
7. The brain bugs listed under M13 are each covered by a test that failed
   before its slice. The mouse wheel is on that list only if the maintainer
   lets brain see drags.
8. The same key, paste or wheel movement gives the same outcome in each app as
   before its adoption, except for the changes listed under
   [Behavior that changes on purpose](#behavior-that-changes-on-purpose).
9. After authorization, one release holds every API the three apps use, and a
   locked build of each app from crates.io passes its tests. Every package
   includes the workspace license. The release tag resolves to the squash
   commit that passed CI and supplied the published packages.

`roadmap-acceptance` checks items 1 to 8, which need no release. Item 9 waits
for the maintainer, and `roadmap-closeout` checks it.

### Behavior that changes on purpose

Each of these has a test that names the difference. Nothing else changes for a
person using an app.

| App | Change | Milestone |
| --- | --- | --- |
| dif | When a thread in the background panics, the screen is drawn again and the status line names the thread. Today the message stays across the screen. | M3 |
| dif | Colors follow the terminal's background and `NO_COLOR`. The first frame waits up to 200 ms for the terminal's answer, a late one still counts, and with color off nothing is asked. | M4 |
| dif | The diff guide and the test plan measure wrapped text and table columns in cells, so borders stay straight beside wide characters | M4 |
| dif | Leaving no longer waits without a limit: at most two seconds for each of its two watchers, then, with the terminal given back, two seconds of shutdown stages for each of its two panes. These are the configured waits, and ending a program adds a little to them. | M6, M7 |
| dif | Copying over a detected SSH session uses only OSC 52, which reaches the machine in front of the person, and says it cannot confirm the copy. With no such route, or over 74,000 bytes, it refuses with a message and sends nothing. | M3 |
| dif | A multi-line paste reaches the agent as one paste, and closing dif ends programs that ignored a hang-up. Ctrl+R and Ctrl+N end the old program under the same waits, never start the new one beside it, and report a cleanup that failed. | M7 |
| dif | Function keys, modified arrows, Insert, the Ctrl combinations the encoder knows beyond letters, and arrows in application cursor mode reach the agent. dif's own shortcuts come first, as today. | M7 |
| dif | A paste goes into the filter of an open palette, without control characters, or to a focused agent that runs. Over the log, the guide or a dialog it does nothing, where today its letters act as keys. | M7 |
| dif | A session that cannot start is reported in the log view | M7 |
| dif, brain | A pane draws no cursor block of its own. The terminal's cursor is in the focused pane while its program runs, shows its cursor and has it in view, and nowhere else. | M7, M13 |
| dif | A prompt is submitted by a separate key press 400 ms after its text, instead of 200 ms. Its words arrive as one paste, which an agent may show folded, and no other prompt lands inside it. Until the agent asks for pastes, and five seconds after the launch at most, prompts wait. Then they are typed. | M8 |
| dif | When the agent ends inside a prompt, comments it got nothing of stay held. How many it may have in part is said in the status line and the log, with the agent's name, and when dif quits, once more after the terminal is given back. Today all count as sent. | M8 |
| dif | After Ctrl+N started another session, comments the old one may have in part count as waiting. Only a new "Send all" sends them, from a page that shows the count with them, never one that was asked for before. | M8 |
| dif | When Ctrl+N could not confirm that the old session ended, it may be pressed again: it asks for the end once more, then starts one new session. A session that ended by itself stays ended, as today. | M8 |
| dif | A saved Claude Code session without a turn starts fresh, and so does a saved Codex id without its session file | M8 |
| dif | `file.rs:12:5` opens line 12 in an editor that takes a line. The opener itself works on every platform the toolkit supports. dif's own list of supported systems does not grow. | M9.a |
| dif | Markdown: quotes get a bar, blank lines in code blocks stay, wide tables share the width, a copied paragraph is one line, and moving up or down keeps the column | M9.a |
| dif | A copied table keeps tabs between present cells, including an empty first cell, and a line per selected record. Cut values copy whole. A stacked label adds nothing. The header copies once only when the source range includes it (PX99). Copied code keeps its own indentation and blank lines, without the indent the view adds. The cursor passes over borders, and a border alone copies nothing. | M9.a |
| dif | A word or an address wider than the pane goes on in the next row, and `o` opens the whole of it from any of its rows. Today it stays on one row and the view scrolls sideways. Code still does. | M9.a |
| dif | Markdown: a nested list starts on its own row and is indented evenly, punctuation stays with its word where it fits, no empty row is added at the end, an image's text is muted, inline code shows its backticks when color is off, and a table with no room for one cell per column becomes `Header: value` rows | M9.a |
| dif | A triple click in a document selects the whole paragraph, not one drawn row. A table row, a list item and a line of code each stay one unit. An empty guide has no cursor. | M9.a |
| dif | The palette filters by words, not by substring, and Enter with no row left keeps it open | M10 |
| dif | The palette has a blank row in place of its rule, muted numbers, keys at the right edge and a band over the highlighted row. Its filter has a cursor, Ctrl+W deletes a word and Ctrl+U everything before the cursor. A line break in a pasted text becomes a space there and runs nothing. | M10 |
| dif | The help window fits its text within the screen, wraps descriptions and scrolls to its last entry. Today it cuts them, and a low screen hides the end. | M10 |
| dif | Left, Right, `0`, `^`, Home, `$`, End and jumps with a count, such as `12G` and `3gg`, work in the guide and in the test plan. `^` goes to the start of the row, like `0`. | M10 |
| dif | `gj` moves nothing. A letter with Ctrl is no document key, except Ctrl+D and Ctrl+U. Ctrl+Alt+P reaches the focused pane, where it opens the palette today. | M10 |
| dif | Keys are written `Ctrl+R`, not `^R`, in the palette, the help, the status line, the pane titles, the hint beside the review's address and the text of an ended session. The status line and the titles leave out a shortcut that does not fit whole. | M10 |
| dif | In a pane too narrow for its three tabs, the strip moves so that the active one is whole, with an ellipsis at each cut end. A name wider than the strip shows from its start. | M10 |
| dif | The start-review dialog has its question in the prompt's color, its focused button in brackets and in the color of a selected row, and ends right below its keys. On a low screen the focused button's row stays and the text gives way. Capital H and L no longer move, and an answer's letter with Alt answers nothing. | M12 |
| huckleberry-cli | In full-screen views and questions, colors follow the terminal's background, and `NO_COLOR` covers both. The first one waits up to 200 ms for the answer, and a late one repaints what is live once. On a dark terminal a selected row stays bold bright white and a warning bold bright yellow. | M4 |
| huckleberry-cli | What a command only prints never asks the terminal, because that could take keys typed for the shell. It uses colors that read on any background, so on a dark terminal its bright white and bright yellow go. | M4 |
| huckleberry-cli | An empty `NO_COLOR` counts as none, and any other value turns color off. Printed lines are then plain, as today, and panels and full-screen views show their cues with bold, dim, reverse and underline. | M4 |
| huckleberry-cli | Columns are padded by cells, also in a pipe. Only the spaces between them change, where a text is wide or joined. Every text in them keeps its bytes. | M4 |
| huckleberry-cli | In panels, text over several lines, menu rows and descriptions wrap at spaces. A label with one line ends in an ellipsis where it is shortened. | M4 |
| huckleberry-cli | A group or subgroup heading of the summary table that the window cuts ends in an ellipsis. One that fits is whole, and piped output is the same. | M5 |
| huckleberry-cli | In the daily summary on screen, the average dots and their scale number move down one row where rounding put them above the top of an equal bar. Other rows and piped output are unchanged by this correction. | M5 |
| huckleberry-cli | Hours beside dashboard stripes align right, summary notes wrap at spaces, separators take their row's color, and one misaligned plot axis row is fixed. For that, a plot with a maximum of 5,000 is one column narrower, also in a pipe. All other piped output at this adoption stays unchanged. | M5 |
| huckleberry-cli | Widening the table after jumping to the last column keeps the left edge in place. Space to the right can stay empty until the reader moves left. | M5 |
| huckleberry-cli | After plot adoption, ATK-56 can restore missing dashes and ATK-63 can restore slope strokes on dense solid lines. Both can change `summary --curve` in a pipe. Require approval of the specific differences before the first pin that takes either change. | First affected pin after M5 plots |
| huckleberry-cli | A read that crashes says `the read stopped:` and the reason, without the runtime's words around it | M6 |
| huckleberry-cli | The pager's row of keys ends in an ellipsis where it is cut, and a line break inside one detail of an entry stays a line break in the panel | M9.a |
| huckleberry-cli | A held key goes on moving also in a terminal that reports it as a repeat. Every other action still needs a new press. | M10 |
| huckleberry-cli | The dashboard's row of tabs moves so that the open tab is whole, with an ellipsis at each cut end. Names keep their colors, and numbers and lines take the accent. Today the last tab is out of sight at 80 columns, also when it is open. | M10 |
| huckleberry-cli | The arrow of a row that opens a menu stands at the right edge in the label's color. The band of the selected row goes to the edge: shaded on a light background, reversed on an unknown one or without color. A dark terminal keeps its look. | M11 |
| huckleberry-cli | A question's answers have muted numbers, right-aligned from ten on. A long question wraps, and an answer that does not fit whole at the bottom waits. PgUp, PgDn, `g`, `G`, Home, End, Ctrl+N and Ctrl+P move in it. What answers and what leaves stays. | M11 |
| huckleberry-cli | A listing's rows keep their numbers while it is filtered, right-aligned with the headers and notes in line. 1 to 9 highlight the row with that number and never choose. Home and End go to the first and the last match, and half a page is half of the lines on the screen. | M11 |
| huckleberry-cli | When Enter opens nothing in a listing's search, typing ends and the filter stays, with its text, its counts and the reason. The first Esc then clears it, and the second leaves. A paste is text in a live search and nothing outside it. | M11 |
| huckleberry-cli | In a typed answer Ctrl+W deletes a word, Backspace a whole joined character, and a held key repeats. A long question wraps, and a long answer shows its end. Enter, Back and leaving still need a new press. | M12 |
| huckleberry-cli | An amount is one column with its unit beside it. Tab goes from milliliters to quarter ounces, tenths of an ounce and back, BackTab the other way, and Left goes back. An amount stops at both ends. | M12 |
| huckleberry-cli | A time shows the other half of the day muted beside the chosen one. In every dial PgUp and PgDn turn by a leap, and a held arrow goes on turning. | M12 |
| huckleberry-cli | A form outside the shell shows the cursor where letters go. A refusal stays until the form uses a key. A question that cannot be made says why in its place, and Left goes back from it. Left and Esc with Shift or Alt do nothing. | M12 |
| huckleberry-cli | After a command in the shell one muted line names the keys, instead of a question with one answer. A long result opens at its first line and scrolls. A failed read is tried again with `r`. A write or an export never is. | M12 |
| huckleberry-cli | Leaving a view that a sign-in or a setup question came before says nothing. Today the status line says `Cancelled.`, although nothing was. | M12 |
| brain | Text an agent prints as faint is drawn faint, and the drawn cursor block follows its live cell instead of staying on rows of the history. Both come with the new versions of the libraries. | Its own upgrade |
| brain | A crash restores the terminal before its message prints | M13 |
| brain | A paste reaches the agent as one bracketed paste | M13 |
| brain | Where tmux is known to drop a copy, brain sends nothing, says that tmux blocked it and names `set-clipboard on` as a way to allow it. Any other copy through OSC 52 is reported as sent and not confirmed. | M13 |
| brain | A pane whose child's state the system cannot tell stays open, where it closes today | M13 |
| brain | A lone carriage return in a prompt is a line break, where it is dropped today. A prompt with nothing left but white space is refused, and nothing is sent. | M13 |
| brain | Three things are errors before an agent starts: a session id that begins with `-`, a new Claude Code id that is no UUID, and a first prompt for pi that begins with `@`, which pi reads as a file | M13 |
| brain | When a value in a custom command looks like one of brain's own flags, brain no longer says that the agent's tool servers or skills are strictly limited. The command and its arguments stay. | M13 |
| brain | A saved Claude Code conversation with a line that cannot be read can still be resumed, if another line holds a turn | M13 |
| brain | A prompt sent right after a start waits until the agent takes text, five seconds at most. Without bracketed paste it is then typed, with Ctrl+J for a line break. A new conversation asked for in that time is refused with a message. | M13 |
| brain | A prompt that did not reach the agent whole is reported in the status line, without its text, and is not sent again | M13 |
| brain | When a failed start may have left a program running, its files and its lock stay until a cleanup works. Today they are removed at once. | M13 |
| brain | In the full screen, colors that a shared role covers follow the terminal's background. The first frame waits up to 200 ms for the answer, and a late one still counts. On a dark terminal shared decoration has one gold, the lighter. Priority, due and status colors stay brain's own. | M13 |
| brain | A `NO_COLOR` that is not empty takes the color from every view of the full screen, priority, due and status included. Words and emphasis stay. | M13 |
| brain | An error starts with `error:` in the error color, and its message has the color of plain text. Today all of it is bold red. A running sync and a warning have no extra bold, and a long status message ends in an ellipsis. | M13 |
| brain | The row of session tabs has muted numbers and moves so that the active tab is whole, with an ellipsis at each cut end | M13 |
| brain | In the task list a count works before every movement: `12g` and `12G` go to the twelfth task, and `3` before a page key moves three pages. Today such a count is lost. A single `g` still goes to the first. | M13 |
| brain | A letter with Alt or Ctrl is no longer the bare letter. Today Alt+Q quits brain and Ctrl+G goes to the first task. Every documented chord stays, and a character typed with AltGr is text. | M13 |
| brain | The help has one row for each key and scrolls to its last. The footer has `Alt+S all shortcuts` at its right end, the palette names Ctrl+Backspace for removing a task, and the line below it no longer says `# jump`, because digits filter there. | M13 |
| brain | The footer of the task list no longer names `d`, `u`, `g` and `G`, which still work and are in the help. Footers and log windows write a chord as Ctrl+O, where one has `C-k` and another `^O` today. | M13 |
| brain | The query of the directory search has a cursor. Home, End, Left and Right move in it, Ctrl+Home and Ctrl+End go to the first and the last result, and Ctrl+U deletes up to the cursor, where today it clears everything. The query shows once, and found letters are bold in the accent. | M13 |
| brain | PgUp and PgDn move by the lines on the screen in the search, the tree and the task list. Today it is ten rows in the first two, and a computed number of tasks in the third. | M13 |
| brain | The short lists of links, assignees, sessions and log files look like the palette, and `j`, `k`, `g`, `G`, Home, End and the page keys move in them too. What a digit does stays, and no other letter answers or closes. | M13 |
| brain | In those lists an address beside a link's name is no longer dimmed, and there is no bar beside the highlighted row and no rule under the question. A single log file is a highlighted row, as several are. | M13 |
| brain | The task filter has a cursor. Ctrl+U deletes up to it and no longer leaves an empty filter. Esc and Backspace do, as today. | M13 |
| brain | The checklist at the first start has no frames, and its line for a new item is at the top. Ctrl+C closes that line first, where today it types a `c`. | M13 |
| brain | In the tree the mark of the selected row is one column narrower and a long name ends in an ellipsis. After a delete the nearest row is selected, and after `../` the directory just left. Today none is. | M13 |
| brain | In the tree Right and `l` on an open directory go to its first entry, where they do nothing today. `H` at the top level goes to the first entry and Home to `../`, where both go to `../` today. Alt+U and Alt+D move by half of the rows on the screen, today by ten. | M13 |
| brain | In the tree the highlighted name is bold only where its kind is, and `../` is muted, where it is fainter today. The `.` for hidden files does nothing together with Alt or Ctrl. | M13 |
| brain | Ctrl+E and `.` in the tree bring the search up to date too, and its query stays. Hidden files stay out of the search. Without a query it lists each directory's names in order, where today it has the order of the disk. | M13 |
| brain | A directory that cannot be read no longer empties the search and the tree. Everything else is listed, and the log names each path with its reason. | M13 |
| brain | Ctrl+Enter on a file shows it selected in Finder, where today its directory opens. A directory opens itself, as today. | M13 |
| brain | A failed copy says why. On a local Linux terminal with `TERM=dumb` and no display it is refused, where brain sends OSC 52 today. The `--verbose` log has the tool's exit code and no longer its words. | M13 |
| brain | In a task's notes `git+https://` is no link, and a backtick after an address is not part of it | M13 |
| brain | A yes or no question has its text on the left and its focused button in brackets, and the focus goes around at both ends. When the rows of the deletion dialog change, the first safe one is highlighted. | M13 |
| brain | A long choice in the deletion dialog ends in an ellipsis where the window is narrow, and the preview above it, which wraps and scrolls, says all of what it does. A page key moves it by five rows at most and never past rows that were not shown. | M13 |
| brain | Text dialogs have their label above, their help below and a cursor. Ctrl+U deletes from the start of the line to the cursor, where today it clears everything. Ctrl+D does nothing there, as today. | M13 |
| brain | The columns of `brain contacts --pretty`, `brain project list` and `brain config list` line up beside wide letters | M13 |
| brain | The wheel scrolls the panel under the pointer. Today no terminal reports the mouse to brain, because it resets two of the three tracking modes, and that turns off all of them. In return a plain drag no longer selects text in the terminal. Only if the maintainer agrees (U1). | M13 |
| All three | A joined emoji is drawn as its first person or character, and other sequences the terminals disagree on in a plainer form. What is stored, edited and copied keeps them whole, also across a soft wrap. Piped output is not rewritten. | M4 on |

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
  umbrella's manifest and `lib.rs`, the README's crate table and the tables of
  `docs/architecture.md`, and each only adds its own rows. The independent
  guide edits below also have distinct owners. Edits to the same behavior
  or section require an order.
- **Shared content has an order.** The "Needs" columns order work on the
  same content. For independent guide edits preserve each separate section
  when integrating.

  | Shared content | Edited by, in this order |
  | --- | --- |
  | `.github/workflows/ci.yml` and `docs/testing.md` | `m2-publish-ready`, `m3-lab-files`, `m3-term-labs`, `m8-agent-control`. The release checklist also changes in `m2-first-release`. |
  | Palette judgment in `docs/testing.md` | `m4-style-corrections` owns just this row. The lab slices keep it intact. |
  | `docs/widgets.md` and the widgets section of `docs/architecture.md` | `m4-style-corrections` updates selection and portable text. `m10-layout` adds its chapter and the family list. `m3-term-labs` moves the probe link. None edits another's paragraphs. |
  | Tasks guide and architecture | `m6-tasks-reaping` updates only the process lifetime paragraphs after `m6-tasks-process`. |
  | The harness scripts under `rig/` | `m3-lab-files` moved tests to `rig/checks`. `m4-style` extends width normalization. Guard and input verify reliable probe responses before `m3-term-labs` moves the probe. |
  | `docs/terminals.md` | `m3-lab-files` (shim citation), `m4-style`, `m3-term-guard`, `m3-term-input`, `m3-term-labs`, `m7-pty-pane`, `m7-pty-render`, `m10-keys`, `m8-agent-control`, `m10-widget-lab`, `m12-form`, `m9b-document-editing` |
  | The probe and its expected answers | `m4-style` records the measurements. Guard and input preserve those answers, as does `m3-term-labs` when it moves the probe. |
  | The widgets crate's manifest and root module | `m4-style`, `m10-layout`, `m10-keys`, `m10-command`, `m10-widget-lab`, `m11-pick`, `m11-fuzzy-tree`, `m12-fields`, `m12-form` |
  | `widget_lab` | `m10-keys`, `m10-widget-lab`, `m12-form`. M9.b has its own lab, `document_lab`. |
  | `pane_lab` | `m7-pty-pane`, `m7-pty-render`, `m8-agent-control` |
  | Glue rows of the umbrella's `mouse` feature | `m3-term-labs`, `m7-pty-render`, `m10-widget-lab` |
  | The umbrella's `full` feature | `m12-form` adds it once and checks that it lists every feature. `m9b-document-editing` adds no feature. |
  | `docs/decisions.md` | `m2-publish-ready`, `m9a-document-view`, `m12-form`, `m9b-document-editing`, `m2-first-release`, `roadmap-closeout` |
  | Versions in the root manifest | `m2-first-release` only: the first version in a commit of its own, the later ones inside a release pull request |

- **Everything else is its own file.** A crate's prose is in
  `docs/<short name>.md`, its umbrella test in its own file, and its lab in its
  own descriptor. `docs/milestones.md` changes when a milestone ends, in
  `roadmap-acceptance` and `roadmap-closeout`.
- **Each slice passes alone** on the base it started from.
- **The second one to land** integrates the latest reviewed base, keeps both
  sets of rows, regenerates the lockfile without unrelated upgrades, reads
  its diff and runs every check again on the result.
- **A slice that waits for a person gives up its place.** If the answer has not
  come when the slice is next in its repository, the ones after it go ahead from
  the same base.
- **In huckleberry-cli, landing means landing on `feat/toolkit`**, one pushed
  branch, until the maintainer has decided how often its `main` may publish.
- **Plans** are in `docs/plans/`, one per slice, with an index. The
  change that finishes a toolkit slice deletes its plan. The plan of a slice
  in an app is deleted here by a docs change once the slice has landed there.
  The index is not edited for it: a slice whose plan is gone has landed.

### M2: ready to publish

| Slice | Outcome | Boundary | Needs |
| --- | --- | --- | --- |
| `m2-publish-ready` | `ratatui-mouse` builds on `ratatui-core`. Both crates have metadata, READMEs and docs.rs settings. CI packages every publishable crate together and checks the features of every crate under `crates/`. release-plz is configured and inactive, the release rule has its tests, and the release checklist lists every judgment. | No publish, no version bump, no tag | none |

The release itself is under [Releases](#releases), after the engineering.

### M3: `avandar-tui-term`

| Slice | Outcome | Boundary | Needs |
| --- | --- | --- | --- |
| `m3-lab-files` | The xterm harness, the tmux runs, the iTerm2 driver and CI find labs from descriptor files. `mouse_lab` and `capability_probe` are the first two, and every scenario they had still runs. | No new lab, no new scenario | `m2-publish-ready` |
| `m3-term-guard` | The crate exists with `error`, `environment`, `screen`, `keyboard`, `guard` and `panic`, steps the app brings, and the guard's mouse step. A minimal `term_lab` proves setup and restore in layers 3 to 7. | The guard reads no input and sends no color query. The existing probe checks color. The crate stays outside the umbrella. | `m3-lab-files`, `m4-style` |
| `m3-term-input` | `input`, `colors` and `clipboard`, with their `term_lab` scenarios in layers 3 to 7 | Not in the umbrella yet | `m3-term-guard` |
| `m3-term-labs` | `capability_probe` lives in the crate and `rig/probe` is gone. The full matrix passes in all thirteen configurations. The umbrella has `term` and its `mouse` glue, and its test compares the two crates' idea of a dark background. | Completes the crate | `m3-term-input` |
| `m3-dif-term` | dif's setup, teardown, panic hook and clipboard are the toolkit's | Bracketed paste stays off until M7 | `m3-term-labs` |
| `m3-huckleberry-term` | The session owner, the inline prompts' raw mode, key-or-paste waits and the panic hook are the toolkit's. The declared Rust version is 1.88. | No drawing change | `m3-term-labs` |

`m3-term-guard` needs `m4-style` because both record measurements in
`docs/terminals.md`. ATK-25 and ATK-33 landed with the guard.
ATK-38 landed with `m6-tasks-process`. Preserve the runner's slow-reader
and concurrent-child regressions. The input rig prerequisite landed at
`5f0eda3` with ATK-68 and diagnostics. It completes no slice. On a fresh
branch verify the guard, gate, both negative launch tests and runners.
Proceed with Tasks 1 through 13a. Isolate iTerm2 preferences before
Task 13 (ATK-74). In Task 13a trace
the plain and full tmux drags (ATK-32), land the strict drag check and repair
every demonstrated cause, then require 20 consecutive complete VM passes in
each mode. ATK-32 stays open. Trace the iTerm2 batch background miss before the series.

After the rig repairs, before Task 14, input landing or any labs work,
meet the [completion bar](../tmux-color-answers.md#completion-bar).
Compare the original probe against unchanged baselines on one clean
commit. Five groups of four independently gated full tmux Orca sessions
need a bounded common release and simultaneous live probes. Run 20 serial
full tmux VM probes with both clipboard fences for each form. These may
double as the full tmux drag series if every check passes. Check all 40
background answers and each run's own start, report, status and exit.
Before labs verify the landed input and the proof's ancestry and inspect
the intervening diff. Repeat affected proof if its assumptions changed.

The input owner continues ATK-30 and ATK-72. Carry both through the
roadmap if still open after input. Clean comparisons alone cannot close
them. Any recurrence stops the affected work immediately. Require both
diagnoses, failing then passing regressions, landed repairs and fresh
evidence for the repairs before the earlier of roadmap acceptance and
any first release. Stop there for a new decision if either is unexplained.
ATK-32 has the same deadline: explain each recorded drag failure, repair each
distinct cause behind a regression and repeat the 20 plain and 20 full tmux
runs on the repaired revision before closing it.

`m3-term-labs` restores each
Windows guard's own console input mode (ATK-69) before it removes
`publish = false`. The [terminal spec](avandar-tui-term.md#preconditions-for-the-probe-move)
defines the required evidence. A recurrence during width measurement
must be recorded and investigated before accepting that run.

### M4: widgets, style

| Slice | Outcome | Boundary | Needs |
| --- | --- | --- | --- |
| `m4-style` | `avandar-tui-widgets` with the whole `style` family, the mapping from cells to source, the isolation test, and the umbrella's `widgets`. Every glyph the later crates draw, and the first person of a family, is measured in all thirteen configurations. | No other module family. `style` alone is a complete capability. | `m3-lab-files` |
| `m4-style-corrections` | A visible selection band on dark backgrounds (ATK-35) and a single source range per drawn cluster with linear processing (ATK-37) | Same public API. Must land before document viewing, either initial style adoption or the picker. | `m4-style` |
| `m4-dif-theme` | dif draws through roles, asks for the background and honors `NO_COLOR` | Color and width only | `m4-style`, `m3-dif-term`, `m4-style-corrections` |
| `m4-huckleberry-width` | Column fitting, wrapping, truncation and every character count use `style` | No color change | `m4-style`, `m3-huckleberry-term`, `m4-style-corrections` |
| `m4-huckleberry-theme` | The eleven generic roles come from the toolkit, with this app's own selected and warning styles in the dark palette. Its eleven own roles have a value in all four palettes. `NO_COLOR` covers the full-screen interface. | A dark terminal looks the same. Detection stays off. | `m4-huckleberry-width` |
| `m4-huckleberry-background` | Views and questions ask for the background, output that is only printed never does, a late answer rebuilds the theme with the app's own styles kept, and the docs drop the rule that assumes a dark terminal. Ends the app's engineering: leftovers and its inventory are checked. | A person judges the palettes before any push that publishes this | `m12-huckleberry-prepared` |

`m4-huckleberry-background` is last in its app on purpose, so that nothing in
the app waits for that judgment whichever way the question of its releases is
answered.

### M5: `avandar-tui-charts`

| Slice | Outcome | Boundary | Needs |
| --- | --- | --- | --- |
| `m5-charts-series` | The crate with `format`, `bar`, `sparkline`, `stripes` and `columns` | No plot, no tables. Not in the umbrella yet. | `m4-style` |
| `m5-charts-tables` | Apply the chart spec’s average row rule (ATK-42), then `plot` and `table`, the dashboard and version recipes, the umbrella's `charts` | Completes the crate | `m5-charts-series` |
| `m5-huckleberry-text-charts` | Format helpers, trends, stripes and the receipt table | Pin the ATK-42 fix and verify the dashboard markers and legend against the measured glyphs. Piped output stays byte for byte the same. | `m5-charts-tables`, `m4-huckleberry-theme` |
| `m5-huckleberry-plots` | The daily columns, the comparison line plot and the curve smoothing under it | Requires the ATK-42 correction in the pinned toolkit. Verify dots and scale together. The metric catalog stays. | `m5-huckleberry-text-charts`, `m5-charts-tables` |
| `m5-huckleberry-data-table` | The browsable table with grouped headers | Keep the pin, the metric catalog and the column window on resize. | `m5-huckleberry-plots` |

Land ATK-56 and ATK-63 only after `m5-huckleberry-plots`, preferably
together. The first scheduled pin update is `m6-huckleberry-tasks`.
Compare each repair separately from the adopting feature. Keep the same
check at the first later update if a repair lands later. Decide ATK-70
after the plots adoption. ATK-57 precedes browsed free-text row labels,
which these day summaries do not use.

### M6: `avandar-tui-tasks`

| Slice | Outcome | Boundary | Needs |
| --- | --- | --- | --- |
| `m6-tasks-core` | The crate with `task`, `last_good`, `watch` and its slots, `debounce`, `jobs` and `input_queue` on threads | No child processes, no async. Not in the umbrella yet. | `m2-publish-ready` |
| `m6-tasks-process` | `process` and the `tokio` forms, proved with real children and grandchildren on three platforms, the umbrella's `tasks` | Includes the test for previously cancelled work (ATK-29). ATK-34 follows separately. | `m6-tasks-core` |
| `m6-tasks-reaping` | Prove the Linux lister first and bound retained keepers (ATK-34). Check abandoned async runs (ATK-39) and verify the corrected stream flag comment (ATK-40). | Only abandoned runs meeting the Unix exception. Required before the brain background slice and any first release. | `m6-tasks-process` |
| `m6-dif-watchers` | The git watcher, the review-server poller, the take-once slot and the settle debounce | The wording of alerts stays dif's | `m6-tasks-process`, `m4-dif-theme` |
| `m6-huckleberry-tasks` | The version check, the facts and data holders and the input queue | The hosted output still travels as strings until M9.a | `m6-tasks-process`, `m5-huckleberry-data-table` |

### M7: `avandar-tui-pty`

| Slice | Outcome | Boundary | Needs |
| --- | --- | --- | --- |
| `m7-pty-encoding` | The crate with `error`, `env`, `keys`, `paste`, `screen`, `queries`, `supervise` and the program lookup. Check replacement cells and resizes on both grids. | Pure tests without a child. Not in the umbrella yet. | `m4-style` |
| `m7-pty-pane` | Check error formatting before Task 3 (ATK-50), then the Windows proofs, `pane` and `shutdown` with their threads. Prove input, resize retries, cursor history, queries, tracked writes and cleanup in layers 3 to 7 with `pane_lab`. | Only what the lab needs is drawn. Not in the umbrella yet. | `m7-pty-encoding`, `m3-term-labs` |
| `m7-pty-render` | Preserve wraps and distinguish hard breaks before `PaneSurface` (ATK-45, ATK-47). Add `render`, `mouse`, the remaining `pane_lab` scenarios and full matrix, then line drawing and repeat (ATK-44) before enabling `pty` and its `mouse` glue. | Completes the crate before any first release | `m7-pty-pane` |
| `m7-dif-panes` | dif's agent pane and log pane are the toolkit's, bracketed paste is on and pastes are forwarded, and dif depends on the umbrella | Prompt typing stays until M8 | `m7-pty-render`, `m6-dif-watchers` |

### M8: `avandar-tui-agent`

| Slice | Outcome | Boundary | Needs |
| --- | --- | --- | --- |
| `m8-agent-core` | The crate with `input`, `quote`, `launch`, `adapter`, `adapters`, `resume` and `registry` | Pure parts on the standard library, no transport. Not in the umbrella yet. | `m7-pty-render` |
| `m8-agent-control` | `transport`, `controller`, `queue`, the `pty` feature, the stub agent in `pane_lab`, a `.cmd` agent launched with every argument intact, the umbrella's `agent` | Completes the crate | `m8-agent-core`, `m10-keys` |
| `m8-dif-agent` | dif launches, resumes, types and queues through the toolkit | The prompt wording and the comment snapshot stay dif's | `m8-agent-control`, `m7-dif-panes` |

`m8-agent-control` needs `m10-keys` only because both record measurements in
`docs/terminals.md`.

### M9.a: `avandar-tui-document`, viewing and opening

| Slice | Outcome | Boundary | Needs |
| --- | --- | --- | --- |
| `m9a-document-view` | A survey of ratatui viewer and editor crates, recorded with the choice it leads to. Then the crate with `markdown` and `document`, copying from the source. | The [survey](avandar-tui-document.md#survey-result) came first and took no crate, so the buffer, view and cursor are the crate's own. Not in the umbrella yet. | `m4-style`, `m4-style-corrections` |
| `m9a-document-open` | `log`, `target` and `open`, plus ATK-77 and ATK-82 (PX99) in Task 4 | Verify whole records and header selection before Task 8 makes the crate publishable and adds `document` with `widgets` for the theme | `m9a-document-view` |
| `m9a-dif-documents` | dif's markdown, guide view and opener, and copying from them | dif keeps reading its files itself. Require ATK-86, ATK-87 and ATK-88 on the toolkit pin before starting. Check ATK-77 and PX99 with drags and triple clicks. | `m9a-document-open`, `m10-widget-lab`, `m8-dif-agent` |
| `m9a-huckleberry-pager` | The pager is `document` without a cursor. Hosted frames, output, notices and summaries travel as ratatui lines. | Old ANSI producers are converted at one boundary | `m9a-document-open`, `m6-huckleberry-tasks` |

`m9a-dif-documents` needs `m10-widget-lab` because that slice turns on selection
in documents through the umbrella. It delays nothing: dif reaches this slice
no sooner.

### M9.b: `avandar-tui-document`, editing

| Slice | Outcome | Boundary | Needs |
| --- | --- | --- | --- |
| `m9b-document-editing` | Opt-in nano and vim editing, undo, dirty state, save and cancel reported to the app, with key fixtures of its own in layers 3 to 7 | Nothing in M10 to M13 waits for it. Saving is the caller's. | `m9a-document-open`, `m12-form` |

The [survey](avandar-tui-document.md#survey-result) in `m9a-document-view`
found no upstream crate that fits. The private buffer uses the viewer's
line splitter. `m9b-document-editing` follows `m12-form` for the shared
terminal documentation and the widget lab helpers used by the editor lab.
It checks the existing `full` feature without changing it.

### M10: widgets, layout and command

| Slice | Outcome | Boundary | Needs |
| --- | --- | --- | --- |
| `m10-layout` | `layout::{rect, split, tabs, modal, frame, status}` | No keys beyond what tabs and splits name | `m4-style` |
| `m10-keys` | `command::{motion, vim, keys}` and `input::line`, and a minimal `widget_lab` that proves chords, Option glyphs and Alt keys in layers 3 to 7 | No palette, no shortcuts table | `m10-layout`, `m7-pty-render` |
| `m10-command` | `command::{catalog, palette, shortcuts}` with the help modal | Layers 1 and 2: its keys are already proved | `m10-keys` |
| `m10-widget-lab` | Hit-area registration behind `mouse`, clicks and wheel through `widget_lab` and the full matrix, the umbrella's `mouse` glue for `widgets` and for `document` | No new widget | `m10-command`, `m8-agent-control`, `m9a-document-open` |
| `m10-dif-commands` | dif's palette, shortcuts, help, vim motions and capture order, with the parity checks in its tests | The split and the tab strip stay as they are until `m10-dif-layout` | `m9a-dif-documents` |
| `m10-dif-layout` | dif's split, tabs, status line and modal rectangles | A click still changes the tab, also after the strip moved | `m10-dif-commands` |
| `m10-huckleberry-keys` | The key table, chord classifiers and modal precedence | The one-handed key map keeps every binding | `m10-widget-lab`, `m9a-huckleberry-pager` |
| `m10-huckleberry-frame` | The shell frame, drawer, modal rectangles and dashboard tabs | No menu change | `m10-huckleberry-keys` |

`m10-keys` needs `m7-pty-render`, and `m10-widget-lab` needs
`m8-agent-control` and `m9a-document-open`, for the terminal docs and the
umbrella's `mouse` glue they share.

### M11: widgets, pick and tree

| Slice | Outcome | Boundary | Needs |
| --- | --- | --- | --- |
| `m11-pick` | `pick::{menu, select, listing, list, filter, quick}` and the `clap` feature | No fuzzy matching | `m10-widget-lab`, `m4-style-corrections` |
| `m11-fuzzy-tree` | `pick::fuzzy` behind `fuzzy`, `tree` behind `tree`, the walker behind `tree-walk` | No adopter until brain | `m11-pick` |
| `m11-huckleberry-menus` | The menu stack and the menus built from the command definition, with the coverage walk kept as a test | Menus only | `m11-pick`, `m10-huckleberry-frame` |
| `m11-huckleberry-select` | The numbered selection prompt, on screen, hosted and as plain text | The prompt only | `m11-huckleberry-menus` |
| `m11-huckleberry-listing` | The searchable, grouped listing, on screen, hosted and as plain text | The listing only | `m11-huckleberry-select` |

### M12: widgets, input

| Slice | Outcome | Boundary | Needs |
| --- | --- | --- | --- |
| `m12-fields` | `input::{text, compose, confirm, choice, question, dial}` and the time dial behind `jiff` | No form engine | `m11-fuzzy-tree` |
| `m12-form` | `input::form` with open controls and result hold, the hub and gate patterns in the docs, the ninth-crate check, the umbrella's `full`, and the crate's full matrix in layers 1 to 7 | Completes the widgets crate | `m12-fields`, `m5-charts-tables`, `m6-tasks-process`, `m9a-document-open` |
| `m12-dif-confirm` | The start-review dialog. Ends dif's engineering: leftovers and its inventory are checked. | Its three answers and their keys stay | `m12-fields`, `m10-dif-layout` |
| `m12-huckleberry-fields` | Text, secret and question prompts, and typed cancel and home outcomes | Error markers stay at the command boundary, for scripts that read exit codes | `m12-fields`, `m11-huckleberry-listing` |
| `m12-huckleberry-dials` | The dial core and the amount dial. Dead loops go, and docs that describe them are corrected. | Hosted and inline forms still turn at once. The time dial, typed time flags and local calendar rules stay. | `m12-huckleberry-fields` |
| `m12-huckleberry-forms` | The form engine and its control adapters | The time step is the app's own control inside the engine | `m12-form`, `m12-huckleberry-dials` |
| `m12-huckleberry-prepared` | Prepared commands, result hold and retry. The ANSI parser is deleted with its last producer. | Ends the app's M12 | `m12-huckleberry-forms` |

### M13: brain

| Slice | Outcome | Boundary | Needs |
| --- | --- | --- | --- |
| `brain-ratatui-030` | ratatui 0.30, crossterm 0.29, `tui-tree-widget` 0.24, `tui-term` 0.3 and `vt100` 0.16, in one change. Both manifests, `Cargo.toml` and `crates/brain-sync/Cargo.toml`, declare Rust 1.88. | No toolkit crate. The new versions draw an agent's faint text faint and keep the drawn cursor off rows of the history. A person sees nothing else change. | none |
| `m13-brain-guard` | The guard, the panic hook, drawing on the controlling terminal. brain's present mouse setup, which leaves drags to the terminal, is a guard step of its own. | Fixes the missing restore after a crash. Bracketed paste stays off. | `brain-ratatui-030`, `m7-pty-render` |
| `m13-brain-pane` | The pane with its environment, keys, paste, drawing, supervision and shutdown. The guard's bracketed paste step is turned on. | Keep the existing controller and preserve replacement cells and reply snapshots through a resize. Check an immediate exit with observation delayed (BR-63) and the two-by-two minimum (BR-64). | `m13-brain-guard` |
| `m13-brain-agent-input` | Input sequences, quoting, launch specs, adapters and resume evidence | Each active frontend keeps its stored key and launch rules. The three entries in `AgentKind::ALL` determine the set. Retired names stay retired. | `m13-brain-pane`, `m8-agent-control` |
| `m13-brain-agent-control` | The controller, transport and registry | Two-phase launch with its checks stays possible | `m13-brain-agent-input` |
| `m13-brain-style` | Roles, Oklab, wrapping, truncation and width math | Fixes width math | `m13-brain-agent-control` |
| `m13-brain-layout` | Splits, tabs, modal host, status line and frame helpers | Fixes the help modal's scroll limit | `m13-brain-style`, `m10-widget-lab` |
| `m13-brain-commands` | Catalog, palette, shortcuts, help, motions and key decoding | Fixes footer hints that name the wrong keys | `m13-brain-layout` |
| `m13-brain-pickers` | The fuzzy picker, filter, quick-pick, checklist and variable-height list | The second matcher stays out of the toolkit | `m13-brain-commands`, `m11-fuzzy-tree` |
| `m13-brain-tree` | The file tree and its walker | The tree only | `m13-brain-pickers` |
| `m13-brain-inputs` | Inputs, compose, confirms, choice dialog and the wizard as a form | Input dialogs only | `m13-brain-tree`, `m12-form` |
| `m13-brain-documents` | Log viewer, log tail, links, openers and clipboard | Verify ATK-85 before strict log export. Fixes the log modal's stuck `k`. The clipboard keeps preferring tmux's own route inside tmux, as brain does today. | `m13-brain-inputs`, `m9a-document-open` |
| `m13-brain-background` | The debouncer, job lanes and process worker | A lane whose worker died restarts by checking what was done, never by repeating it | `m13-brain-documents`, `m6-tasks-process`, `m6-tasks-reaping` |
| `m13-brain-cleanup` | Leftovers deleted, architecture guards on the new boundaries, the inventory checked, and a test for every listed bug that is fixed. Ends brain's engineering. | No release needed | `m13-brain-background` |
| `m13-brain-mouse` | The toolkit's full mouse step replaces brain's own, so brain sees drags and the wheel works in every terminal | Starts only after the maintainer agrees to reverse the recorded choice. Dropped if they decline. | `m13-brain-cleanup` |

### Releases

| Slice | Outcome | Boundary | Needs |
| --- | --- | --- | --- |
| `roadmap-acceptance` | Verify closure of ATK-30, ATK-32 and ATK-72 first. Acceptance items 1 to 8 are checked and recorded, the milestones say what is done, and the seven crate specs move to `docs/archive/`, with every link to them | No release needed | `m9b-document-editing`, `m12-dif-confirm`, `m4-huckleberry-background`, `m13-brain-cleanup` |
| `m2-first-release` | Verify ATK-30, ATK-32, ATK-72 and the ATK-69 Windows proof first. Then ATK-18, ATK-19 and ATK-21 land together before the version commit. The workspace is published and documented. | Requires authorization to start. The maintainer supplies the credential and enables publishing after both changes land. Even an early release requires ATK-30, ATK-32, ATK-34, ATK-44, ATK-69 and ATK-72 and runs between waves. | `roadmap-acceptance`, `m6-tasks-reaping`, `m7-pty-render` |
| `dif-published-crates` | dif builds from one published version | The dependency switch, a locked build and the app's tests, nothing else | `m2-first-release`, `m12-dif-confirm` |
| `huckleberry-published-crates` | huckleberry-cli builds from one published version | The same | `m2-first-release`, `m4-huckleberry-background` |
| `brain-published-crates` | brain builds from one published version | The same. If `m13-brain-mouse` has started, this waits for it and builds on it. | `m2-first-release`, `m13-brain-cleanup` |
| `roadmap-closeout` | Acceptance item 9 is checked and recorded, and this spec and the architecture spec move to `docs/archive/` | Documentation only, in this repository. The maintainer decides that the work is closed. Moving the files is the technical part. | `dif-published-crates`, `huckleberry-published-crates`, `brain-published-crates` |

Each switch needs a release that holds every API the app uses. If the first
release was early, that is a later one.

brain's switch needs `m13-brain-cleanup` and not `m13-brain-mouse`, because the
mouse slice may never run: it waits for U1 and holds only itself.

### Tentative waves

Slices in one wave have no order between them. The plan index and its
machine-readable manifest in `docs/plans/` are the current
version of this table, and this one only shows the shape.

| Wave | Slices |
| --- | --- |
| 1 | `m2-publish-ready`, `brain-ratatui-030` |
| 2 | `m3-lab-files`, `m6-tasks-core` |
| 3 | `m4-style`, `m6-tasks-process` |
| 4 | `m3-term-guard`, `m4-style-corrections`, `m5-charts-series`, `m6-tasks-reaping`, `m7-pty-encoding`, `m10-layout` |
| 5 | `m3-term-input`, `m5-charts-tables`, `m9a-document-view` |
| 6 | `m3-term-labs`, `m9a-document-open` |
| 7 | `m3-dif-term`, `m3-huckleberry-term`, `m7-pty-pane` |
| 8 | `m4-dif-theme`, `m4-huckleberry-width`, `m7-pty-render` |
| 9 | `m4-huckleberry-theme`, `m6-dif-watchers`, `m8-agent-core`, `m10-keys`, `m13-brain-guard` |
| 10 | `m5-huckleberry-text-charts`, `m7-dif-panes`, `m8-agent-control`, `m10-command`, `m13-brain-pane` |
| 11 | `m5-huckleberry-plots`, `m8-dif-agent`, `m10-widget-lab`, `m13-brain-agent-input` |
| 12 | `m5-huckleberry-data-table`, `m9a-dif-documents`, `m11-pick`, `m13-brain-agent-control` |
| 13 | `m6-huckleberry-tasks`, `m10-dif-commands`, `m11-fuzzy-tree`, `m13-brain-style` |
| 14 | `m9a-huckleberry-pager`, `m10-dif-layout`, `m12-fields`, `m13-brain-layout` |
| 15 | `m10-huckleberry-keys`, `m12-form`, `m12-dif-confirm`, `m13-brain-commands` |
| 16 | `m9b-document-editing`, `m10-huckleberry-frame`, `m13-brain-pickers` |
| 17 | `m11-huckleberry-menus`, `m13-brain-tree` |
| 18 | `m11-huckleberry-select`, `m13-brain-inputs` |
| 19 | `m11-huckleberry-listing`, `m13-brain-documents` |
| 20 | `m12-huckleberry-fields`, `m13-brain-background` |
| 21 | `m12-huckleberry-dials`, `m13-brain-cleanup` |
| 22 | `m12-huckleberry-forms`, `m13-brain-mouse` |
| 23 | `m12-huckleberry-prepared` |
| 24 | `m4-huckleberry-background` |
| 25 | `roadmap-acceptance` |
| 26 | `m2-first-release` |
| 27 | `dif-published-crates`, `huckleberry-published-crates`, `brain-published-crates` |
| 28 | `roadmap-closeout` |

## Steps that need a person

Everything not in this table is done without one. Until a person answers, the
plans go ahead on the default named under [Open](#open-with-the-default-the-plans-use),
and nothing in the last column is done.

| Step | Slice | What waits for it |
| --- | --- | --- |
| Decide to publish, create the registry credential and store it as a repository secret, set `RELEASES_ENABLED` | `m2-first-release` | The first release, the three switches and the closeout |
| Do the release checklist, review and merge each release pull request | `m2-first-release` and every later release | That release |
| Judge how the light, dark and unknown palettes read | The first release that carries `style`, and the first push to huckleberry-cli's `main` that carries `m4-huckleberry-background` | That release and that push, and no landing. dif's palettes can be looked at in the pull request of `m4-dif-theme`, which does not wait for a verdict on them. |
| Judge how scrolling feels in panes and lists | Any release that changes it | That release |
| Approve each dif pull request | Every dif slice | That merge. Later dif slices build on the open branch. |
| Decide how often huckleberry-cli may publish | None. Its slices land on `feat/toolkit`. | Every push to its `main` |
| Agree that brain may see drags, against its recorded choice | `m13-brain-mouse` | That slice only |
| Open the signed-in brain app once after a launch change | `m13-brain-pane`, `m13-brain-agent-input`, `m13-brain-agent-control` | Nothing. No slice opens a signed-in session itself. |
| Check two slash commands in a signed-in agent session, if wanted | `m8-dif-agent` | Nothing |
| Decide that the roadmap is closed | `roadmap-closeout` | Calling it closed |

## Decisions

### Made by the user

| ID and scope | Question and options | Recommended and why | User chose | Rejected | Followed recommendation? | Rationale and impact |
| --- | --- | --- | --- | --- | --- | --- |
| Scope | Which milestones | M2 to M13, with brain's own upgrade as a prerequisite | M2 to M8, M9.a, M9.b and M10 to M13, plus brain's move to ratatui 0.30, with no stop point | None recorded | Yes | ATK-15, ATK-17, quickstarter's template and huckleberry-cli's `jiff` 1 move are excluded. |
| A1, delivery | How changes land in `AvandarLabs/avandar`, which requires pull requests | Open pull requests there, and only there | Pull requests for that repository only | Pushing branches for the user to open; deferring dif's adoptions | Yes | Each of those pull requests is merged only after the user approves it. The other repositories take fast-forward merges. |
| A3, pushing | Whether slices may push | Yes, or Windows cannot be tested | Pushing `main` and branches | Local merges only | Yes | CI on a pushed branch is part of every toolkit slice. It does not answer B8: a push that publishes needs its own decision. |

### Made for the user, not by them

These were settled on the user's behalf during planning. The user has not
confirmed them one by one and may reverse any of them. PX24 is the approval the
plans rest on. It was given for the user, not by them.

| ID and scope | Question and options | Recommended and why | Chosen for the user | Rejected alternatives | Followed recommendation? | Rationale and impact |
| --- | --- | --- | --- | --- | --- | --- |
| PX1, slices | About 60 slices, one per milestone and repository (33), or all crates before any adoption | About 60: each can be reviewed alone | About 60. Large crates split by module family, first callers move early, one slice at a time in each app. | 33 large ones; adoption at the end | Yes | API mistakes surface while they are cheap. The count is an estimate. |
| PX2, parallel work | Registration rows are not a dependency, or they are | Not a dependency, or the toolkit is one long chain | Not a dependency when the rows are disjoint. Shared feature keys, glue, code and tests get an explicit order. | One serial chain | Yes, narrowed | The second to land regenerates the lockfile and reruns everything. The order is in [Rules for slices](#rules-for-slices). |
| PX3, pins | A commit, a release, or a tag per milestone | One commit for all toolkit crates | One full SHA already on `main`, lockfile committed. The umbrella, except in dif until M7. One switch to a published version at the end. | Waiting for releases; extra tags | Yes, narrowed | Adoption does not wait for publishing. |
| PX4, releases | Set up but off, publish on every push, or by hand | Set up but off, then on by itself | Off until authorized, enabled and credentialed. Then only the verified merge commit of the release pull request, green in CI, publishes. 0.1.1 is a candidate. | Publishing on push; no automation | In part | The recommendation trusted the tool's own merge check. The version is rechecked against the release diff, and a manual bump is made inside it. |
| PX5, rows as lines | Return lines, widgets only, or emit ANSI | Return lines: one app prints most of these parts | Lines at a requested width, natural width for piped output, and a test that the widget draws the same cells | Widgets only; ANSI from the toolkit | Yes, narrowed | The app keeps ANSI, streams and cursor movement. |
| PX6, hosted output | Lines from M9.a on, or keep ANSI | Lines, converted at one boundary | Lines, with the queue generic over its frame. Notices, output, summaries and temporary dial steps are part of the move. The parser goes in M12. | ANSI in the channel for good | Yes, extended | The round trip through ANSI ends. |
| PX7, huckleberry-cli's colors | Detect the background, or pin dark | Detect: terminals do report it | Detect. All eleven app roles get four mappings. `NO_COLOR` covers the whole interface. Selection, bars and averages keep a cue besides color. | Pinned dark | Yes, extended | Replaces that app's dark-only rule, tests and docs. |
| PX8, old dial loops | Correct the docs and delete, or restore | Delete what nothing reaches | Delete after tracing callers and exported names. Hosted and inline forms keep turning at once. | Restoring the animation | Yes, narrowed | `input::dial` has no animation. |
| PX9, M7's scope | Four additions, or leave them in the apps | Add them: neither app can move without them | Added: bounded query replies, two environment modes with the cleared one as default, prefixes, staged and retryable shutdown that keeps an ended leader until its group is empty | Two copies of the hardest code | Yes, extended | Windows cleanup must be equivalent, and each is tested with real children. |
| PX10, versions | `nix` 0.28 and `process-wrap` 11, or `process-wrap` 10 | The current one, whose floor matches | `vt100` 0.16, `walkdir` 2, `process-wrap` 11.1, and `nix` 0.28. **Amended by PX15**: no direct `nix`. The tasks spec uses `process-wrap` on Windows only, since Unix needs nothing from it. | `process-wrap` 10 | Yes | Their types stay private, except that `ratatui-mouse`'s existing `vt100` feature shows the emulator's screen type. The Rust floor is checked with every feature. |
| PX11, editing | A small private buffer, `ratatui-textarea`, or `edtui` | Plan on our own, survey first | Our own is only a planning assumption. The survey decides before the contracts are final. | Choosing now | Yes, narrowed | The plan for M9.b may be rewritten. Source text is never altered. |
| PX12, brain's agents | Work with what is there, or merge or remove agents first | What is there | Four reference adapters. brain adopts the agents it has when the slice starts, through an open registry, and keeps saved names. | Waiting for either pending change | Yes | Neither pending change in brain is a prerequisite. |
| PX13, judgments by eye | On the release checklist, or holding each slice | The checklist | The checklist. A push that publishes is a release, so its judgments come first. | Holding every slice | Yes, narrowed | No landing waits for a judgment. Any push that publishes does. |
| PX14, the design | Approve, or change | Approve | Approved for drafting, with the [dependencies between crates](#dependencies-between-crates) written out, a Rust floor of 1.88 in each app, and the survey and platform proofs marked as pending | None | Yes | The written specs need their own approval. |
| PX15, Unix process calls | `rustix` alone in the pane, or `nix` beside it | `rustix` alone: `nix` 0.28 has no wait on macOS that leaves the child uncollected | `rustix` 1 with `process` for seeing an exit, asking about a group and signaling it. Transitive copies of `nix` stay. | A direct `nix` dependency | Yes | Amends PX10. The Rust floor, group shutdown, retry and reaping are proved on macOS and Linux. |
| PX16, joined emoji | Draw a family as its first person, or leave it as it is | First person: the same family is 2, 6 or 8 cells | First person, in drawing only. Stored, edited and copied text keeps the whole cluster, across soft wraps and span boundaries. Joiners outside emoji stay, and a pane keeps its cells. | Drawing the family as sent | Yes | Checked in the terminal matrix, with exact copy tests. |
| PX17, visible changes | Adopt the listed changes, or keep each app's old behavior | Adopt | All changes in [Behavior that changes on purpose](#behavior-that-changes-on-purpose), each with a test. Over SSH dif sends only OSC 52 and says it is unconfirmed. | Keeping the old behavior behind settings | Yes, narrowed | No app gains a supported system through it. Drag reporting in brain is not part of it and stays open (U1). |
| PX18, huckleberry-cli's dark styles | Its own selected and warning styles, or the shared ones | Its own, through `Theme::with_role` | Bold bright white selection and bold bright yellow warnings in the dark palette, applied again when a late answer rebuilds the theme | The shared defaults | Yes | Complements PX7. Tested on the widget and the line path, in all four palettes. |
| PX19, unfinished crates | Publishable at the first complete capability, or only when the crate is finished | The first complete capability | `publish = false` and out of the umbrella until then. Feature checks cover every crate, packaging every publishable one with what it depends on. Style alone and read-only documents alone stay usable as features are added. | Publishing partial crates | Yes | Complements PX3 and PX4. Publishing still needs its own authorization. |
| PX20, the written specs | Approve the first version, or change it | Approve | Not approved. Ten required changes, all made in the version PX24 is about. | Approving the first version | No | Dependencies, release boundaries, terminal evidence, process life, prompts and text contracts were corrected. |
| PX21, copying from documents in dif | Copy cells and code as text, or keep the drawn result | As text: it follows from PX16 | Tabs between table cells and a line break between rows, shortened cells whole, code with its own indentation and blank lines. No borders, padding or added indent. A border alone copies nothing, and the cursor passes over borders. | Copying the drawing | Yes, extended | Extends PX16 and PX17. The same source range copies the same text at any width. PX99 qualifies which rows a drag across a stack reaches. Tests cover narrow and partial selections, code and the cursor. |
| PX22, brain's copies inside tmux | Refuse a copy tmux is known to drop, or keep reporting it as copied | Refuse: tmux was measured to drop it | Refuse before the first byte, say that tmux blocked it, name `set-clipboard on`, and change no setting. OSC 52 stays the route inside tmux and over SSH. | Keeping today's message | Yes, extended | Extends PX17. A tmux that did not answer, and a client in control mode, which passes everything on, are not a block. An OSC 52 copy is always reported as sent and not confirmed. |
| PX23, process libraries | `win32job` for panes and `process-wrap` for tasks on Windows only, or another route | Those two: `portable-pty` starts a pane's child itself, and Unix needs neither | `win32job` 2.1 on Windows in the pane, private. `process-wrap` 11.1 on Windows only, for tasks with `process`. `rustix` 1 on Unix in both, and no direct `nix`. | One library for both; `process-wrap` on Unix | Yes | Amends PX10 and PX15. Rust 1.88 is checked. Containment is proved before the child can run, then the end of the child and its descendants and an empty job, with a held stream, a kill, a drop and a retry. A timeout or a closed console alone proves nothing. |
| PX24, the revised specs | Approve this version as the basis for the plans, or send it back | Approve | Approved for the user: this roadmap, the seven crate specs, and the changes to the architecture spec, the decisions and the milestones. | Sending it back | Yes | Follows PX14 and settles what PX20 left. `m6-tasks-process` comes before `m12-form`, so `full` is checked with `tasks`, `process` and `tokio` even if they are late. `m13-brain-mouse` holds only itself. The pending proofs and the editor survey stay with their slices, and every open question below stays the user's. |
| PX25, brain's upgrade | Accept the two things the new library versions draw differently, or suppress them until the pane slice | Accept: both follow what the agent asked for | An agent's faint text is drawn faint, and stays so. The drawn cursor block follows its live cell until `m13-brain-pane` removes it (PX27). When the real cursor is shown stays as it is. | Suppressing them in the upgrade | Yes | Tests cover faint text and its reset, a view partly scrolled back, and a cursor block that leaves the view and comes back. |
| PX26, cut headings in huckleberry-cli's summary table | End a group or subgroup heading that the window cuts in an ellipsis, or cut it plainly as today | The ellipsis: every other cut text of the toolkit has one | The ellipsis, only where the text does not fit. Full headings and the bytes of a piped summary stay. | A plain cut | Yes | Tests cover both heading levels at 32, 60 and 80 columns, headings that fit exactly, and the piped summary. |
| PX27, one cursor | Only the terminal's own cursor in the focused pane, or a setting that also paints a block in every pane | The terminal's own: it shows where typing goes | No block, painted by neither the pane nor an app, in dif and brain. The cursor is shown for a focused pane whose program runs, shows its cursor and has it in view. Child text is never covered. | The setting | Yes | PX25 holds for brain's upgrade, and its block goes with `m13-brain-pane`. Tests cover blank and filled cells, focus, a hidden cursor, an ended child, and scrolling away and back. |
| PX28, more visible changes in dif | Adopt the ten differences the plans found, or keep some of today's behavior | Adopt all ten | All ten, in [Behavior that changes on purpose](#behavior-that-changes-on-purpose), within what was observed: the waits are configured budgets and no promise about the clock, the five seconds count once from the launch and prove nothing about the agent, and only Claude Code's sessions are asked for a turn. | Keeping today's behavior | Yes, with those limits | Extends PX17. Each has a named test, its negative cases too. A warning gives the agent and a number, never a comment's text. |
| PX29, a comment the old session may have in part | After Ctrl+N, offer it for "Send all", or only report it | Offer it | It counts as waiting once the new session started, with a warning. Only a "Send all" asked for after that, in bulk mode, sends it, from the comments that are open then. | Reporting alone; sending it again by itself | Yes, with a new request | Extends PX28. Uncertain comments stay apart from held ones. Tests cover a request from before, the eager mode, a failed replacement, edits and removals, and no second delivery. |
| PX30, spaces in piped columns | Pad by cells in a pipe too, or count characters there | By cells | By cells. Only the spaces a table adds change. Every text keeps its bytes, nothing is cut or wrapped, and JSON and exports stay. | A second way to count for pipes | Yes | Clarifies PX5 and PX16. Later slices compare with the output after `m4-huckleberry-width`. The plot of PX17 stays an exception of its own. |
| PX31, panels, `NO_COLOR` and a crashed read in huckleberry-cli | Accept four changes, or keep some of today's behavior | Accept all four | Text over several lines wraps at spaces, and a one-line label is shortened with an ellipsis. An empty `NO_COLOR` counts as none. Printed lines stay plain under it, and panels keep their cues without color. A crashed read gives its reason alone. | Keeping today's behavior | Yes | Extends PX7 and PX17. Tests cover exact fits, `NO_COLOR` absent, empty and set, both streams, a selection without color, and a read that recovers. |
| PX32, documents in dif | Accept four changes of the shared view, or keep some of today's behavior | Accept all four | Long words and addresses wrap and open whole from any row. The layout of nested lists, punctuation, image texts, inline code and narrow tables is the crate's. A triple click takes the logical line of its pane. An empty guide has no cursor. | Sideways scrolling for prose; copying one drawn row | Yes | Extends PX17, PX21 and PX28. Code keeps scrolling sideways, and authored blank lines stay. Tests use a real triple click on a middle row, a continuation row and a resize. |
| PX33, help, palette, document keys and tabs in dif | Accept five changes, or keep some of today's behavior | Accept all five | The help scrolls and is never cut. The palette's filter is an editor. More motions of vim work, with counts. The active tab stays whole where there is room. Keys with other modifiers are no longer taken for bare ones. | The fixed help box, the append-only filter, clipping at the right edge, accidental aliases | Yes, with limits | Extends PX17 and PX28. `^` goes to the row's start, like `0`. A tab wider than the strip shows from its start. Clicking tabs works today and stays. |
| PX34, how dif writes keys | `Ctrl+R` everywhere, `^R` in some places, or `^R` everywhere as free text | `Ctrl+R` everywhere | `Ctrl+R` everywhere, also in both pane titles, the ended session's text and the hint beside the review's address | Two spellings on one screen; labels no test can press | Yes | No binding changes. The test that presses every key of the help skips the rows written as free text, such as `gg/G`, so those have tests of their own. |
| PX35, dif's question before a review | The shared dialog, or dif's own look and aliases | The shared dialog | The shared dialog. The focused button's row is the last to give way on a small screen. The order of the buttons, their letters, the arrows, Tab, Enter, `h`, `l`, Esc and Ctrl+C stay. | A drawing of its own; undocumented capital and Alt aliases | Yes | Clarifies PX17: the arrows follow the buttons' order today already. Tests cover small screens, no color, capitals, Alt with each answer, and a repeat that never confirms. |
| PX36, a prompt that dif's end or Ctrl+N interrupts | Where the warning shows, which click may send again, and whether Ctrl+N may try again | Print the warning after the terminal is given back; count any click that arrives after the warning; let Ctrl+N try again | The warning is also printed once on standard error, with the agent's name and a number. The page sends back the count and the version of the offer it shows, and only the current offer covers comments the agent may have. Ctrl+N asks for the cleanup again and starts one session once it succeeded. | Going by the time a click arrives: it can be older than the warning, and an equal count can hide another offer | In part | Clarifies PX28 and PX29. A click with an old offer still sends held comments. Tests cover two pages, late clicks, equal counts, repeated timeouts and a session that ended by itself. |
| PX37, pager, held keys and dashboard tabs in huckleberry-cli | Accept four changes, or keep some of today's behavior | Accept all four | All four, in [Behavior that changes on purpose](#behavior-that-changes-on-purpose). Only Next and Previous take a repeat. | Cutting without a mark; one move per held key; a strip that hides the open tab | Yes | Extends PX31 and follows PX33. Piped output stays as in PX30. |
| PX38, menus and questions in huckleberry-cli | Accept the shared look and keys, or keep some of today's | Accept | Accepted. A detected light background gets the shaded band. Reverse is for an unknown background and for no color. A dark terminal keeps PX18. | Reverse on every light terminal; answering with the form's keys in a question of its own | Yes, with that correction | Applies PX7, PX18 and PX31. Tests cover all four palettes, a late answer, nine and ten answers, and that moving never answers. |
| PX39, showing files, failed copies and links in brain | Accept five changes, or keep some of today's behavior | Accept all five | All five, in [Behavior that changes on purpose](#behavior-that-changes-on-purpose). A local tool still works with `TERM=dumb`. | The directory alone; one sentence for every failure; a tool's raw words in the log | Yes | Extends PX22. Tests cover a file and a directory, no byte sent on a refusal, and a failing tool whose words appear nowhere. |
| PX40, brain's dialogs | Accept six changes of the shared parts, or keep some of today's behavior | Accept all six | The focus goes around, the deletion dialog goes back to its safe row, and fields have a cursor. A choice may be cut only when the preview says all of what it does. Ctrl+D stays without effect in every text dialog and message, through a guard in brain. | Leaving with Ctrl+D: it could lose a written message. An ellipsis alone: it could hide what happens to other tasks. | In part | The toolkit's default for Ctrl+D stays for other apps. Tests cover safe Enter after a change of rows, narrow previews, and editing across wrapped rows and real lines. |
| PX41, listings in huckleberry-cli | Accept seven differences of the shared listing, or keep some of today's rules | Accept all seven | All seven, in [Behavior that changes on purpose](#behavior-that-changes-on-purpose). A filter given on the command line is not one a person typed, and keeps its behavior. | Numbering the matches anew; letters that go on after a failed Enter; leaving at the first Esc; counting entries for a page; a paste that acts as keys | Yes | Applies PX38. Tests cover matches 2, 5 and 8, a missing number, no match, refused rows, both Escapes, uneven groups, four palettes and pastes, in a listing of its own, in the shell and in a form. |
| PX42, typed answers in huckleberry-cli | Accept the shared editing and layout, or keep some of today's | Accept | Accepted. Submit, exit and Back need a press. An answer keeps one line, and a secret stays masked. | No word deletion; dropping every repeat; cutting a question; hiding what is typed | Yes | Extends PX16, PX31 and PX37. Tests cover a held Enter, joined characters, a narrow answer and a paste over several lines, in all three hosts. |
| PX43, dials in huckleberry-cli | One column for an amount, or amount and unit; stopping or going round at the ends; the other half of the day shown or not | One column, stopping, shown | As recommended. The exact amount stays across units, an answer nobody touched keeps its precision, and going from one ounce step to the other takes the notch shown, as today. Only turning that column changes the half of the day. | Two columns: a second control for one amount. Going round: one turn too many makes the most the least. | Yes | Extends PX8 and PX37. Tests cover round trips, both ends, the first amount, zero, both ounce scales to 24 oz and repeats inside a form. |
| PX44, forms in huckleberry-cli | Accept four changes, or keep some of today's behavior | Accept all four | All four, in [Behavior that changes on purpose](#behavior-that-changes-on-purpose). Enter never answers a question that could not be made, and earlier answers stay. | A cursor below the question; a reason that goes at any key; ending the command; modified keys as other names for Back | Yes | The rule for Shift and Alt comes before a control, also in a dial past its first column. Tests cover resizes, completion, cancel and errors. |
| PX45, results in huckleberry-cli's shell | Accept three changes, or keep some of today's behavior | Accept all three | `Enter continue`, `Esc home`, and `r retry` only after a read that is known to be safe. One fresh press tries once. Keys that were waiting dismiss nothing. | A menu with one row; showing the end alone; a retry by default | Yes | A write that runs still finishes before Home. Output and exit codes outside the shell stay. |
| PX46, who may ask for the background in huckleberry-cli | Printed output asks, assumes a dark terminal, or uses the unknown palette; what a timeout and a late answer do | Printed output asks too. A timeout gives the unknown palette, and a late answer counts once. | Printed output never asks, changes no input mode and reads nothing ahead. It uses the unknown palette, unless the session that runs already has the answer. A question or a view asks, because its own reader goes on. | Asking for one line: keys typed for the shell could be lost. Assuming dark: unreadable on a light terminal. | In part | Narrows PX7. Tests cover keys left for the next reader, each stream redirected alone, a prompt's keys in order, and a draft that survives the repaint. |
| PX47, colors in brain | Which views follow the background, one gold or two, what printed output uses, and what an agent is told | The full screen follows it, the lighter gold, printed output as today, white on black for the agent | As recommended. Printed output keeps the bright colors that brain's docs ask for, and never asks the terminal. brain's task colors stay distinct. | Dark first: a flash on a light terminal. The unknown palette for printed output: brain asks for bright colors there. Telling an agent the real background without a matching text color. | Yes | Follows PX17 and PX31, and keeps the rule of PX46 against asking. Tests cover early, missing and late answers with keys waiting, and print-only commands that leave input alone. |
| PX48, errors, tabs and status in brain | Accept three changes, or keep some of today's look | Accept all three | All three, in [Behavior that changes on purpose](#behavior-that-changes-on-purpose). Only the bold that brain adds goes: a warning without color is still bold. | A whole error in bold red; a strip that hides the active tab; a plain cut | Yes | Follows PX33 and PX37. Tests cover tabs at both ends and wider than the strip, exact fits, and which message wins. |
| PX49, keys and hints in brain | Accept five changes, or keep some of today's behavior | Accept all five | All five, in [Behavior that changes on purpose](#behavior-that-changes-on-purpose). A count never repeats an action, and `d` stays in the confirmation. | Asking for `gg`; dropping a count that shows; rows that name several keys; a hint for a key nothing has | Yes, with counts for pages too | Follows PX33 and PX34. A test compares each row of the help with what its key does. |
| PX50, pickers, filter and checklist in brain | Accept six changes, or keep some of today's behavior | Accept all six | All six, in [Behavior that changes on purpose](#behavior-that-changes-on-purpose). A digit opens a link or applies an assignee, only highlights a log file, and does nothing where it would close or rename a session. Space, Right, `l` and `d` never answer. | The shared aliases for answering and leaving: a stray letter would act. Pages of a fixed size. | Yes | A page of the task list counts the lines tasks take. Tests cover edits in the middle, tall tasks, digits without a row and both levels of Ctrl+C. |
| PX51, brain's file tree | Enter on a directory opens Finder or toggles it; what is selected after a change; what a closed directory does to a scan | Finder; the nearest row; list the rest | As recommended. Search and tree share one scan, and an action always uses the whole path. | Toggling on Enter: it takes away a documented key. Failing the whole scan: it hides what can be read. | Yes | Keeps PX39. Moving the highlight opens nothing and confirms nothing. Tests cover a closed branch beside readable files, a delete at each end and the way up. |
| PX52, prompts, launch checks and saved conversations in brain | Accept six changes, or keep some of today's behavior | Accept all six | Accepted, in [Behavior that changes on purpose](#behavior-that-changes-on-purpose). A launch argument is trimmed as today. A resumed id need not be a UUID, and in a running session text may begin with `@`. A flag that is in doubt takes away a claim, never an argument. | Dropping line breaks; submitting what a cleaned prompt left; leaving wrong ids to the agent; skipping a whole file for one bad line | In part: the custom command keeps brain's arguments | Tests cover the bytes and the separate submit, a report beside its arguments, and a bad line before and after a turn. |
| PX53, a start, a prompt and a cleanup in brain | Accept four changes, or keep some of today's behavior | Accept all four | Accepted, in [Behavior that changes on purpose](#behavior-that-changes-on-purpose). Only prompts wait. A new conversation that was refused happens only when it is asked for again. | Sending at once; waiting without end; a new conversation that comes later by itself; sending again; removing files under a program that may run | Yes | Follows PX28. A write says nothing about what the agent did with it. The notice shows also beside an error of the pane. |
| PX54, paging in brain's deletion dialog | Five rows always, or no more than what shows | No more than what shows | Five rows at most, never more than the rows of the details that show, and none when none shows | A fixed step: it skips what a choice does. A whole page on a tall screen: it changes more than needed. | Yes | Completes PX40. |
| PX55, leaving a view after a setup question in huckleberry-cli | Say nothing, or keep `Cancelled.` | Say nothing | Nothing, as after any other view | Keeping a word that is not true there | Yes | A real cancel, Home and errors stay as they are. |
| PX56, movement, selection and refresh in brain's tree | Accept seven changes, or keep some of today's behavior | Accept all seven | All seven, in [Behavior that changes on purpose](#behavior-that-changes-on-purpose). Buckets keep their order, and names are ordered within each directory. | `H` as a second Home; keys that do nothing; bold on every selection; ten rows in every window; a search that does not know what the tree just read; the order of the disk | Yes | Follows PX47 to PX51. The help explains both steps of Right and `l`. Tests cover a file, an empty directory, a selection without color and both chords with a period. |
| PX57, compact hints, links and log files in brain | Accept four changes, or keep some of today's look | Accept all four | All four, in [Behavior that changes on purpose](#behavior-that-changes-on-purpose). What each key does stays, and each window names its own: Ctrl+O and Ctrl+Y in the log search, `c`, `o` and `v` in the window with the current log. | Every movement in the footer; several spellings of a chord; a dimmed address; another layout for a single file | Yes | Follows PX49 and PX50. Tests cover an address cut on the screen, one log file, several and none. |
| PX69, ATK-34 | Collect on narrow abandonment conditions or probe the released group | Collect once to bound retained resources | `m6-tasks-reaping` after the process slice, before brain background work or any first release. Only the Unix exception above applies. | Probing a group after releasing its id | Yes | Unavailable listings leave the answer unknown. An id can be reused. |
| PX70, ATK-35 | Retain the fixed step or set a floor for dark selections | Add the floor for visibility | On dark backgrounds use the greater of 0.25 and the original Oklab lightness plus 0.125. Keep the light rule. | A fixed step alone on dark backgrounds | Yes | Require contrast of at least 1.30 on black and 1.25 through RGB(6,6,6). |
| PX71, ATK-35 and ATK-37 | Together or separate, and which boundaries govern a copy | One style follow-up and one outward expansion when copying | `m4-style-corrections` owns both. Map drawn graphemes to source bytes and widen the final document selection once. | Separate fixes in different slices, copying a partial original grapheme | Yes | Keeps selection, width and source checks together without changing editing. |
| PX72, ATK-40 | Correct the first sentence on `has_stream_left_open` or leave it | Describe the end of the wait accurately | Update only that sentence in `m6-tasks-reaping` after the process slice lands. | Retaining the old sentence or changing both | Yes | Reading may continue after the wait ends. The truncation sentence stays. |
| PX79, ATK-34 | Which signal outcomes qualify under PX69? | Count a successful call or macOS `EPERM` for this exception alone | The keeper must actually issue the group signal with confirmed ownership. Keep the independent macOS recheck and every other PX69 guard. | Requiring success on macOS, accepting skips or other errors, or inferring an empty group | Yes | Even a lone ended child can give `EPERM` on macOS. A hidden descendant may survive. |
| PX80, ATK-42 | Which daily summary row carries the average at an exact boundary? | Keep the formula and align with a bar of equal value | Draw the dots and number on the top filled row of that bar. Preserve clamping and all other rows. | Keeping the earlier screen row, rounding every position to the nearest row or using a broad tolerance | Yes | With 10, 8, 6, 8 over five rows, 10.0 stays on row one and 8.0 accompanies the dots on row two. No piped bytes change. |
| PX99, ATK-82 | Select the body as shown, draw a separate header, or distinguish drag and triple click | Use the selected source range so identical endpoints agree | A stack with records has no separate header row. Selecting every displayed row starts in the body in either direction. A range from earlier text through the header includes it once. Grid headers and a header shown alone remain selectable. | Repeating a header in a narrow view, adding gesture information to the selection API | Yes | Narrows PX21 and preserves PX32 and PX71. A single stacked record can occupy the whole table. A triple click on it still copies one record. |
| PX101, terminal proof | Wait for historical failures, keep diagnosing on the original branch, or allow input first | Land the rig prerequisite and wait for a recurrence | Verify the landed prerequisite, then run Tasks 1 through 13a. Prove the original probe before Task 14 and before labs. | Waiting indefinitely, counting exploratory runs or moving proof past migration | In part | Revises the timing in PX85, PX95 and PX98. Current behavior can be measured independently. ATK-30 and ATK-72 still require causes and repairs before acceptance or first release, whichever comes first. |
| PX102, simultaneous probes | Synchronize runner starts or gated sessions | Bring all four live sessions to one release | Use a bounded rendezvous only for proof groups and separately witness all four running probes. | Launch times alone, pairwise overlap, lengthening intervals or replacing a group | Yes | Gate and cleanup timestamps can cover time outside a probe. |
| PX103, launch evidence | Resolve ATK-72 before the series or verify each participant | Explain the launch loss first | Keep diagnosis separate. Require each command's own start, complete report, success status and terminal exit. Use isolated run evidence. | A shell change, treating detection as prevention or relying on a shell exit | No | Revises PX95 and PX98. A damaged launch invalidates the run immediately but does not explain a color loss. |
| PX104, drag and runner fixtures | Check both drag paths and share command parsing or keep separate checks | Cover both paths and reuse the runner helper | Trace each drag, keep 20 plain passes separate and reuse qualifying full tmux proof once. ATK-32 closes later, before acceptance or any first release. Use `readCommandPaths` in the four later Orca fixtures. | Plain checks alone, repeating identical full runs or duplicating the command parser | Yes | Extends PX98. Missing endpoints and displaced cells need independent evidence. |

### Open, with the default the plans use

These are the user's to answer. A default is a planning assumption, never an
answer: the step it stands for is not done before they decide.

| ID | Question | Default the plans use | When there is an answer |
| --- | --- | --- | --- |
| A2 | Who publishes, when, and with which credential | Nothing is published. All engineering goes ahead. | `m2-first-release` starts, or is dropped together with the switches |
| B8 | Whether huckleberry-cli may publish one release per slice | Its slices land on `feat/toolkit`, and its `main` does not move | Its `main` moves as often as the answer allows, after the palettes were judged if that push carries detection |
| U1 | Whether brain may see drags, which reverses its recorded choice to leave dragging to the terminal. With it the wheel works. Selecting text on the screen then needs Option in iTerm2 and Shift in xterm.js on Linux and Windows, and xterm.js on macOS has no key for it by default. | brain keeps the mouse setup it has, as a guard step of its own, and the wheel does not reach it, as today in every terminal | `m13-brain-mouse` starts, or is dropped |
| U2 | Who opens the signed-in brain app after a launch change | A person, if they want to. It holds nothing. | An agent does it only if the user says so, and sends no prompt |

## Pending proofs

The [first version decision](../decisions.md#the-first-published-version-is-set-by-hand-once)
records the result of the `m2-publish-ready` trial with the existing
`v0.1.0` tag. The `m2-first-release` slice repeats
the dry run with the crates that are ready at publication time.

In `m4-style` the 25 additional glyphs each measured one cell and the first
person of a family measured two in every one of the thirteen configurations.
The retained samples and reports back the glyph checks in later slices.

The [process proofs](avandar-tui-tasks.md#process-proofs) landed with
`m6-tasks-process`, including the Windows job and the macOS survivor.
Keep their regressions green through the separate abandonment checks.

The two proofs of `m3-term-guard` landed with it and passed on CI on Windows,
macOS and Linux: raw mode holds, and text outside ASCII is whole, while drawing
goes to `CONOUT$`, and text another thread prints during a frame leaves nothing
behind after the next repaint.

The viewer and editor survey of `m9a-document-view` is recorded in the
[document spec](avandar-tui-document.md#survey-result): no crate was taken.

Designs that a measurement can still change. Each is the first task of its
slice, so a surprise arrives before the code that depends on it. A proof has a
criterion. If the first design misses it, the slice changes the design and
measures again. If no design meets it, that requirement is held: the slice
stops there, this spec is changed openly, and until then nothing claims the
behavior works.

| Proof | Slice | It has passed when |
| --- | --- | --- |
| Original probe, launches, replies and both drag paths | `m3-term-input` | [Full proof](../tmux-color-answers.md#completion-bar) before Task 14. Retain the proof and the open diagnoses through migration. |
| Long, multi-line and non-ASCII pastes on Windows. One short line arrived as one burst in M0. | `m3-term-input` | Each arrives as one paste, whole |
| Windows PowerShell sets the clipboard. Shown on CI on Windows; WSL is not measured. | `m3-term-input` | Text outside ASCII, down to one character, and a blank line with a final line break come back exactly, each within the default 2 s |
| An abandoned Unix run with an unavailable process list releases its keeper and ended child under the narrow exception | `m6-tasks-reaping` | Repeated runs leave no retained keeper or child. An owner can still retry, contrary evidence prevents release, and no abandoned run reports success on this evidence. |
| A Windows child is in its job before it runs anything | `m7-pty-pane` | 400 starts in a row, half of them on a busy runner, and with the assignment held back on purpose |
| The Windows child and a grandchild, attached or detached, are gone after a normal exit, a kill, a drop, a retry and the end of the app | `m7-pty-pane` | Each connection ends by itself and the job counts no process |
| A Windows child's request for bracketed paste reaches the pane, and a child that never asks gets its text after the wait | `m7-pty-pane` | Both forms arrive whole |
| A `.cmd` child started in a pseudo-console keeps every argument | `m7-pty-pane` | Every row of the pty spec's argument table, through a one-line shim and one npm wrote |
| Mouse events, arrow keys and copied families pass the Windows console | `m7-pty-render` | The child logs what the pty spec lists, and three exact copies come back |
| Each reference adapter's flags and keys | `m8-agent-core` | Every cell of the adapter tables was read from that agent's current version |
| A `.cmd` agent gets every argument, and a prompt arrives whole on Windows | `m8-agent-control` | The agent spec's points for each |
| Explorer selects the file it is told to reveal | `m9a-document-open` | Shown on the hosted Windows runner, or revealing on Windows is held. It is held: [this run](https://github.com/AvandarLabs/avandar-tui-kit/actions/runs/53182189698) failed. |
| The clean build cost of `style` for a charts-only app | `m12-form` | It is measured. If it is a real cost, `style` becomes its own crate, re-exported at the same path. |
