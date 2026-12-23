# Milestone 1: the `ratatui-mouse` crate, its `mouse_lab` example app, and mouse tests in each supported terminal

<small>

> <table border="0">
> <tr><th colspan="2">Files</th><th colspan="2">Lines</th></tr>
> <tr><td>Changed (total)</td><td>159</td><td>Insertions (+)</td><td>16,488</td></tr>
> <tr><td>Added</td><td>122</td><td>Deletions (-)</td><td>2,338</td></tr>
> <tr><td>Deleted</td><td>5</td><td>Net change</td><td>+14,150</td></tr>
> </table>

</small>

## 1. Purpose

A ratatui app that shows text and embeds terminal panes<sup>G27</sup>, such as `dif` in `AvandarLabs/avandar`, needs the mouse to work the way a person expects: click a pane to focus it, double-click a word or triple-click a line to select and copy it, drag past the bottom of a pane to keep selecting through its scrollback<sup>G33</sup>, and use the wheel or the mouse inside a program running in a pane. Before this change, the toolkit had only an empty umbrella crate<sup>G42</sup>, so every app wrote this logic itself, and the common shortcut, crossterm's `EnableMouseCapture`, turns on hover reporting<sup>G17</sup>, which takes Command-hover and link clicking away from the host terminal<sup>G16</sup> on macOS and Linux. Each host terminal also intercepts different modifier gestures<sup>G12</sup>, so a mouse-only design cannot be complete everywhere.

This change:

- Turns mouse reporting<sup>G20</sup> on and off, and on macOS and Linux never asks the terminal to report pointer motion with no button held (§4).
- Gives apps one text-selection interface over their own rows and over an embedded terminal's screen and scrollback<sup>G33</sup> (§5).
- Turns mouse events into clicks, selections, copies, scroll requests, and input for programs running in panes<sup>G27</sup> (§6).
- Makes every selection gesture<sup>G12</sup> reachable from the keyboard through select mode<sup>G34</sup> (§7).
- Adds `mouse_lab`, an example app that logs every input event and what the crate decided, for automated tests to check (§8).
- Runs fourteen scripted mouse tests of that app in browser `xterm.js`, `tmux`, Orca<sup>G23</sup>, `iTerm2` and Windows (§9).
- Also ships: CI checks of each optional feature on every platform, corrected terminal docs, and large test files split up (§10).

## 2. Background technical context

```text
crates/
├── avandar-tui-kit/        (changed)
└── ratatui-mouse/          (new)
    └── examples/mouse_lab/ (new)
rig/
├── probe/                  (changed)
├── expected/
├── tmux/
├── linux/
├── xterm/                  (changed)
├── orca/                   (changed)
└── iterm2/                 (changed)
docs/terminals.md           (changed)
.github/workflows/ci.yml    (changed)
```

<small>

| Unit | What it is |
| --- | --- |
| `avandar-tui-kit` | The umbrella crate<sup>G42</sup> an app can depend on to get the toolkit's parts. It owns no behavior and re-exports each part's crate behind a cargo feature. |
| `ratatui-mouse` | The new library crate for mouse reporting<sup>G20</sup>, text selection and sending mouse input to terminal panes<sup>G27</sup>. It uses no other crate in this workspace. |
| `mouse_lab` | An example terminal app built on `ratatui-mouse`. The test harnesses under `rig/` run it and read its event log. |
| `probe` | Holds `capability_probe`, the Milestone 0<sup>G19</sup> program that records what a terminal sends and supports. |
| `expected` | The recorded `capability_probe` results for each tested terminal setup. A comparison script in `xterm` checks a new probe run against them. |
| `tmux` | The two `tmux` configurations tests run under: "stock" (an empty file, so `tmux` defaults) and "full" (mouse, clipboard and extended-key settings turned on). |
| `linux` | A Linux container with the oldest supported Rust and `tmux` 3.3a, used locally and by CI. |
| `xterm` | A headless browser harness<sup>G31</sup> that runs a program in `xterm.js`, the terminal emulator<sup>G9</sup> inside Orca<sup>G23</sup> and VS Code, directly or through `tmux`. |
| `orca` | A runner that starts a program in a live terminal of the Orca<sup>G23</sup> app, through Orca's command line. |
| `iterm2` | A driver that runs a program in iTerm2 inside a macOS virtual machine and sends it real keyboard and pointer input. |
| `terminals.md` | The project's record of which terminals and platforms must work and how each one behaves. |
| `ci.yml` | The GitHub Actions workflow that runs the checks on Linux, macOS and Windows. |

</small>

## 3. Shape of the solution

This section is the mental model for everything after it: on each pass of the app's event loop, what the app keeps, what it lends the crate, and what it gets back.

The crate is a set of parts the app calls, never a framework. The app keeps its event loop, its clock, its terminal and its clipboard. On every frame it records where each clickable thing was drawn in a `HitAreas<T>`, where `T` is any app type that names a target<sup>G40</sup>, such as an enum of panes<sup>G27</sup>. On every input event it lends the controller three things for the length of one call: the event with the current `Instant`, the hit areas<sup>G15</sup> of the last frame, and a `SurfaceSet<T>` that borrows the text behind each selectable target. The controller answers with a `MouseReport<T>`: an outcome<sup>G25</sup> to act on, the target a button went down on, and whether a redraw is due. The app then performs the I/O the outcome asks for: it writes `Copy` text to its clipboard, writes `Forward` bytes to the program in a pane, and scrolls its own view when the outcome is `Wheel`, meaning the controller left that scroll to the app.

```mermaid
%%{init: {'themeVariables': {'fontSize': '20px'}, 'flowchart': {'wrappingWidth': 200, 'nodeSpacing': 30}}}%%
flowchart TD
    App["App event loop: owns the clock, terminal, clipboard and pane programs"]
    Modes["modes: enable and disable reporting on the app's drawing stream"]
    Controller["MouseController: gesture, selection, select mode, deadlines"]
    Areas["HitAreas: targets drawn in the last frame, in stacking order"]
    Surfaces["SurfaceSet: borrows the text behind each selectable target"]
    Line["LineSurface: rows of text the app holds"]
    Vt["Vt100Surface: an emulator screen plus its retained scrollback"]
    Route["press_route, wheel_route and build_mouse_report: pure pane routing and encoding"]
    Report["MouseReport: outcome, pressed target, redraw flag"]
    App -->|"calls once at startup and teardown"| Modes
    App -->|"handle_event or tick, with Instant, areas and surfaces"| Controller
    Controller -->|"hit test and owner lookup"| Areas
    Controller -->|"character, word, line, text, scroll"| Surfaces
    Surfaces --> Line
    Surfaces --> Vt
    Controller -->|"decides select or forward for a pane"| Route
    Controller -->|"returns"| Report
    Report -->|"app copies, writes pane bytes, scrolls, redraws"| App
```

> *The controller borrows the hit areas<sup>G15</sup> and surfaces<sup>G39</sup> only for the length of one call: it stores gesture<sup>G12</sup> state, but no text, no areas and no clock.*

The strands depend on each other in section order. Reporting setup (§4) is the only terminal I/O and is independent of the rest. Surfaces<sup>G39</sup> (§5) are what the controller (§6) reads text through. Select mode<sup>G34</sup> (§7) is part of the controller and reuses its selection model. The `mouse_lab` example (§8) is an app built only from the public API, and the rigs<sup>G31</sup> (§9) drive it in real terminals and assert on its log. §10 is CI and documentation that shipped on the same branch.

## 4. The crate writes to the terminal only to turn mouse reporting on and off, and on macOS and Linux it never asks for hover events

This strand is the crate's one point of contact with the terminal: the bytes that ask the terminal to start and stop sending mouse events.

**File: `crates/ratatui-mouse/src/modes.rs`**

```rust
pub const ENABLE_MOUSE_REPORTING: &[u8] = b"\x1b[?1000h\x1b[?1002h\x1b[?1006h";

pub const DISABLE_MOUSE_REPORTING: &[u8] =
    b"\x1b[?9l\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1005l\x1b[?1006l\x1b[?1015l\x1b[?1016l";
```

Setup asks for three DEC private modes<sup>G6</sup> [1]: 1000 reports button presses and releases, 1002 adds motion while a button is held, and 1006 selects SGR encoding<sup>G36</sup>, which writes coordinates as decimal numbers instead of single bytes. It never asks for 1003, which reports every pointer move with no button down. A terminal that sends hover<sup>G17</sup> reports to the app stops handling hover itself, so iTerm2's Command-hover link underlining and similar host<sup>G16</sup> features stop working while the app runs. crossterm's own `EnableMouseCapture` turns on 1003, which is why the crate writes its own bytes on Unix.

Teardown resets all eight mouse tracking<sup>G22</sup> and encoding modes, not only the three setup turned on. The function's contract is that it is safe before setup and safe to repeat, and both hold only because it does not depend on knowing what was set.

### 4.1 The code that differs between Windows and Unix for turning mouse reporting on and off is kept in one file

**File: `crates/ratatui-mouse/src/modes/platform.rs`**

```rust
#[cfg(not(windows))]
pub(super) fn enable(writer: &mut impl Write) -> io::Result<()> {
    writer.write_all(ENABLE_MOUSE_REPORTING)?;
    writer.flush()
}

#[cfg(windows)]
pub(super) fn enable(_writer: &mut impl Write) -> io::Result<()> {
    use crossterm::{Command, event::EnableMouseCapture};

    EnableMouseCapture.execute_winapi()
}
```

