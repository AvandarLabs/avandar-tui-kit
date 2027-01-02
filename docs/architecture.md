# Architecture

avandar-tui-kit is a cargo workspace of library crates for terminal apps built
with ratatui. Extend this document as the shape changes: it is meant to grow,
not to be replaced.

## The layout

```
.github/
└── workflows/          CI across Linux, macOS, and Windows (ci.yml), and the
                        release that follows it (release.yml, turned off)
Cargo.toml              the workspace: members, shared package settings,
                        shared dependency versions, shared lints
release-plz.toml        how a release is versioned, tagged and described
CHANGELOG.md            one changelog for the whole workspace
justfile                one-command entry points for every check and test layer
crates/
├── avandar-tui-charts/ text charts and tables, as rows to draw or to print
├── avandar-tui-document/  documents with a cursor and scrolling, markdown, logs, openers
├── avandar-tui-kit/    the umbrella crate: re-exports the others behind features
├── avandar-tui-pty/    a child program in a pane: its keys, its screen, its end
├── avandar-tui-tasks/  background work: tasks, watchers, debouncers, jobs, child processes
├── avandar-tui-term/   the terminal: borrowing it, giving it back, panics
├── avandar-tui-widgets/ theme, text width, splits, tabs, modals and the status line
└── ratatui-mouse/      reporting, selection, keyboard select mode, pane routing
docs/
├── archive/            completed specs, moved from specs/ for reference
├── architecture.md     this file
├── charts.md           charts and tables: rows, scales, plots, browsing a table
├── code-walkthroughs/  dated code walkthroughs copied from review-prep
├── decisions.md        one section per decision worth remembering
├── document.md         documents: rows, the way back to the text, cursor, markdown, logs, opening
├── inventory/          every extractable UI element in the source apps
├── milestones.md       the order the crates are built in, and what ends each
├── mouse.md            mouse integration, surfaces, routing, and laboratory contract
├── plans/              in-progress or queued implementation plans (deleted on completion)
├── pty.md              terminal panes: how the parts fit, and why
├── specs/              unimplemented designs waiting to be built
├── tasks.md            background work: which part for what, and the rules they share
├── term.md             borrowing the terminal: the guard, panics, where to draw
├── terminals.md        the first-class terminals and platforms, and what each does
├── testing.md          the test layers, where each runs, and the rules for them
├── tmux-color-answers.md  the live probe proof before input Task 14 and the open terminal investigations
├── widgets.md          the guide to the widgets crate, a chapter per family
├── rules/              how code is written here
└── skills.md           how the agent skills are installed
rig/
├── checks/             tests of the rig itself: its runners, its docs, its recorded answers
├── expected/           normalized capability baselines for all 13 configurations
├── iterm2/             Layer 6 Tart + VNC macOS virtual machine driver
├── linux/              Linux floor container (Rust 1.88, Node, Chromium, tmux 3.3a)
├── orca/               Layer 5 unfocused live Orca terminal runner
├── probe/              unpublished capability_probe crate (moves to avandar-tui-term in M3)
├── style-alone/        unpublished crate that compiles the widgets style module alone
├── tmux/               stock and full tmux server configurations
├── width-samples.json  every text the probe measures, for tests and scripts
├── windows/            Layer 7 CI Windows log and artifact fetcher
└── xterm/              Layers 3 and 4 Playwright + xterm.js + node-pty harness
scripts/
├── ci/                 feature-matrix checks and the release rules, with tests
└── skills/             agent skill installation and update helpers
```

## One workspace, many crates, one umbrella

Each building block is its own crate under `crates/`. The `avandar-tui-kit`
crate owns no code: it re-exports each building block behind a cargo feature
named for the block (`mouse`, `term`, `pty`, `agent`, `widgets`, `document`,
`charts`, `tasks`), with nothing on by default. An app depends on the umbrella
and turns on the features it wants, or depends on a single building block
directly.

The split exists so an app pays only for what it uses. A menu-driven app with
no embedded terminal must never compile a terminal emulator, a pseudo-terminal
library, or the agent layer. Splitting by crate rather than by feature inside
one crate keeps each part's dependencies, tests, and documentation separate,
and lets a generally useful part (mouse support for ratatui) carry a name that
does not tie it to this toolkit.

The crate map follows the [inventory](inventory/README.md) of UI elements in
the source apps and splits along the heavy dependencies:

| Crate | Owns | Heavy dependencies |
| --- | --- | --- |
| `ratatui-mouse` | Mouse modes, hit-testing, clicks, selection, wheel routing, pass-through | vt100, behind a feature |
| `avandar-tui-term` | Borrowing the terminal and giving it back, keyboard flags, clipboard | none |
| `avandar-tui-pty` | Embedded terminal panes, key encoding, child supervision | portable-pty, vt100, tui-term |
| `avandar-tui-agent` | Coding-agent frontends: launch, resume, typing and submitting prompts | the `pty` crate, behind a feature |
| `avandar-tui-widgets` | Style, layout, command palette and shortcuts, pickers, input and forms | nucleo behind `fuzzy`, tui-tree-widget behind `tree`, walkdir behind `tree-walk`, clap behind `clap`, jiff behind `jiff` |
| `avandar-tui-document` | Opening, viewing and (in M9.b) opt-in editing of documents: markdown, scrollable documents, live-tail logs, target opening, nano/vim editing | pulldown-cmark behind `markdown`, open; upstream editor crate if chosen in M9.a |
| `avandar-tui-charts` | Text charts and tables | none |
| `avandar-tui-tasks` | Background work a UI needs | rustix (Unix) and process-wrap (Windows) behind `process`, tokio behind `tokio` |

The crates are created as their specs are written, not ahead of them.
[`specs/architecture.md`](specs/architecture.md) is the design they are built
from: each crate's modules and features, which inventory element lands where
and which are left out, the conventions every public API follows, and the
platform, release and testing policies. The first per-crate spec is
[`archive/ratatui-mouse.md`](archive/ratatui-mouse.md),
archived now that it is implemented.

Three things are shared across crates, and each has one home:

| Shared | Home |
| --- | --- |
| Theme roles, the cell-width function, wrapping and truncation | The `style` module of `avandar-tui-widgets`. The document, charts and pty crates depend on widgets for it, and with no feature on widgets pulls in nothing heavy. |
| Hit areas for the mouse | `ratatui-mouse`. A widget records plain rectangles, and registers them when its `mouse` feature is on. |
| Events, rectangles, colors and styles | crossterm's and ratatui's own types. `ratatui-mouse` needs no other crate of the workspace, and it and `avandar-tui-term` speak only in those types. |