On Windows the console, not an escape sequence, decides what the app receives, so the crate calls crossterm's console operation and leaves the supplied writer untouched. Windows's ConPTY<sup>G4</sup> then turns on any-motion tracking<sup>G17</sup> and SGR<sup>G36</sup> in the outer terminal itself, which M0<sup>G19</sup> measured; that is why bare `Moved` events reach Windows apps, and why §6.3 ignores them everywhere. crossterm saves the first console input mode process-wide and restores it on disable, so a second enable does not save a snapshot of its own for its disable to restore: an app that pauses for a child program turns reporting off completely and on again afterwards.

Writes go only to the stream the app passes in. The crate never picks stdout, stderr or `/dev/tty` itself, because a stream other than the one the app draws on can be redirected away from the screen.

### 4.2 If turning mouse reporting on or off fails, the crate tries to turn it off again before reporting the error

`enable_mouse_reporting` attempts a best-effort teardown before it returns `MouseError::EnableReporting`, since a write that failed partway can leave some modes on. `MouseReporting` is the guard form: it disables on drop and ignores errors there, while its consuming `disable` returns the error and leaves the guard active on failure, so drop tries once more. Both error variants keep the `io::Error` as their `source`.

The crate installs no panic hook. A panic hook is process-wide state that belongs to the app, and the app knows which stream it draws on; the crate documents that a Unix hook may write `DISABLE_MOUSE_REPORTING` directly and that a Windows hook must call `disable_mouse_reporting` so crossterm restores the console mode. `mouse_lab`'s hook in §8 is the worked example.

## 5. The controller reads text through one interface, whether the app drew the text itself or a terminal emulator in a pane holds it

The controller has to read characters, words and lines under the pointer, copy ranges, and scroll, both for text the app renders itself and for a terminal emulator<sup>G9</sup> in a pane<sup>G27</sup>. This strand is the interface that hides the difference.

### 5.1 A selection stores content line and column numbers, not screen positions, so it stays on the same text while the view scrolls

A screen position changes meaning every time a pane<sup>G27</sup> scrolls. A `ContentPoint { line: i64, column: u32 }` does not: the surface<sup>G39</sup> numbers its lines, and `origin()` reports the content point<sup>G5</sup> shown at the top-left of the viewport<sup>G43</sup>. `ContentPoint::from_screen_position(position, area, origin)` adds the screen offset inside the area to the origin, and `to_screen_position` reverses it, returning `None` outside the viewport. A `ContentRange` is inclusive at both ends, and `ContentRange::new` orders its two points start before end whichever the caller passes first, so a backward drag needs no special case.

**File: `crates/ratatui-mouse/src/surface.rs`**

```rust
pub trait SelectableSurface {
    fn origin(&self) -> ContentPoint;
    fn line_bounds(&self) -> RangeInclusive<i64>;
    fn character_at(&mut self, point: ContentPoint) -> ContentRange;
    fn word_at(&mut self, point: ContentPoint, word_characters: &WordCharacters) -> Option<ContentRange>;
    fn line_at(&mut self, line: i64) -> ContentRange;
    fn text(&mut self, range: ContentRange) -> String;
    fn scroll_by(&mut self, rows: i32) -> i32;
    fn pane_request(&self) -> Option<PaneMouseRequest> {
        None
    }
}

pub trait SurfaceSet<T> {
    fn surface_mut(&mut self, target: &T) -> Option<&mut dyn SelectableSurface>;
}
```

Lookups take `&mut self` because an emulator<sup>G9</sup> surface<sup>G39</sup> has to move its own viewport<sup>G43</sup> temporarily to read a row that is not on screen (§5.3). `character_at` returns both cells of a wide character<sup>G45</sup>, so every range the controller stores covers whole characters. `text` copies without scrolling: soft-wrapped<sup>G38</sup> rows join directly, other rows join with a newline, trailing blanks at the end of each logical line<sup>G18</sup> are trimmed, and a range taller than the viewport copies in full. `scroll_by` returns the rows it actually moved, which is how the edge-scrolling logic in §6.4 learns it hit the top or bottom. `pane_request` is how a surface says it is a terminal pane<sup>G27</sup> and which mouse modes its program asked for; app-held text keeps the default `None`.

`SurfaceSet` exists so the app lends its surfaces<sup>G39</sup> per call instead of handing them over. An emulator<sup>G9</sup> surface holds a mutable borrow of the emulator's screen, and that borrow has to end before the app feeds the emulator more output; a controller that stored surfaces would make that impossible.

### 5.2 The crate measures text with the same character widths ratatui draws with, so a selection lands on the characters the person sees

`LineSurface` borrows rows of text the app rendered, its `ScrollPosition`, and an optional list of which rows soft-wrap<sup>G38</sup> into the next. Its columns come from `words.rs`, which walks grapheme clusters<sup>G13</sup> [2] and gives each one the width ratatui's `CellWidth` gives it.

**File: `crates/ratatui-mouse/src/words.rs`**

```rust {5-11}
fn grapheme_cells(line: &str) -> impl Iterator<Item = (usize, &str, u32, u32)> {
    let mut column = 0_u32;
    line.grapheme_indices(true)
        .filter_map(move |(byte, grapheme)| {
            if grapheme.contains(char::is_control) {
                return None;
            }
            let width = u32::from(grapheme.cell_width());
            if width == 0 {
                return None;
            }
            let first = column;
            column = column.saturating_add(width);
            Some((byte, grapheme, first, column.saturating_sub(1)))
        })
}
```

The highlighted lines are the rule ratatui's buffer follows when it renders: a control character or a zero-width grapheme<sup>G13</sup> occupies no cell. If the selection code measured width any other way, a row with `中文` or a combining mark would select cells one or two columns away from the characters the person sees. The root `Cargo.toml` turns on clippy's `disallowed_methods` lint, and `clippy.toml` bans `unicode-width`'s `width` methods and ratatui's `Span::width` and `Line::width` with the reason "Use ratatui::buffer::CellWidth per grapheme", so clippy enforces the rule. Copied text is sliced from the original bytes, so combining sequences and emoji come out exactly as stored.

Word boundaries use `WordCharacters`: letters, digits and a punctuation string that defaults to `_-./~:@+%#?&=`, so `file.rs:12`, a path or a URL is one word. A cluster counts as a word character when its first character does, which keeps a combining mark with its base letter.

### 5.3 In a terminal pane, line 0 is the oldest kept history row, and reading any row leaves the pane's scroll position unchanged

With the `vt100` feature on, `Vt100Surface::new(&mut screen)` borrows a `vt100` emulator<sup>G9</sup> screen. vt100 exposes history<sup>G33</sup> only through a scrollback offset that moves its viewport<sup>G43</sup>, so reading row 12 of history means scrolling there, reading, and scrolling back.

**File: `crates/ratatui-mouse/src/vt100.rs`**

```rust {7,8}
struct ScrollbackGuard<'a> {
    screen: &'a mut ::vt100::Screen,
    saved_offset: usize,
}

impl Drop for ScrollbackGuard<'_> {
    fn drop(&mut self) {
        self.screen.set_scrollback(self.saved_offset);
    }
}
```

Every temporary viewport<sup>G43</sup> move goes through this guard, including the constructor's discovery of how much history<sup>G33</sup> exists (it sets the offset to `usize::MAX`, reads the clamped value, and the guard puts it back). Restoring in `Drop` means a panic during a lookup still leaves the person's scroll position where it was.

Content line 0 is the oldest retained history<sup>G33</sup> row, followed by the live screen, and `origin()` is the first visible row in that numbering. Those numbers stay on the same text as new output arrives, until history reaches its capacity: from then on every evicted row shifts all retained text one line toward zero, so an existing selection can point at different text. The crate does not detect that; whether new output should clear a selection is the app's policy, recorded as a decision in `docs/decisions.md`. `pane_request` always returns `Some`, built by `PaneMouseRequest::from_screen` from the program's current tracking<sup>G22</sup> mode, encoding, alternate-screen flag and application-cursor flag, so an emulator<sup>G9</sup> pane<sup>G27</sup> is recognised as a pane even when its program has the mouse off.

`LineSurface` and `Vt100Surface`, the two implementations of `SelectableSurface`, must pass the same checks, so `crates/ratatui-mouse/tests/common/surface_contract.rs` runs one set against each (copying all of history<sup>G33</sup>, preserved origin, wide cells, logical-line joining, and exact signed scroll counts at both ends). `docs/mouse.md` tells apps to copy it into their own tests for their own implementations.

## 6. `MouseController` turns each input event into at most one action for the app, and where a button goes down decides what the whole drag does

This strand is the state machine that combines §5's surfaces<sup>G39</sup> with hit areas<sup>G15</sup>, click counting and pane<sup>G27</sup> routing. It decides whether each press selects text, reaches the program in a pane, or is reported as a click.

### 6.1 A button press picks the topmost target and settles, until the release, whether the drag selects text, goes to the pane's program, or is reported to the app

**File: `crates/ratatui-mouse/src/controller/mod.rs`**

```rust {6-13,23-28}
impl<T: Clone + PartialEq> MouseController<T> {
    ...
    fn route_press(&mut self, target: &T, press: PointerPress, mouse: MouseEvent, area: Rect,
        surface: Option<&mut dyn SelectableSurface>) -> MouseOutcome<T> {
        let request = surface.as_ref().and_then(|surface| surface.pane_request());
        if let Some(request) = request.filter(|request| {
            press_route(
                request,
                mouse.modifiers,
                self.select_mode_target() == Some(target),
                &self.settings,
            ) == PressRoute::Forward
        }) {
            self.clear_selection();
            self.gesture = Some(Gesture::Forward(forward::ForwardGesture {
                target: target.clone(),
                button: press.button,
                request,
            }));
            return forward::forward_event(target, mouse, area, request);
        }
        self.gesture = Some(
            if let Some(surface) = surface.filter(|_| press.button == MouseButton::Left) {
                self.start_selection(target, press, surface)
            } else {
                self.clear_selection();
                Gesture::Plain(plain::PlainGesture { target: target.clone(), press, is_dragging: false })
            },
        );
        ...
    }
}
```

A press goes one of three ways. A pane<sup>G27</sup> whose program asked for the mouse, pressed without a selection modifier<sup>G35</sup> (a held Shift or Alt by default, which means select instead) while select mode<sup>G34</sup> (§7) is off and pass-through<sup>G28</sup> is enabled, gets a `Forward` gesture<sup>G12</sup>: its events go to the program. A left press on any other selectable surface<sup>G39</sup> starts a `Select` gesture. Everything else, such as a tab, a divider, or a right press on text, is a `Plain` gesture that reports `Pressed`, then `Clicked` on a release with no drag, or `Dragged` and `DragEnded` with the original press position. The report's `pressed_target` is set on every targeted<sup>G40</sup> press whatever the outcome<sup>G25</sup>, so an app can move focus on a press that was forwarded<sup>G11</sup> or that started a selection without matching on outcomes.

Once a gesture<sup>G12</sup> exists, `continue_gesture` only accepts drags and the release of the same button, and looks up the owner's<sup>G26</sup> area again on every event. A drag over another target<sup>G40</sup> still belongs to the owner, and the pointer is clamped into the owner's current area, so a selection cannot spill into a neighbouring pane<sup>G27</sup> and a forwarded<sup>G11</sup> drag cannot produce bytes outside the pane. A drag also resets the multi-click run: `ClickCounter` counts a press as the second or third click only when it lands on the same target, within one cell and within 500 ms of the previous press, and a drag in between means the person was not clicking.

```mermaid
%%{init: {'state': {'nodeSpacing': 60, 'rankSpacing': 40}, 'flowchart': {'nodeSpacing': 60, 'rankSpacing': 40}}}%%
stateDiagram-v2
    direction LR
    [*] --> NoGesture
    NoGesture --> Forward: press on a pane whose program wants the mouse
    Forward --> Forward: drag of the same button
    Forward --> NoGesture: release of the same button
    Forward --> NoGesture: focus lost, resize, owner area gone, new press, cancel_gesture
```

> *A gesture<sup>G12</sup> ends either on its own button's release or by cancellation, and cancellation never produces a click or a copy. A release with no matching press is ignored.*
>
> **Diagram key**
>
> | | |
> | --- | --- |
> | **NoGesture** | No button gesture<sup>G12</sup> is in progress. |
> | **Forward<sup>G11</sup>** | The gesture<sup>G12</sup> whose events go to the pane's<sup>G27</sup> program. |
> | **cancel_gesture** | The call an app makes to cancel the gesture<sup>G12</sup> itself. |

```mermaid
%%{init: {'state': {'nodeSpacing': 60, 'rankSpacing': 40}, 'flowchart': {'nodeSpacing': 60, 'rankSpacing': 40}}}%%
stateDiagram-v2
    direction LR
    NoGesture --> Select: left press on a selectable surface
    Select --> Select: drag of the same button
    Select --> NoGesture: release of the same button
    Select --> NoGesture: focus lost, resize, owner area gone, new press, cancel_gesture
```

> *A `Select` gesture<sup>G12</sup> starts on a left press and ends by the same release or cancellation.*
>
> **Diagram key**
>
> | | |
> | --- | --- |
> | **NoGesture** | No button gesture<sup>G12</sup> is in progress. |
> | **Select** | The gesture<sup>G12</sup> that selects text. |
> | **cancel_gesture** | The call an app makes to cancel the gesture<sup>G12</sup> itself. |

```mermaid
%%{init: {'state': {'nodeSpacing': 60, 'rankSpacing': 40}, 'flowchart': {'nodeSpacing': 60, 'rankSpacing': 40}}}%%
stateDiagram-v2
    direction LR
    NoGesture --> Plain: any other targeted press
    Plain --> Plain: drag of the same button
    Plain --> NoGesture: release of the same button
    Plain --> NoGesture: focus lost, resize, owner area gone, new press, cancel_gesture
```

> *Any other targeted<sup>G40</sup> press starts a `Plain` gesture<sup>G12</sup>, which ends by the same release or cancellation.*
>
> **Diagram key**
>
> | | |
> | --- | --- |
> | **NoGesture** | No button gesture<sup>G12</sup> is in progress. |
> | **Plain** | The gesture<sup>G12</sup> that is only reported to the app. |
> | **cancel_gesture** | The call an app makes to cancel the gesture<sup>G12</sup> itself. |

### 6.2 A drag extends the selection from the cell, word or line where it started to the one under the pointer

**File: `crates/ratatui-mouse/src/controller/select.rs`**

```rust {12-14}
impl<T: Clone + PartialEq> MouseController<T> {
    ...
    pub(super) fn expand_point(&self, surface: &mut dyn SelectableSurface, point: ContentPoint,
        unit: SelectionUnit) -> ContentRange {
        let range = match unit {
            SelectionUnit::Cell => surface.character_at(point),
            SelectionUnit::Word => surface
                .word_at(point, &self.settings.word_characters)
                .unwrap_or_else(|| surface.character_at(point)),
            SelectionUnit::Line => surface.line_at(point.line),
        };
        surface
            .character_at(range.start)
            .union(surface.character_at(range.end))
    }
}
```

The click count picks the unit: one click selects by cell, two by word, three by logical line<sup>G18</sup>, which spans every soft-wrapped<sup>G38</sup> row of that line. The press expands its point into that unit and stores the result twice, as the `anchor` and as the current `range`. Each drag expands the point under the pointer the same way and sets `range = anchor.union(expanded)`. Because the anchor<sup>G2</sup> is the whole original unit, dragging backward across the starting word still keeps that word selected, and the selection never shrinks to half of it. The highlighted lines snap both ends of every expansion to whole characters, so a word boundary that a surface<sup>G39</sup> reports in the middle of a wide character<sup>G45</sup> is widened to cover both cells.

Each selection has a stage: `Pressed` (button down, no drag yet), `Dragging`, or `Done`. The `Pressed` stage is separate from the `Pressed` outcome<sup>G25</sup> a press reports. A real double click in `mouse_lab`'s left pane<sup>G27</sup> (screen shown in §8), on the `l` of `file.rs:12` (content line 3, column 2; lines and columns count from 0), logged this sequence:

| Event | Outcome | Selection after it |
| --- | --- | --- |
| First press | `Pressed`, 1 click | line 3, columns 2 to 2, unit `Cell`, stage `Pressed` |
| First release, no drag | `Clicked` | none: a single press with no drag is a click, so the one-cell selection the press created is dropped |
| Second press, 3 ms after that release, same cell | `Pressed`, 2 clicks | line 3, columns 0 to 9, unit `Word`, stage `Pressed` |
| Second release | `Copy { target: left, text: "file.rs:12" }` | line 3, columns 0 to 9, unit `Word`, stage `Done` |

The first row is why `selected_text`, the method an app calls to read the current selection's text, returns `None` for a single-cell selection in the `Pressed` stage: until a drag arrives, the press may still turn out to be a click, and an app should not highlight it. A word or line selection has text from the press, and the release copies it.

```mermaid
stateDiagram-v2
    [*] --> Pressed: left press on a surface
    Pressed --> [*]: release with no drag, single cell (reported as Clicked)
    Pressed --> Dragging: drag of the same button
    Pressed --> Done: release of a word, line or modifier extension
    Dragging --> Dragging: drag, including back to the start cell
    Dragging --> Done: release
    Done --> Pressed: selection-modifier press on the same target (extension)
    Done --> [*]: key press, resize, new press elsewhere, target gone, clear_selection
```

> *A selection that has dragged ends as a selection even if the pointer returned to its starting cell; only an undragged single-cell press ends as a click.*
>
> **Diagram key**
>
> | | |
> | --- | --- |
> | **Pressed** | The button is down and has not been dragged. |
> | **Dragging** | The pointer is being dragged with the button down. |
> | **Done** | The selection is finished. |
> | **clear_selection** | The call an app makes to clear the selection itself. |

On release, `finish_selection` drops text that is empty or only whitespace without copying. Otherwise the stage becomes `Done` and, with `should_copy_on_release` (the default), the outcome<sup>G25</sup> is `Copy { target, text }`; the app owns the clipboard, so the crate returns text and never writes it anywhere. With `should_keep_selection_after_copy` (also the default) the finished selection stays highlighted until a key press, a resize, a press elsewhere or the target's<sup>G40</sup> disappearance clears it. Holding a selection modifier<sup>G35</sup> (Shift or Alt by default) while pressing on the same target extends a finished selection: its original anchor<sup>G2</sup> and unit stay, and the new press point is joined to them.