Where two blocks only meet in some apps (mouse support in the terminal guard,
the pane as an agent's transport, selection inside a pane), the link is a
feature, and the umbrella turns it on by itself when both blocks are on.

## Shared settings

The root `Cargo.toml` holds, once, everything the crates must agree on:

| Section | What it fixes |
| --- | --- |
| `[workspace.package]` | Version, edition 2024, minimum Rust version, MIT license, repository |
| `[workspace.dependencies]` | One version of ratatui, crossterm, and every other shared dependency |
| `[workspace.lints]` | `unsafe_code` forbidden, `missing_docs` warned, clippy pedantic and nursery on |

A crate inherits each with `<key>.workspace = true` and adds only the features
it needs. Two crates disagreeing on a ratatui version would make an app
compile two copies and fail to pass types between them, which is why versions
are never written in a member crate.

## Backend and target terminals

crossterm is the only supported backend. ratatui can also draw through
termion, termwiz or termina, but a backend is only the library that talks to
the terminal: it decides nothing about which terminals an app works in. Public
APIs use crossterm's event types directly, with no abstraction over backends.

What an app works in is decided by which escape-sequence features the
terminal in front of it implements. The first-class targets are **iTerm2** and
**xterm.js** (the emulator inside Orca and VS Code), **tmux** inside either,
and **macOS, Linux and Windows**. Every crate that writes to or reads from the
terminal is tested in all of them. See [`terminals.md`](terminals.md) for
what each one does and [`testing.md`](testing.md) for how it is proved.

## Dependencies

| Crate | Why it is here |
| --- | --- |
| `ratatui` | The rendering library every part builds on. Declared without default features so each crate turns on only what it uses. |
| `ratatui-core` | Buffers, layout and styles for `ratatui-mouse`, which draws no widget. Its types are the ones ratatui re-exports. |
| `crossterm` | The terminal backend and input event types. Pinned to the version ratatui 0.30 builds against. |
| `crossterm_winapi` | Writes text outside ASCII to the Windows console output, without unsafe code. Windows only, and already in crossterm's own tree. |
| `pulldown-cmark` | The markdown parser, behind the document crate's `markdown` feature, without its command-line and HTML features. |
| `open` | The program each system uses for a file or an address, behind the document crate's `SystemOpener`. |
| `unicode-segmentation` | Grapheme boundaries for mouse selection over app-held text, the widgets crate's measuring and wrapping, the document crate's cursor, words and copied ranges, and the characters a terminal pane finds over several cells; shared with ratatui's dependency tree. |
| `vt100` | The emulator behind a terminal pane, and optional mouse surfaces over one, enabled by the mouse crate's `vt100` feature. |
| `rustix` | Safe Unix system calls: process groups for `avandar-tui-tasks` behind `process`, terminal reads in the mouse laboratory, and on Linux the wake of queued input in `avandar-tui-term`. |
| `process-wrap` | Job objects for child processes on Windows, behind `process` in `avandar-tui-tasks`. |
| `tokio` | The app's async runtime, for the async forms behind `tokio` in `avandar-tui-tasks`. |
| `unicode-normalization` | Tests only: the Unicode data the widgets crate's table of accents is compared with. |

Adding to this table means saying what the crate is for, in one line, in the
same change. See `docs/rules/rust.md`.

## ratatui-mouse

The [mouse building block](mouse.md) combines reporting lifecycle, frame hit
areas, click counting, content coordinates, borrowed text/emulator surfaces,
selection and highlights, pane routing/encoding, and keyboard select mode.
`MouseController` owns gesture and deadline state, while the app owns its loop,
clock, drawing stream, focus, clipboard, and child I/O. The crate root
re-exports the public interfaces; the optional umbrella `mouse` feature exposes
them without enabling `vt100`.

`modes/platform.rs` is the only place that writes and flushes the supplied
drawing stream on macOS and Linux or invokes crossterm's console operations
on Windows. The guard handles cleanup and failures without platform branches;
the app keeps ownership of its event loop and panic hook. Surface lookups borrow
app state only for a controller call; ticks use injected time and expose the
next deadline, without a background task. No crate component queries terminal
modes. The laboratory alone queries, logs, and performs terminal I/O for the
test rigs. Implementation is present and verified on Windows too, and the
subjective release judgments are recorded in [testing](testing.md).

| Dependency | Mouse crate use |
| --- | --- |
| `ratatui-core` | Shared rectangles, positions, buffers, styles, and cell width, with default features disabled. `mouse_lab` and the tests use `ratatui`. |
| `crossterm` | Windows mouse console setup and restoration, and shared event types. |
| `unicode-segmentation` | Grapheme boundaries for app-held-text selection. |
| `vt100` | Borrowed emulator-backed surfaces behind feature `vt100`; no default feature. |

## avandar-tui-tasks

[Background work](tasks.md) for a UI that must never wait: a cancellable task,
the last good reading, a watcher, two debouncers, job lanes with changes shown
before they are saved, and input typed ahead. Every part is called by the app
and returns values. The ones that need time to pass take an `Instant`, and the
ones whose job is a thread say how many they start.

`slot.rs` and `worker.rs` are private and hold the two things that are easy to
get wrong: a value handed between threads without any of the app's code running
under the lock, and a thread whose panic becomes a value.

Without features the crate uses the standard library alone. `process` adds
[child processes](tasks.md#child-processes), and `tokio` adds async forms, which
are the same parts on the app's own runtime. Only a child process is still
driven on a thread of the crate's, and [tied to that
runtime](tasks.md#on-tokio). The umbrella passes both features on under the same
names.

A child belongs to one thread, the keeper. It alone looks at the child, signals
it and collects it, and follows orders that are left on a board for it. Five
pure files hold the judgment: `decision.rs` says when a run is over and what it
came to, `evidence.rs` says whether the keeper may collect an abandoned run's
child without proof about its group, `group/table.rs` reads the system's list of
processes, `group/mount.rs` says what the way `/proc` is mounted keeps from that
list, and `group/signal.rs` says what the answer to a signal counts for. An
unclear answer about who is left carries its reason inside the crate: the app
has no access to the list, the list was not read this time, or what was read is
not what it should be. All are `Unknown` to the app, and only the last one
speaks against an empty group.

The keeper has three ways out, and each leaves something else on the board:

| The keeper ends because | The child | The board says |
| --- | --- | --- |
| Nobody is left of the group, on evidence | Collected | Gone, which settles the run |
| Something else collected the child | Lost, and nothing is signaled any more | Lost |
| On Unix, nobody waits for a proof that the system never gives | Collected once | What is left stays unknown, and the run's result stays as it was |

The third is open only to a run that its owner let go of and whose budget is
spent. Both are recorded apart from the order that sets the pace of the retries,
so a slow retry under an owner that is still there never ends like that. The
guide says [when a keeper stays](tasks.md#child-processes) all the same.

The files under `group/` are the only ones with platform branches. On Unix they
use `rustix`, and on Windows `process-wrap`, so neither is compiled where the
other is, and no type of them is public.

## avandar-tui-term

[Borrowing the terminal](term.md): one guard for every mode an app sets, a panic
hook that knows whose terminal it is, and a writer for the output the app draws
on. It has no default features. `mouse` adds the guard's mouse step.

| Dependency | Term crate use |
| --- | --- |
| `crossterm` | The commands for each mode, and raw mode |
| `crossterm_winapi` | On Windows, the console output an app draws on when it chose the controlling terminal |
| `ratatui-mouse` | Behind `mouse`: the sequences that turn mouse reporting on and off |
| `rustix` | On Linux, counting queued input and waking it. See [`term.md`](term.md#reading-input-on-linux) |

Its laboratory uses `ratatui` and `serde_json`, and on Unix `rustix`, to compare
the line settings from before and after a run, and read the terminal's mode
reports after it.

It is not published and not in the umbrella until its laboratory has passed in
every configuration of [`terminals.md`](terminals.md).

## avandar-tui-widgets

The [widgets building block](widgets.md) is a crate of families of modules. A
family may import from the ones above it in this table and never from one below:

| Family | What it has |
| --- | --- |
| `style` | Theme roles, cell width, wrapping, fitting, the list of measured glyphs |
| `layout` | Rectangles, splits, tabs, modals, frames, the status line and the banner |

`draw.rs` is private and puts the lines of a part into a buffer. A part that
draws rows makes lines first, and its widget draws those lines and nothing else.

The charts, document and pty crates are to depend on this crate for `style`
alone, so it imports nothing from the rest of the crate, and without features
the crate stays at three dependencies. Both are checked: the first by
`rig/style-alone`, which compiles the module alone, and the second by
`./scripts/ci/check-features.sh`.

The rules for text that terminals measure differently are in
`style/portable/rules.rs`. `rewrite.rs` there applies them to a whole line,
`settle.rs` leaves out clusters wider than a row, and `stand_in.rs` keeps that
work linear. The stand-in relies on the boundary and width rules of
`unicode-segmentation`, `unicode-width` and ratatui, so run the style tests
again when one of them moves. `style/portable.rs` turns a line into the
clusters it draws, each with its source. `cell_width` is a raw measure: it
counts the text it is given and rewrites nothing. Wrapping and cutting measure
the final rewritten clusters, the ones that are drawn, with the same cluster
boundaries and widths. Only wrapping leaves out clusters wider than a row. The
rules and the glyph list rest on the answers in `rig/expected/`, and
`tests/measured_glyphs.rs` compares them.

The umbrella has the crate as `widgets`.

| Dependency | Widgets crate use |
| --- | --- |
| `ratatui` | Lines, styles, buffers and widgets, with default features disabled. |
| `crossterm` | Key event types. `style` does not use them. |
| `unicode-segmentation` | Grapheme clusters, the unit of measuring and wrapping. |
| `unicode-normalization`, `serde_json` | Tests only. |

## avandar-tui-charts

The [chart building block](charts.md) lays numbers and tables out as rows of
ratatui `Line`s, and each part's widget draws those rows. It is pure: no
terminal, no clock, no keys, and so no example program. The one state it has is
where a reader is in a table, which the app keeps and moves.

The umbrella has the crate as `charts`, which turns on `widgets` too.

| Dependency | Charts crate use |
| --- | --- |
| `ratatui` | Lines, styles, sizes, buffers and the widget traits, with default features disabled. |
| `avandar-tui-widgets` | The `style` module: theme, widths, truncation and the list of measured glyphs. No features. |

## avandar-tui-pty

[Terminal panes](pty.md): what a child gets, what it has drawn, and what follows
when it ends. So far the crate starts no child. Everything in it is a decision
that needs no process: keys and pastes as bytes, the child's variables, the
program to start, the output scanner and the emulator behind `PaneScreen`, and
`PaneSupervisor`.

| Dependency | Pty crate use |
| --- | --- |
| `ratatui`, `crossterm` | Cells, styles, text and the key event |
| `avandar-tui-widgets` | `style::cell_width`, so a pane counts columns as every other part does |
| `unicode-segmentation` | Finds the characters that lie in several cells |
| `vt100` | The emulator. Private: no public signature names its types. |

It is not published and not in the umbrella until a pane can be started, drawn
and ended.

## avandar-tui-document

The [document building block](document.md) shows plain text, styled lines and
markdown in one view that scrolls. A `Document` holds text, a `DocumentState`
the cursor, the scroll position and the rows of the last layout. The app owns
its loop, its files and its clipboard. Everything drawn keeps a map to the
text it stands for, and copying goes through that map. A `LogState` shows lines
that keep coming. A `Target` is the file or address a text names, and an
`Opener` opens it.

Modules are private and the crate root re-exports the public items. The umbrella
exposes it as `document` and enables `widgets` for the drawing theme.
Its `markdown` feature also turns on the crate's parser.

| Dependency | Document crate use |
| --- | --- |
| `avandar-tui-widgets` | Its `style` module: roles, cell widths, wrapping with its map to the source, truncation and column widths. No feature of it is turned on. |
| `ratatui` | Styled lines, areas and buffers, with default features disabled. |
| `crossterm` | The key events a view takes. |
| `unicode-segmentation` | Whole characters: where the cursor stands, words, and the ends of a copied range. |
| `pulldown-cmark` | The markdown parser behind feature `markdown`, without its default features. |
| `ratatui-mouse` | The surface trait that `DocumentSurface` implements, behind feature `mouse`. |
| `open` | The system handler. No public signature names its types, and its error text is dropped because it holds the target. |

## Public READMEs and crate docs

Published crate READMEs, `Cargo.toml` metadata, and rustdoc headers follow two
rules:

- **Be upfront about wrappers.** When a crate or module is a light wrapper or
  glue layer over existing ecosystem crates (`portable-pty`, `vt100`, and
  `tui-term` in `avandar-tui-pty`, `tui-tree-widget` or `nucleo-matcher` in
  `avandar-tui-widgets`, `pulldown-cmark`, `open`, or an upstream editor crate
  in `avandar-tui-document`), say so plainly at the top, state the specific
  functionality this crate adds, and tell visitors when they are better off
  using the base crate directly.
- **Never leak personal source workflows.** Internal source apps (`brain`,
  `huckleberry-cli`, and similar personal tools) are recorded only in internal
  planning docs under `docs/`, never in any README, `Cargo.toml`, or rustdoc
  published to crates.io or shown as a crate entrypoint.

## Where the parts come from

The toolkit extracts patterns that already exist in these public apps, and
reimplements them as generic parts:

| App | Repository | What it is |
| --- | --- | --- |
| `dif` | `AvandarLabs/avandar`, under `apps/difit-wrapper/` | A two-pane review shell: diff server log and markdown views on the left, a coding agent in an embedded terminal on the right |
| `brain` | `jpsyx/brain` | A persistent shell: tasks, fuzzy search, file tree and logs on the left, agent sessions in tabs on the right |
| `huckleberry-cli` | `jpsyx/huckleberry-cli` | A menu-driven shell with dashboards, forms and pickers. No embedded terminal. |
| `quickstarter` | `AvandarLabs/quickstarter` | Its `rust-tui` template carries a command palette, shortcuts table and pure keymap |

### Mouse laboratory dependencies

The optional umbrella `mouse` feature re-exports `ratatui-mouse` through an
optional path-and-version dependency. `mouse_lab` is a standalone example,
requiring the mouse crate's `vt100` feature. Its JSON settings and flushed JSONL
protocol use `serde` and `serde_json` as dev-dependencies, with versions declared
once in the workspace. A dev-only ratatui dependency enables the crossterm
backend for drawing. The normal dependency is `ratatui-core`, with default
features disabled, and the public library types acquire no serialization derives.

The example's Unix-only dev-dependency on `rustix` supplies safe nonblocking
terminal reads and readiness polling for bounded DECRPM mode queries.
Crossterm's public event parser does not expose these replies. A synchronous
bounded reader finishes before crossterm consumes input and leaves no blocked
thread behind. Windows uses the console backend and records expected reply
absence. The [mouse documentation](mouse.md) defines the observable lab
fixtures, event loop, logs, and readiness handshake used by the terminal rigs.