The app draws the highlight after drawing the text. `HighlightRects::from_range(range, origin, area)` converts an inclusive content range into at most three screen rectangles (a partial first row, full middle rows, a partial last row), clipped to the area on both axes, and `render` patches a style onto those cells without touching their symbols. It inspects no cells, so the caller must already hold a range that covers whole characters, which every controller range does. The default style is reversed video, which reads on dark and light backgrounds and under `NO_COLOR` because it sets no colors.

### 6.3 A drag sent to a pane's program uses the mouse settings the program had at the press, all the way to the release

Two settings, both on by default, appear below: pass-through<sup>G28</sup> (send the mouse to programs that ask for it) and wheel-to-arrows (turn wheel steps into arrow keys for a full-screen program that did not ask for the mouse). `press_route` and `wheel_route` are pure functions of the pane's<sup>G27</sup> request, the held modifiers, whether select mode<sup>G34</sup> is on for that pane, and the settings. They are public so an app can make the same decision outside the controller.

| Pane state and input | Press goes to | Wheel goes to |
| --- | --- | --- |
| Select mode<sup>G34</sup> on this pane<sup>G27</sup>, a selection modifier<sup>G35</sup> held, or pass-through<sup>G28</sup> disabled | Selection | The app, as `Wheel` |
| Program requested mouse tracking<sup>G22</sup> | The program, as mouse bytes | The program, as mouse bytes |
| Tracking<sup>G22</sup> off, alternate screen<sup>G1</sup>, wheel-to-arrows enabled | Selection | The program, as Up or Down arrow keys |
| Tracking<sup>G22</sup> off, otherwise | Selection | The app, as `Wheel` |

"Selection" in the table means a left press; other buttons on such a pane<sup>G27</sup> are plain presses (§6.1).

A forwarded<sup>G11</sup> press copies the whole `PaneMouseRequest` into the `Forward` gesture<sup>G12</sup>, and every drag and the release use that copy. If the program switched from SGR<sup>G36</sup> to the default encoding mid-drag, or the person let go of Shift, the program would otherwise receive a press in one protocol and a release in another, or a press with no release at all. Modifiers held on each event are still encoded, and coordinates use the owner's<sup>G26</sup> current area, clamped, then made one-based and relative to the pane<sup>G27</sup>.

**File: `crates/ratatui-mouse/src/passthrough/encoding.rs`**

```rust {4-10,15-18}
fn build_button_code(event: MouseEvent, encoding: MouseEncoding) -> Option<u8> {
    let button_code = match event.kind {
        MouseEventKind::Down(button) | MouseEventKind::Drag(button) => button_to_code(button),
        MouseEventKind::Up(button) => {
            if encoding == MouseEncoding::Sgr {
                button_to_code(button)
            } else {
                3
            }
        }
        MouseEventKind::ScrollUp => 64,
        ...
        MouseEventKind::Moved => return None,
    };
    let modifier_bits: u8 = [
        (KeyModifiers::SHIFT, 4),
        (KeyModifiers::ALT, 8),
        (KeyModifiers::CONTROL, 16),
    ]
    ...
    .sum();
    let drag_bits = if matches!(event.kind, MouseEventKind::Drag(_)) {
        32
    } else {
        0
    };
    Some(button_code + modifier_bits + drag_bits)
}
```

The three encodings differ in how releases and large coordinates are written [1]. The default and UTF-8 encodings cannot say which button was released, so a release is button code 3; SGR<sup>G36</sup> keeps the button's code and marks a release with a lowercase `m` instead of `M`. The default encoding writes each coordinate as one byte offset by 32, so it cannot represent a column or row past 223; UTF-8 encoding writes each as a UTF-8 character and stops at 2015; SGR writes decimal numbers with no limit. `build_mouse_report` returns `None` past those limits and for any event the program's tracking<sup>G22</sup> mode does not accept: press-only tracking takes only presses, press-and-release tracking adds releases and the wheel, and button-motion tracking adds drags. A forwarded<sup>G11</sup> event that produces no bytes is `Consumed`, so the app knows not to act on it.

Bare `Moved` events, pointer motion with no button held, are ignored everywhere, even for a pane<sup>G27</sup> whose program requested any-motion tracking<sup>G17</sup> (mode 1003), which is served as button motion. On macOS and Linux the crate never enables host<sup>G16</sup> hover reporting (§4), so it never receives hover to forward<sup>G11</sup>. On Windows, ConPTY<sup>G4</sup> delivers hover anyway; ignoring it there gives a pane the same input on every platform.

### 6.4 Scrolling during a drag past a pane's edge, and limiting how often the app redraws, are timed by the clock readings the app passes in

The controller never reads a clock, starts a thread or sleeps. Every timed behaviour is a deadline computed from the `now` the app supplies, and `next_deadline()` returns the earliest pending one. The app bounds its input wait by it and calls `tick(now, areas, surfaces)` on every pass of its loop, input or not.

**Redraw coalescing<sup>G30</sup> holds selection and scroll redraws to one per 16 ms.** A selection change or an actual scroll marks a redraw as pending. The first one is due at once; later ones inside the 16 ms `redraw_interval` are held, and `next_deadline` reports when the held one becomes due. The same double click from §6.2 shows it, with times in milliseconds from the lab's loop start:

| Time | What happened | `is_redraw_due` | Next deadline |
| --- | --- | --- | --- |
| 62 | First press creates a selection | true: no earlier redraw on record | none |
| 64 | First release clears it | false: 2 ms after the last redraw | 78 |
| 67 | Second press selects the word | false: still inside the interval | 78 |
| 81 | `tick` (the loop woke 3 ms late) | true: one redraw for both changes | none |
| 94 | Second release copies | false: 13 ms after the redraw at 81 | 97 |
| 97 | `tick` | true | none |

Two changes became one frame, and a late tick did not cause an extra one.

**Edge scrolling<sup>G8</sup> starts with a scheduled step, not with the drag event itself.** When a selection drag leaves its owner's<sup>G26</sup> area vertically, the drag itself does not scroll. It records the pointer and schedules a step due at that drag's `now`.

**File: `crates/ratatui-mouse/src/controller/timing.rs`**

```rust {6,7,11,13-16}
impl<T: Clone + PartialEq> MouseController<T> {
    ...
    fn scroll_edge<S: SurfaceSet<T>>(&mut self, now: Instant, areas: &HitAreas<T>,
        surfaces: &mut S) -> MouseOutcome<T> {
        ...
        let maximum = i32::from(self.settings.auto_scroll_max_rows);
        let rows = clamped.overshoot_rows.clamp(-maximum, maximum);
        let Some(surface) = surfaces.surface_mut(&gesture.target) else {
            return MouseOutcome::Ignored;
        };
        let movement = surface.scroll_by(rows);
        ...
        if movement == rows {
            self.timing.edge = now
                .checked_add(self.settings.auto_scroll_interval)
                .map(|deadline| EdgeScroll { deadline, ..edge });
        }
        self.update_scrolled_selection(clamped.position, area, surfaces)
    }
}
```

Each due tick performs one step: it scrolls by the pointer's overshoot (how many rows outside the area it is), capped at `auto_scroll_max_rows` (10), then moves the selection's end to the clamped pointer in the new content. The next step is scheduled 60 ms after this tick, not after the previous deadline, so a loop that wakes late does not replay the steps it missed in a burst. A step that moved fewer rows than requested has reached the top or bottom of the content, and scheduling stops until another drag. In `mouse_lab`'s right pane<sup>G27</sup> (27 visible rows, starting at the oldest history<sup>G33</sup> row), holding the pointer one row below the pane scrolls one row per 60 ms tick, so the selection's end reaches history row 030 after four steps; that is what scenario<sup>G32</sup> X7 in §9 waits for before releasing.

`clamp_position_into(area, position, edge_margin_rows)` computes the overshoot: negative above the area, positive below, zero inside. A nonzero margin (default 0) counts the outermost rows as outside, so a person can start edge scrolling<sup>G8</sup> without leaving the pane<sup>G27</sup>; when the top and bottom margins overlap in a short pane, the nearer edge wins, ties toward the top.

Wheel input during a selection drag scrolls the owner's<sup>G26</sup> surface<sup>G39</sup> by the wheel step and moves the selection's end under the pointer; it refreshes an existing edge pointer but never starts edge scrolling<sup>G8</sup> on its own.

### 6.5 Every call first checks the controller's state against the areas just drawn, so a target that disappeared cancels its gesture and clears its selection

`handle_event`, `tick` and `apply_command` all start with `validate_state`: a gesture<sup>G12</sup> whose owner<sup>G26</sup> has no area in the given `HitAreas` is cancelled, a selection whose target<sup>G40</sup> has no area or no surface<sup>G39</sup> is cleared, and select mode<sup>G34</sup> on a vanished target ends. This is how the controller learns that a modal closed or a pane<sup>G27</sup> was removed without the app having to tell it. Apps that recycle a target value for a new pane call `forget_target`, which also forgets the last press recorded on that target, so the new pane's first click is not counted as the second click of a double click on the old one. `cancel_gesture` and `clear_selection` are the explicit forms.

## 7. Keyboard select mode makes every selection gesture reachable without a mouse

Some hosts take a mouse gesture<sup>G12</sup> before the app sees it (§9 lists them), so the toolkit's rule that every mouse action has a keyboard path needs a keyboard way to select. Select mode<sup>G34</sup> is that path, built into the same controller so keyboard and mouse selections are the same `Selection` values and copy through the same `Copy` outcome<sup>G25</sup>.

The app binds one command to `enter_select_mode(target, start, areas, surfaces)`. Without an explicit start point the cursor starts at the first visible column of the last visible row. The controller tracks the cursor in content coordinates<sup>G5</sup> and exposes it through `select_mode_cursor`; the app draws it, since the crate owns no rendering, and `mouse_lab` shows it as the terminal's own cursor.

| Keys | Command |
| --- | --- |
| h/j/k/l, arrows | Move one character or one visual row |
| w/b | Next or previous word start |
| 0/Home, $/End | Start or end of the logical line<sup>G18</sup>, across its wrapped rows |
| Ctrl+U/D, PageUp/Down | Half a viewport<sup>G43</sup> or a full viewport |
| g/G | First or last content row |
| v/Space, V | Start or stop extending a cell or logical-line selection |
| W | Select the word under the cursor |
| y/Enter | Return the selected text as `Copy` and leave select mode<sup>G34</sup> |
| Esc/q | Clear the selection, then leave when there is none |

`selection_command_from_key` is this default map, and `SelectionCommand` is public, so an app with its own bindings calls `apply_command` directly. While select mode<sup>G34</sup> is on, every key press and repeat is consumed before a pane<sup>G27</sup> can receive it, including unbound keys and bare modifiers; otherwise a stray key would reach the program in the pane. On the select-mode target<sup>G40</sup>, mouse presses and the wheel also take the selection route even when the pane's program asked for the mouse.

Motions reuse the selection model from §6.2: the selection's anchor<sup>G2</sup> is the expanded unit where extension started, and each motion sets `range = anchor.union(expand(cursor))`. One piece of geometry is specific to the keyboard.

**File: `crates/ratatui-mouse/src/select_mode.rs`**

```rust {5-12}
fn row_end(surface: &mut dyn SelectableSurface, line: i64, width: u16) -> u32 {
    let logical_end = surface.line_at(line).end;
    if logical_end.line == line {
        logical_end.column
    } else {
        // Copied text trims trailing blanks, so wrapped-row geometry comes
        // from the viewport the app used to render those rows.
        surface
            .origin()
            .column
            .saturating_add(u32::from(width))
            .saturating_sub(1)
    }
}
```

Moving right past the end of a row that soft-wraps must reach the row's last rendered cell before stepping to the next row. The surface's<sup>G39</sup> text cannot say where that is, because copying trims trailing blanks, so the end of an interior wrapped row comes from the width of the area the app drew it in. The consequence for apps is that the area registered in `HitAreas` must be the content rectangle the rows were wrapped to.

```mermaid
%%{init: {'state': {'nodeSpacing': 220, 'rankSpacing': 100}, 'flowchart': {'nodeSpacing': 220, 'rankSpacing': 100}}}%%
stateDiagram-v2
    [*] --> Cursor: enter_select_mode
    Cursor --> [*]: y or Enter, Esc with no selection, exit_select_mode, target gone
    Extending --> [*]: y or Enter returns Copy and leaves
    Cursor --> [*]: press on<br/>another<br/>target
```

> *Copy always leaves select mode<sup>G34</sup> and removes its selection, whatever the mouse copy settings are; Esc takes two steps when a selection exists.*
>
> **Diagram key**
>
> | | |
> | --- | --- |
> | **Cursor** | Select mode<sup>G34</sup> is on and motions move the cursor without extending. |
> | **Extending** | Select mode<sup>G34</sup> is on and motions grow or shrink the selection. |
> | **enter_select_mode** | The call an app makes to turn select mode<sup>G34</sup> on. |
> | **exit_select_mode** | The call an app makes to turn it off. |
> | **Copy** | The outcome<sup>G25</sup> that hands the selected text to the app. |

```mermaid
%%{init: {'state': {'nodeSpacing': 100, 'rankSpacing': 100}, 'flowchart': {'nodeSpacing': 100, 'rankSpacing': 100}}}%%
stateDiagram-v2
    Cursor --> Extending: v, Space or V starts extension, W selects a word
    Extending --> Extending: motion grows or shrinks from the anchor
    Extending --> Cursor: v or V again<br/>stops extending,<br/>selection kept
    Extending --> Cursor: Esc clears<br/>the selection
```

> *Starting, stopping and clearing an extension all keep select mode<sup>G34</sup> on.*
>
> **Diagram key**
>
> | | |
> | --- | --- |
> | **Cursor** | Select mode<sup>G34</sup> is on and motions move the cursor without extending. |
> | **Extending** | Select mode<sup>G34</sup> is on and motions grow or shrink the selection. |

## 8. `mouse_lab` is an example app built only from the public API, and it logs every event, report and decision as JSON lines for the test rigs

The rigs<sup>G31</sup> in §9 need an app that exercises every part of the crate in a real terminal and reports exactly what it received and decided. `mouse_lab` is that app. It is an example, not library code, so it owns its own loop, clock, terminal session and panic hook, which also makes it the worked integration guide for apps.

```text
mouse_lab | focus: left | mouse: 0 | alternate: false                   A
┌left───────────────────────────────┐ ┌right─────────────────────────────┐
│alpha                              │ │right history 000 界              │
│beta                               │ │right history 001 界              │
│gamma                              │ │right history 002 界              │
│file.rs:12                         │ │right history 003 界              │
│中文 wide cells                    │ │right history 004 界              │
│soft wrap                          │ │right history 005 界              │
│over three                         │ │right history 006 界              │
│rows                               │ │right history 007 界              │
│a "quote" and punctuation          │ │right history 008 界              │
│left history 000                   │ │right history 009 界              │
   ... 17 more rows in each pane ...
                  B                  C                 D
Tab focus | s select | m mouse | a alt | PgUp/Dn scroll | q quit | ! panic  E

Key: A  title row, hit target `tab`: focus, the right pane's mouse request, alternate screen
     B  left pane (box titled left), target `left`: a LineSurface over fixed rows;
        rows 6 to 8 soft-wrap into one logical line
     C  the one blank column between the two boxes, target `divider`, drawn dark gray
     D  right pane (box titled right), target `right`: a Vt100Surface over a vt100
        emulator holding 100 history rows
     E  footer listing the lab's keys; not a hit target
```

The capture is the lab's real screen text in a 100 by 30 headless `xterm.js` terminal, read from the terminal's buffer right after the lab reported ready, with the pane<sup>G27</sup> width shortened and rows elided to fit the page. It is text rather than an image so it survives in the repository's Markdown. Reversed-video highlighting cannot be shown in text, so the sketch below marks with `^` the cells drawn reversed after the double click in §6.2:

```text
│gamma                              │
│file.rs:12                         │
 ^^^^^^^^^^
│中文 wide cells                    │
```

The lab's own keys run only when select mode<sup>G34</sup> is off: Tab switches focus, `s` enters select mode on the focused pane<sup>G27</sup>, `m` cycles the right pane's program through four mouse requests<sup>G21</sup> (off, press and release with SGR<sup>G36</sup>, button motion with SGR, press and release with the default encoding), `a` toggles its alternate screen<sup>G1</sup>, PageUp and PageDown scroll, `q` quits and `!` panics on purpose. Changing the right pane's request writes the escape sequence into the emulator<sup>G9</sup>, never to the real terminal, and logs it with `destination: "parser"`. `Copy` and `Forward` outcomes<sup>G25</sup> are logged and have no clipboard or child-program effect.

### 8.1 Each log line is written in one piece, and a `.ready` file appears only after the lab has logged that it started

**File: `crates/ratatui-mouse/examples/mouse_lab/log.rs`**

```rust {6-8}
impl<W: Write> Log<W> {
    ...
    pub fn record(&mut self, mut value: Value) -> io::Result<()> {
        self.sequence += 1;
        value["sequence"] = json!(self.sequence);
        let mut line = serde_json::to_vec(&value)?;
        line.push(b'\n');
        self.writer.write_all(&line)?;
        self.writer.flush()
    }
}
```

The loop logs between input reads, so logging time is time the next press waits. Serializing straight into the file issued one system call per JSON token, and on the iTerm2 VM's shared folder those round trips delayed the second press of a double click past the 500 ms click interval, so it logged as two single clicks. Building the line in memory first makes each record one write. The `event` record's `at_ms` is taken before logging, from the same `Instant` the controller uses to count clicks.

Record kinds are `event`, `report`, `selection` (after each change), `layout` (the hit areas<sup>G15</sup> after each draw, which rigs<sup>G31</sup> use to aim the pointer), `deadline` (when it changes), `tick` (when a tick produced work), `sequence` (bytes written for setup, teardown, entering and leaving the screen, mode queries, and the right pane's<sup>G27</sup> mode changes), `mode_reply`, and `ready`. A new run deletes an old `<log>.ready` sidecar<sup>G37</sup> before setup and creates it only after the `ready` record is flushed, so a rig that waits for the file never reads a log from a previous run.

### 8.2 `--query-modes` asks the terminal which mouse modes are on, and reads the replies on the main thread for at most 250 ms so no reader is left to steal later key presses

With `--query-modes`, the lab sends a DECRQM<sup>G7</sup> query [1] for each of the eight mouse modes and logs each reply as a `mode_reply` record with the mode's state, or `is_absent: true` when the terminal never answered. crossterm's public event parser does not deliver these replies, so on Unix the lab opens `/dev/tty` non-blocking (through `rustix`, since the workspace forbids `unsafe`) and polls it until all eight replies arrive, 250 ms pass, or 16 KiB arrive. A reader thread blocked on an absent reply would later steal key presses from crossterm, so the read is synchronous and finishes before the loop starts reading input. The teardown query runs before raw mode is restored, so the replies still arrive as raw input the lab can read. Windows records the expected absence, since ConPTY<sup>G4</sup> does not pass DECRQM through.

### 8.3 The lab restores the terminal exactly once, whether it quits normally or panics

`Session::start` installs a panic hook that restores the terminal and then calls the hook that was installed before it, so the panic message prints on a normal screen. Restoring the terminal turns off mouse reporting<sup>G20</sup>, leaves the alternate screen<sup>G1</sup>, shows the cursor and disables raw mode; an atomic flag makes the first caller do the work and the others return. Each step runs even if an earlier one failed. The hook only uses `try_lock` on the log, because the panicking thread may hold it. This is the sequence §4.2 tells apps they must write themselves.

## 9. Test harnesses send real input to `mouse_lab` in each supported terminal, and press F2 after each action to mark where its log entries end

This strand builds on Milestone 0<sup>G19</sup>'s terminal harnesses. M0 measured what each terminal does with `capability_probe`; these scenarios<sup>G32</sup> check what the new crate does with those terminals, using the lab's native log rather than the probe's baselines<sup>G3</sup>.

A rig<sup>G31</sup> is a test harness under `rig/` that drives one terminal, and the fourteen scenarios<sup>G32</sup> are numbered X1 to X14 (here X names a scenario, not the X11 window system). Real input is asynchronous: after the rig moves a browser pointer or sends a VNC<sup>G44</sup> click, there is no direct signal that the lab has read it. Every rig closes each step the same way. After the action, it presses F2, which the lab does not bind, and waits until the log shows the F2 key `event` followed by a `report`. Terminal input arrives in order, so everything before that F2 record is exactly what the action caused, and the step's evidence is that slice. No step waits on a fixed sleep.

```mermaid
sequenceDiagram
    participant Rig as Rig (Playwright, Orca CLI or VNC)
    participant Lab as Terminal and mouse_lab
    participant Log as Lab JSONL log
    Rig->>Lab: gesture (click, drag, wheel or keys)
    Lab->>Log: event, report and selection records for the gesture
    Rig->>Lab: F2 key press
    Lab->>Log: F2 key event, then its report
    Rig->>Log: wait until the F2 event and a later report appear
    Log-->>Rig: records before F2 are the gesture's evidence
```

> *The fence<sup>G10</sup> turns "has the app finished reacting" into a condition the log reports, so negative assertions such as "hover<sup>G17</sup> produced no event" have a bounded window.*

| Scenario | What it asserts |
| --- | --- |
| X1 | Exact setup and teardown bytes, the surrounding terminal's mouse tracking<sup>G22</sup> turned off again after exit, and the eight mode replies in both phases |
| X2 | A panic exits non-zero with the same cleanup bytes, and the surrounding terminal's mouse tracking<sup>G22</sup> is off again |
| X3 | Hover<sup>G17</sup> over app text and over a pane<sup>G27</sup> with pass-through<sup>G28</sup> produces no action, press or redraw |
| X4 | A click on each of `left`, `right`, `tab` and `divider` is `Pressed` then `Clicked` on that target<sup>G40</sup> |
| X5, X6 | Exact copied text from a drag, a double-click word and a triple-click soft-wrapped<sup>G38</sup> line |
| X7 | A drag held below the right pane<sup>G27</sup> edge-scrolls until history<sup>G33</sup> row 030, and the copy matches every row |
| X8, X9 | Wheel steps of -3 and +3 rows, and a wheel during a drag moving the selection's end |
| X10 | Exact pane<sup>G27</sup>-relative mouse bytes for a click, drag and wheel in the right pane |
| X11 | Shift and Alt drags in separate fresh sessions, with each host<sup>G16</sup>'s expected native or in-app result |
| X12 | The wheel over an alternate-screen pane<sup>G27</sup> with tracking<sup>G22</sup> off sends arrow keys |
| X13 | The keyboard-only select-mode path copies exactly `file.rs:12` with no mouse input logged |
| X14 | Button and modifier preservation, and rapid right and Control clicks handled without phantom clicks |

### 9.1 Each host has its own expected result where M0 measured that the host intercepts or filters a gesture

The scenarios<sup>G32</sup> assert the measured behaviour of each host<sup>G16</sup> rather than one universal result, because the app cannot recover a gesture<sup>G12</sup> the host took:

- **Shift-drag in `xterm.js` on Linux and Windows** stays native: scenario<sup>G32</sup> X11 checks the browser's native selection text before the F2 fence<sup>G10</sup> (xterm.js clears it on the next input) and then checks that the app saw no selection or forwarding<sup>G11</sup>. On macOS, Shift and Alt both reach the app.
- **tmux 3.8 drops Alt-drag motion**, forwarding<sup>G11</sup> only the press and release, so scenario<sup>G32</sup> X11 there requires a zero-length `Pressed` selection and no `Copy`; tmux 3.3a forwards the motion and must copy. X13 supplies the complete keyboard path in both.
- **tmux 3.3a can absorb the press of a rapid right or Control click** while delivering its release. Scenario<sup>G32</sup> X14 sends four clicks (eight press and release commands) to the browser in one Chromium DevTools Protocol batch, without waiting for the app between them, so they reach tmux close enough together to trigger this. A release whose press tmux absorbed must then produce no click, selection or copy.
- **Mode queries go unanswered in tmux 3.3a and through ConPTY<sup>G4</sup>**, so X1 requires every reply there to be recorded as absent with null state, and never reads silence as "reset". tmux 3.8 answers state `0` for formats it does not support, which X1 keeps as "unsupported", distinct from absent.
- **iTerm2 keeps Option-drag and Option+Command-drag for its own selection**: scenario<sup>G32</sup> X11's Option variants check the guest<sup>G14</sup> clipboard's exact text and that the app saw nothing; Command arrives as Alt and selects in the app.
- **iTerm2 keeps right clicks and Control clicks for its own context menu by default**: there, X14 requires that the app logs no mouse event and no press, click, copy or forwarding<sup>G11</sup> for either click, and the rig<sup>G31</sup> dismisses each menu before its fence<sup>G10</sup> instead of waiting for an event iTerm2 never sends.

### 9.2 The iTerm2 VM waits for the guest to report held modifiers before a modified gesture, and restores every preference it changed

In the Tart<sup>G41</sup> macOS virtual machine, the VNC<sup>G44</sup> keyboard and pointer are separate devices and macOS does not keep their relative order: of 200 Command+clicks sent back to back, only 60 arrived with Command held. `run_pointer_gesture` in `rig/iterm2/driver/pointer_gesture.py` holds the keys, waits until CoreGraphics in the guest<sup>G14</sup> reports them down, sends the gesture<sup>G12</sup>, and releases the keys only after the guest has counted the button release. A single persistent VNC connection (`rig/iterm2/driver/mouse_scenarios/vnc_bridge.py`) keeps the pointer position and held buttons between log waits, which separate `vncdo` processes would reset. Pointer positions are converted to VNC pixels using the guest display's measured pixels-per-point, because Tart sizes the guest display from the main screen of the Mac that runs Tart.

The VM boot wait has three phases with their own bounds (VNC<sup>G44</sup> answers, the guest<sup>G14</sup> agent answers `tart exec`, the desktop and shared folder exist), and the agent phase overlaps several `tart exec` attempts, because one started before the agent listens stays in gRPC's reconnect backoff long after the agent is up. Clipboard text, the natural scrolling preference, the test-only copy-on-select setting and the whole iTerm2 preferences domain are restored on success and failure, and a failed restore keeps its backup and refuses to overwrite it on the next run.

### 9.3 The `xterm.js` harness logs each session's progress, and releases a Windows pseudo-terminal helper after a program exits on its own

When `RIG_XTERM_LOG_DIR` is set, the harness<sup>G31</sup> writes `lifecycle-pid<PID>-<sequence>.jsonl` before it builds anything, and appends `enter`, `return` or `error` synchronously at each boundary (build, bridge start, app ready, gesture<sup>G12</sup>, PTY<sup>G29</sup> exit, archive, browser close). A run that hangs then names the last boundary it entered, which separates a stuck dependency from a slow test. Appends that fail are ignored, so diagnostics cannot skip cleanup or replace an operation's own error. Earlier, the full `mouse` run on Windows exceeded its 180-second deadline; its cause is still unproven, and the lifecycle file is there to locate it if it happens again.

#### The Problem

On Windows, node-pty<sup>G29</sup> 1.1.0 leaves its console output worker running after the child exits on its own, and the earlier disposal called `kill` on the already-exited process.

#### The Solution

`disposePtyHandles` in `rig/xterm/src/pty_session.mjs` now kills only a child whose exit it has not seen; for an exited child (or when `kill` threw because the child exited concurrently) it calls the worker's own dispose method, and on Windows it then destroys the input socket whether or not the child had exited, each step in its own `try`. A Windows-only regression starts real PTYs<sup>G29</sup> in child processes, requires the worker-exit and socket-close events, and rejects `AttachConsole failed` in their stderr.

## 10. CI runs the mouse tests and feature checks on every platform, and the terminal docs now match what Milestone 0 measured

This strand is independent of the code above and shipped on the same branch.

- **CI adds the `mouse_lab` suite on Linux, macOS and Windows** (`.github/workflows/ci.yml`), along with the stock and full tmux suites on Linux and macOS, a Linux build and test at Rust stable beside the 1.88 floor, and feature checks on macOS and Windows as well as Linux. Each publishable crate is checked with no features, each feature alone and all features; Windows derives those rows from `cargo metadata` in an inline Node script, so the job needs no Bash. The lab's `required-features = ["vt100"]` keeps it out of the no-feature check.
- **Docs gain `docs/mouse.md`, an integration guide and lab contract**, along with a mouse section and release-judgment table in `docs/testing.md`, the crate's rows in `docs/architecture.md`, and new entries in `docs/decisions.md`. The mouse spec moves to `docs/archive/`. Earlier text said stock tmux forwards<sup>G11</sup> no mouse events; M0<sup>G19</sup> measured that both tmux versions forward pane<sup>G27</sup> events once the app requests reporting, and `docs/decisions.md` and `docs/rules/tui.md` now say so; `docs/terminals.md`, which already did, gains the iTerm2 Command-drag and tmux 3.8 mode-reply details.
- **Large files are split by concern, moving code without changing it** apart from the boot-wait change §9.2 describes in `tart_vm`: `rig/xterm/src/scenarios.mjs` into `rig/xterm/src/scenarios/`, the xterm unit tests into `rig/xterm/test/unit/`, the Orca<sup>G23</sup> and iTerm2 runner CLI tests into directories, and the iTerm2 driver's `iterm_window`, `scenarios` and `tart_vm` modules into packages.
- **Baseline<sup>G3</sup> comparison ignores a tmux patch-release letter**, so `tmux 3.8a` from a package manager matches a `tmux 3.8` baseline.

## 11. Interface changes

The change adds a public crate, `ratatui-mouse` 0.1.0, unpublished and untagged, re-exported as `avandar_tui_kit::mouse` behind the umbrella<sup>G42</sup>'s new optional `mouse` feature. The umbrella feature does not turn on `vt100`. The crate has no default features; `vt100` adds `Vt100Surface` and `PaneMouseRequest::from_screen`. The public items are the ones re-exported at `crates/ratatui-mouse/src/lib.rs`, and `crates/ratatui-mouse/README.md` carries the keyboard-equivalents table and each host<sup>G16</sup>'s limits.

The only screen the change adds is `mouse_lab`, shown in §8. Run it with:

```sh
cargo run -p ratatui-mouse --example mouse_lab --features vt100 -- --log mouse.jsonl --query-modes
```

## 12. Decisions

- **The crate takes the current time from the app on every call and never reads a clock, starts a thread or sleeps.** The rejected alternative is a timer the crate runs itself for edge scrolling<sup>G8</sup> and redraws. Injected time lets every timed test pass exact `Instant`s and keeps the app in charge of its loop. A pattern of apps forgetting to call `tick` or to bound their wait by `next_deadline` would argue for a helper that wraps the loop.
- **On macOS and Linux, setup writes modes 1000, 1002 and 1006 itself instead of using crossterm's `EnableMouseCapture`.** crossterm's command also enables hover<sup>G17</sup> mode 1003, which disables the host terminal's<sup>G16</sup> own hover features. A first-class app that needs hover would reverse this.
- **Teardown resets all eight mouse modes rather than only the three setup enabled.** Resetting only known modes would make teardown depend on state, and the function is documented as safe before setup and when repeated. A terminal that misbehaves on resets of modes it never enabled would reverse this.
- **When a drag is being sent to a program in a pane<sup>G27</sup>, the crate keeps using the mouse settings that program had at the button press, until the release.** Reading the request on every event would let a program's mode change or a modifier release split one gesture<sup>G12</sup> across two protocols. A program that legitimately changes encoding mid-gesture and expects the change to apply would reverse it.
- **Shift and Alt both select instead of forwarding<sup>G11</sup>, by default, on every operating system.** A per-OS default was rejected because an app over SSH runs on one OS and its host terminal<sup>G16</sup> on another. Alt became a default after M0<sup>G19</sup> measured Alt clicks and drags reaching the app on Linux and Windows. A first-class host measured to deliver Alt to the app but use it for something the person expects, such as menu access, would argue for Shift alone.
- **The crate reports wheel direction exactly as crossterm delivers it.** macOS applies natural scrolling before iTerm2 encodes the event, so flipping it again would scroll backward for people who use natural scrolling. A first-class terminal measured delivering the opposite of the system preference would reverse this.
- **Bare pointer motion is ignored even for a pane<sup>G27</sup> whose program asked for any-motion tracking<sup>G17</sup>.** Forwarding<sup>G11</sup> hover would require enabling host<sup>G16</sup> hover on Unix, which the decision above not to enable hover mode 1003 rules out, and Windows would be the only platform where panes got hover. A pane program that cannot work without hover would reopen it.
- **The app lends the controller its text for one call at a time, through `SurfaceSet`; the controller never keeps it.** The rejected alternative is a controller that owns or caches each target's<sup>G40</sup> text. An emulator<sup>G9</sup> surface<sup>G39</sup> borrows the emulator mutably, and the app must be able to feed it output between calls, which a stored borrow would forbid. Profiling that shows rebuilding the surfaces on every call is too slow for large panes<sup>G27</sup> would reopen this (see §14, question 2).
- **`vt100` is an optional feature, and `serde`, `serde_json` and `rustix` are dev-dependencies used only by `mouse_lab`.** The rejected alternative is always compiling `vt100`, which every app without terminal panes<sup>G27</sup> would pay for. Keeping `serde` out of the library also means its public types gain no serialization derives, and the lab alone queries terminal modes; the crate never does. A second emulator<sup>G9</sup> backend, or apps that all enable `vt100` anyway, would change the feature layout.
- **This milestone's crate depends on `ratatui`, not the smaller `ratatui-core`.** Moving to `ratatui-core` is scheduled for Milestone 2, before the crate is published, because a published dependency is permanent and this milestone's priority was proving behaviour for `dif`. The rejected alternative was switching now. A type the crate needs that `ratatui-core` does not provide would keep `ratatui`, as `docs/decisions.md` records.
- **The default selection highlight is reversed video and sets no colors.** The rejected alternative is a fixed highlight color, which can disappear on some themes and is ignored under `NO_COLOR`. Apps pass their own `Style` to `HighlightRects::render`. A person judging reversed video illegible on a supported theme would change the default; on 2026-12-22 it was judged legible on dark, light and `NO_COLOR` terminals.
- **The crate never clears a pane's<sup>G27</sup> selection when the pane prints new output.** The rejected alternative is clearing on output inside the crate, which does not see pane output and cannot know whether an app wants a selection to survive a scrolling log. Apps call `clear_selection` or `forget_target`; Milestone 7's pty<sup>G29</sup> crate is to report output arrival so that call is easy. Several apps settling on the same policy would argue for building it in.
- **The default edge-scroll interval is 60 ms, not the spec's 50 ms.** A person judged 50 ms slightly too fast in `mouse_lab` on 2026-12-22; the other defaults (10 rows per step, 3 rows per wheel notch, reversed-video highlight) were accepted. Different judgments from more people would move them again.

## 13. Deliberately not handled

- Hover<sup>G17</sup>: nothing reacts to pointer motion with no button held.
- Rectangular (block) selection, drag and drop between targets<sup>G40</sup>, scrollbars, and resizing panes<sup>G27</sup> by dragging a divider; a divider drag is reported as a plain drag for the app to interpret.
- The clipboard: the crate returns `Copy` text and the app chooses OSC 52<sup>G24</sup>, a system clipboard, or nothing.
- Clearing a pane's<sup>G27</sup> selection when new output arrives, or when history<sup>G33</sup> eviction shifts content lines (§5.3): the app decides, through `clear_selection` or `forget_target`.
- Horizontal scrolling of surfaces<sup>G39</sup>: wheel left and right during a selection is consumed without scrolling, and elsewhere is reported to the app, or forwarded<sup>G11</sup> to a pane's<sup>G27</sup> program that requested the mouse.
- Orca<sup>G23</sup> pointer scenarios<sup>G32</sup>: Orca's CLI cannot move a pointer, so Orca runs only X1 and X13, and Orca's own scroll-direction setting is unmeasured.
- Releasing `v0.1.0` and adopting the crate in `dif`: the adoption plan in `docs/plans/2026-11-22_m1-dif-mouse-adoption.md` stays queued until the tag exists.

## 14. Open questions

1. `docs/architecture.md` says "Windows runtime and subjective release verification remain open", `docs/terminals.md` says the lab's "new Windows runtime gate remains pending", and the root `README.md` says "Windows runtime verification and human release judgments remain open", while `docs/testing.md`, `docs/milestones.md` and `CHANGELOG.md` record the Windows CI run and the 2026-12-22 human judgments as done. Should those three sentences be updated before merge? Resolved: all three were updated before merge.
2. `Vt100Surface` clones a whole row of cells for every lookup and moves the emulator's<sup>G9</sup> viewport<sup>G43</sup> to read it, and is reconstructed for every controller call. That is cheap for `mouse_lab`'s 100 history<sup>G33</sup> rows; is it acceptable for `dif` panes<sup>G27</sup> with thousands of history rows, or should a large copy be measured before adoption? Resolved: measure it during the `dif` adoption, as recorded in ATK-1.
3. `start_selection` uses `expect("surface press has content")` on the press's content point<sup>G5</sup>. The point is always set when a surface<sup>G39</sup> exists, because both come from the same lookup; is a panic in library code acceptable for that invariant, or should it return `Ignored`? Resolved: the `expect` stays, because the function is private and the invariant holds by construction.

## 15. Sources

[1] T. E. Dickey, "XTerm Control Sequences: Mouse Tracking and DECRQM", invisible-island.net. https://invisible-island.net/xterm/ctlseqs/ctlseqs.html

[2] M. Davis and C. Chapman, "Unicode Standard Annex #29: Unicode Text Segmentation", The Unicode Consortium. https://www.unicode.org/reports/tr29/

<div style="page-break-before: always"></div>

## Appendix A. Manual testing

<small>

1. From a fresh checkout with Rust 1.88 or later and Node.js, install the harness<sup>G31</sup>'s Node packages and the Chromium build Playwright drives. No database or seed data is involved.

   ```sh
   npm --prefix rig/xterm ci
   ```

   ```sh
   npx --prefix rig/xterm playwright install chromium
   ```

2. Run the full check. A pass ends with every command in the recipe succeeding.

   ```sh
   just check
   ```

3. Open the lab in a terminal of your own:

   ```sh
   cargo run -p ratatui-mouse --example mouse_lab --features vt100 -- --log /tmp/mouse_lab.jsonl
   ```

4. Double-click **file.rs:12** in the **left** pane<sup>G27</sup>. It is drawn reversed, and the log has a `report` record whose outcome<sup>G25</sup> is a `Copy` with text:

   > file.rs:12

5. Triple-click `soft wrap` on the left pane's<sup>G27</sup> sixth row. All three rows of `soft wrap over three rows` are drawn reversed and the `Copy` text is the whole logical line<sup>G18</sup>.
6. Press on the **right** pane's<sup>G27</sup> first row and drag onto the footer row below the pane, then hold still. The pane scrolls about one row every 60 ms and the selection follows. Release to copy.
7. Press **m** once (the title shows `mouse: 1`) and click in the right pane<sup>G27</sup>. The log shows a `Forward` report whose bytes start with `27, 91, 60` (`ESC [ <`, SGR<sup>G36</sup>) and no selection. Hold Shift (or Alt) and drag: it selects instead, in a host<sup>G16</sup> that delivers that modifier to the app (§9.1 lists the hosts that keep it).
8. Press **s** to enter select mode<sup>G34</sup> on the focused pane<sup>G27</sup>, then type `g`, `j`, `j`, `j`, `Home`, `W`, `y`. The log shows `Copy` with `file.rs:12` and no mouse events.
9. Press **!**. The lab panics, the terminal returns to its normal screen with mouse reporting<sup>G20</sup> off, and only then does the panic message print.
10. Run the headless suites, which repeat these gestures<sup>G12</sup> and assert exactly what the lab logs for them (they do not check the highlight):

    ```sh
    just xterm mouse_lab mouse
    just xterm-tmux stock mouse_lab mouse
    just xterm-tmux full mouse_lab mouse
    just linux ./rig/xterm/run.sh mouse_lab mouse
    ```

    Each prints a JSON report on stdout and exits 0.
11. With the prepared Tart<sup>G41</sup> image, run the iTerm2 suite. It exits 0 and restores the guest's<sup>G14</sup> preferences.

    ```sh
    just iterm2 mouse_lab mouse -- --query-modes
    ```

</small>

<div style="page-break-before: always"></div>

## Appendix B. Glossary

<small>

| Term | Meaning |
| --- | --- |
| **G1** Alternate screen | The separate full-window screen that programs such as editors switch to. It has no scrollback<sup>G33</sup> of its own. |
| **G2** Anchor | The cell, word or line where a selection started. It stays selected while a drag or a keyboard motion grows or shrinks the selection around it. |
| **G3** Baseline | A saved record of how one terminal setup behaved, which later test runs are compared against. |
| **G4** ConPTY | The Windows pseudo-console that sits between a terminal and the program running in it, translating input and output. |
| **G5** Content coordinates (content point) | A position given as a line and column of the text itself, so it does not change when the view scrolls. |
| **G6** DEC private mode | A numbered terminal setting that a program turns on or off by writing an escape sequence, such as the ones that enable mouse reporting<sup>G20</sup>. |
| **G7** DECRQM | A request a program sends to ask the terminal whether one of its numbered settings is on. The terminal's answer is a mode reply. |
| **G8** Edge scrolling | Scrolling that continues while the person holds a selection drag above or below a pane<sup>G27</sup>. |
| **G9** Emulator (terminal emulator) | Software that interprets a program's terminal output and keeps the resulting screen, as iTerm2 does in a window or the `vt100` library does inside a pane<sup>G27</sup>. |
| **G10** F2 fence (fence) | A press of the otherwise unused F2 key that a test sends after an action. Once F2 shows up in the log, everything the action caused is logged before it. |
| **G11** Forward (forwarded) | To send a mouse action on to the program running in a pane<sup>G27</sup> instead of using it for selection or reporting it to the app. |
| **G12** Gesture | Everything from a mouse button going down to its release, including any drag between. |
| **G13** Grapheme cluster (grapheme) | What a person sees as one character, even when it is stored as several code points, such as a letter with a combining accent. |
| **G14** Guest | The macOS virtual machine that the iTerm2 tests run inside. |
| **G15** Hit area | The rectangle where a clickable thing was drawn in the last frame, used to tell what the pointer is over. |
| **G16** Host terminal (host) | The terminal application the app is running in, such as iTerm2 or the terminal inside VS Code. |
| **G17** Hover reporting (hover, any-motion tracking) | A terminal setting that tells the app about every pointer move, even with no button held. |
| **G18** Logical line | One line of text as it was written, even when it is too wide and shows on several rows. |
| **G19** M0 (Milestone 0) | The earlier stage of this project that built the terminal test harnesses and measured how each terminal behaves. |
| **G20** Mouse reporting | A terminal setting in which mouse clicks, drags and wheel turns are sent to the app instead of being handled by the terminal. |
| **G21** Mouse request | Which mouse events the program in a pane<sup>G27</sup> asked its terminal to send, and in which format. The crate reads it from the pane's emulator<sup>G9</sup>. |
| **G22** Mouse tracking (tracking) | The part of a mouse setting that says which events are sent: presses, releases, drags or all movement. |
| **G23** Orca | A desktop app with built-in terminals, one of the terminals the toolkit must work in. |
| **G24** OSC 52 | An escape sequence a program writes to put text on the host terminal's<sup>G16</sup> clipboard. |
| **G25** Outcome | The controller's answer to one input event, telling the app what to do, such as copy this text or send these bytes to a pane<sup>G27</sup>. |
| **G26** Owner | The on-screen target<sup>G40</sup> where a button went down. It receives the rest of that drag and the release, even if the pointer leaves it. |
| **G27** Pane | A rectangular region of the app's screen, often one that runs a program in an embedded terminal. |
| **G28** Pass-through | The setting that lets mouse input reach a pane's<sup>G27</sup> program when that program asked for it. |
| **G29** PTY (pseudo-terminal) | The operating system channel through which a program believes it is talking to a terminal. |
| **G30** Redraw coalescing | Combining several screen changes that arrive close together into one redraw. |
| **G31** Rig (harness) | The test code under `rig/` that runs a program in a real terminal, sends it input and checks the result. |
| **G32** Scenario | One scripted test of `mouse_lab`, numbered X1 to X14. |
| **G33** Scrollback (retained history, history) | The rows that have scrolled off the top of a terminal and are still kept so the person can scroll back to them. |
| **G34** Select mode | A keyboard-only way to select and copy text by moving a cursor with keys. |
| **G35** Selection modifier | A key held during a click or drag, Shift or Alt by default, that means select text rather than send the mouse to the pane's<sup>G27</sup> program. |
| **G36** SGR encoding (SGR) | The mouse event format that writes positions as decimal numbers, so it has no size limit and can say which button was released. |
| **G37** Sidecar file (sidecar) | A small extra file written next to the log to signal that the log is ready to read. |
| **G38** Soft wrap (soft-wrap, soft-wrapped) | A line too wide for its pane<sup>G27</sup> continuing on the next row, without a real line break. |
| **G39** Surface (selectable surface) | A source of text that can be selected: rows the app drew itself, or an embedded terminal's screen and scrollback<sup>G33</sup>. |
| **G40** Target | The app's name for one clickable thing on screen, such as a pane<sup>G27</sup>, a tab or a divider. |
| **G41** Tart | A tool that runs macOS virtual machines, used for the iTerm2 tests. |
| **G42** Umbrella crate (umbrella) | The single `avandar-tui-kit` package an app can depend on to get the toolkit's separate parts, each behind a feature. |
| **G43** Viewport | The part of a longer text that is currently visible in a pane<sup>G27</sup>. |
| **G44** VNC | Remote screen control, which the tests use to move the pointer and press keys inside the virtual machine. |
| **G45** Wide character | A character, such as `中`, that takes up two cells of the terminal grid. |

</small>
