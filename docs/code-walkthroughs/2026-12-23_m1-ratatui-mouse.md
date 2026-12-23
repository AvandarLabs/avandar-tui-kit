# ratatui-mouse: clickable panes, text selection, and mouse forwarding for ratatui apps

<small>Prepared December 23, 2026</small>

<small>

> <table border="0">
> <tr><th colspan="2">Files</th><th colspan="2">Lines</th></tr>
> <tr><td>Changed (total)</td><td>168</td><td>Insertions (+)</td><td>17,202</td></tr>
> <tr><td>Added</td><td>126</td><td>Deletions (-)</td><td>2,597</td></tr>
> <tr><td>Deleted</td><td>5</td><td>Net change</td><td>+14,605</td></tr>
> </table>

</small>

## 1. Purpose

A terminal app with two panes<sup>G16</sup>, one of them running another program such as a coding agent, needs the mouse to focus a pane, select and copy text (including text that has scrolled away), and pass clicks through to the program inside. The toolkit offered none of this, so each app had to write its own. Terminals also differ in what they deliver: some keep a drag made with Shift, Option or another modifier key held for their own selection, so an action that depends on such a drag is unreachable there.

This change:

- Turns mouse reporting<sup> G14</sup> on and off without ever asking the terminal to report bare pointer movement (§4).
- Gives each button press to one area of the screen until release, handled by the app or sent to that pane's<sup>G16</sup> program (§5).
- Selects and copies characters, words and lines, in text the app drew itself and in a pane's<sup>G16</sup> scrolled-back output (§6).
- Scrolls with the wheel and past a pane's<sup>G16</sup> edge, and limits how often a redraw is requested (§7).
- Provides a keyboard select mode<sup> G22</sup> that does everything mouse selection does (§8).
- Adds an example program that logs what it does, and extends<sup>G8</sup> the existing automated test runners to drive it in real terminals (§9).
- Also ships, outside the library and its tests: agent skill and instruction files, a queued plan for the first app to adopt the library, and a backlog task (§9.4).

## 2. Background technical context

```text
crates/  avandar-tui-kit/ (changed), ratatui-mouse/ (new)
rig/     iterm2/, orca/, probe/ (changed), tmux/, xterm/ (changed)
```

<small>

| Unit | What it is |
| --- | --- |
| `avandar-tui-kit` | The umbrella library apps depend on. It offered no parts before. |
| `ratatui-mouse` | New mouse library for `ratatui` and `crossterm` apps, which the `dif` app is to adopt. |
| `iterm2` | Test runner<sup> G20</sup> for iTerm2, a macOS terminal, in a virtual machine. |
| `orca` | Test runner<sup> G20</sup> for Orca, a desktop app that runs coding agents. |
| `probe` | Reports what a terminal supports, and tests the runners' scripts. |
| `tmux` | Settings for test runs in tmux, which sits between terminal and app. |
| `xterm` | Test runner<sup> G20</sup> for xterm.js, the terminal inside Orca and VS Code. |

</small>

## 3. Shape of the solution

This section shows the parts and who calls whom; §4 to §9 each take one of them.

The new crate, `ratatui-mouse`, is a set of parts an app calls. The app keeps its event loop, its clock, its drawing stream<sup> G6</sup> and its state. Its central type, `MouseController`, holds its settings and only what must survive between events: the gesture<sup>G10</sup> in progress, the current selection, the click count, the timers for edge scrolling and delayed redraws, and select mode<sup> G22</sup>. On each call the app lends it two things: the clickable rectangles drawn in the last frame (`HitAreas`) and a way to read and scroll the text shown in them (`SurfaceSet`). The call returns a `MouseReport` that says what happened, and the app performs any clipboard write, child-process write, focus change or redraw.

```mermaid
%%{init: {'flowchart': {'nodeSpacing': 80, 'rankSpacing': 70}}}%%
flowchart TD
    Terminal["Terminal or tmux pane"]
    Loop["App event loop: owns state, clock, clipboard, child processes, drawing"]
    Controller["MouseController: gesture, selection, clicks, timers, select mode"]
    Lent["HitAreas and SurfaceSet: rectangles and text lent for one call"]
    Route["passthrough functions: send to the pane's program or keep in the app, and which bytes to send"]
    Modes["modes functions: mouse reporting on and off"]

    Loop -->|"enables reporting<br/>through"| Modes
    Modes -->|"writes to the app's drawing stream"| Terminal
    Terminal -->|"crossterm mouse and key events"| Loop
    Loop -->|"handle_event(event, now) and tick(now)"| Controller
    Controller -->|"reads rectangles and text, scrolls"| Lent
    Controller -->|"asks how to route a pane event"| Route
    Controller -->|"MouseReport: outcome, pressed target, redraw due"| Loop
```

> *Every arrow into the controller comes from the app: the controller performs no terminal, clipboard or child-process I/O and reads no clock.*

The umbrella crate<sup> G30</sup> `avandar-tui-kit` re-exports the new crate as `avandar_tui_kit::mouse` behind a `mouse` feature. No feature is on by default. The terminal emulator<sup> G28</sup> adapter sits behind the new crate's own `vt100` feature, which the umbrella's `mouse` feature does not turn on, so an app without terminal panes<sup>G16</sup> does not compile an emulator.

## 4. The crate asks the terminal for button events only, and turns mouse reporting off at teardown

This strand<sup>G25</sup> covers the only part of the library that talks to the terminal; everything after it works on events already received.

### 4.1 Setup never enables hover reporting

**File: `crates/ratatui-mouse/src/modes.rs`**

```rust
pub const ENABLE_MOUSE_REPORTING: &[u8] = b"\x1b[?1000h\x1b[?1002h\x1b[?1006h";

pub const DISABLE_MOUSE_REPORTING: &[u8] =
    b"\x1b[?9l\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1005l\x1b[?1006l\x1b[?1015l\x1b[?1016l";
```

On macOS and Linux, setup asks for press and release (mode 1000), movement while a button is held (1002) and SGR coordinates<sup> G24</sup> (1006) [1]. It never asks for mode 1003, which reports every pointer movement and takes hovering away from the terminal's own link handling. This is why the crate does not use crossterm's `EnableMouseCapture` on those platforms: the last tracking mode<sup> G29</sup> that command sets is 1003, which replaces the other two.

Teardown resets every tracking mode<sup> G29</sup> and coordinate format, including ones setup never set. No mode is reset between setup and teardown, because resetting any one of 1000, 1002 or 1003 switches reporting off entirely in the measured terminals. Pausing for a child program is therefore a full teardown followed by a full setup.

On Windows, mouse input is a console mode<sup> G4</sup> rather than a byte sequence<sup> G7</sup>, so `crates/ratatui-mouse/src/modes/platform.rs` calls crossterm's console operations and writes nothing to the stream. The Windows pseudo-console<sup>G19</sup> then asks the outer terminal for every movement itself, so bare movement can still reach the app, and the controller ignores those events.

### 4.2 Turning reporting off after a failed setup, a dropped guard or a panic

- A failed enable may have half-applied, so `enable_mouse_reporting` runs teardown before returning the original error.
- The `MouseReporting` guard tears down when dropped. Its `disable` method returns the error instead, and leaves the guard active so drop tries once more.
- The crate installs no panic hook. An app must install its own that disables reporting on the same stream; the example program in §9 shows one.

```mermaid
stateDiagram-v2
    state "No guard" as None
    state "Guard live: reporting on" as Live
    state "disable() failed: guard being dropped" as Retry
    state "Guard gone" as Gone

    None --> Live: enable succeeds
    None --> None: enable fails,<br/>teardown attempted
    Live --> Gone: disable() succeeds
    Live --> Gone: guard dropped,<br/>drop tears down
    Live --> Retry: disable() fails
    Retry --> Gone: drop tries once more,<br/>then the error<br/>reaches the app
```

> *Drop ignores its own errors, so a guard that is gone does not prove reporting is off. Only a successful `disable()` confirms it.*

## 5. The button press decides which screen area handles the whole drag, and whether a pane's program receives it

This strand<sup>G25</sup> is what a user sees when clicking and dragging across panes<sup>G16</sup>, before any text is selected.

### 5.1 The area pressed on keeps the drag and the release

The app registers each interactive rectangle as it draws it; where rectangles overlap, the one pushed last wins, so a modal covers what is under it. A button press picks the topmost rectangle under the pointer, and that target<sup>G27</sup> owns<sup>G15</sup> every drag and the release, even when the pointer leaves it. Positions outside the owner are clamped to its nearest cell<sup>G3</sup>.

The owner's<sup>G15</sup> rectangle is looked up again on every call, so a layout change moves the gesture<sup>G10</sup> with it. If the owner is no longer drawn, or the terminal loses focus or is resized, the gesture is cancelled with no click and no copy. A second press while a gesture is active, with any button, cancels the old gesture, which also covers a release the terminal lost. A release with no matching press is ignored, which matters because tmux 3.3a can swallow a rapid right click's press and still deliver its release.

A press becomes one of three gestures<sup>G10</sup>. The names in the last column are values of the report's `outcome` field:

| The press landed on | Gesture | What the app receives |
| --- | --- | --- |
| A pane<sup>G16</sup> whose program asked for the mouse, unless select mode<sup> G22</sup>, a held selection modifier<sup> G23</sup> or a pass-through<sup>G18</sup> setting keeps the press in the app (§5.2) | Forward<sup>G9</sup> | `Forward` with bytes for the program, or `Consumed` |
| Text the app can select, with the left button | Selection (§6) | `Pressed`, then `Clicked`; or `Consumed` for each drag, then `Copy`, or `Consumed` when nothing is copied |
| Anything else, or any other button | Plain | `Pressed`, then `Clicked`, or `Dragged` and `DragEnded` |

Every press on a target<sup>G27</sup> also sets `pressed_target` in the report, separately from the outcome, so the app can move focus even when the click is forwarded<sup>G9</sup>. A forwarded press, or a plain one, drops the current selection. So does a press outside every target.

```mermaid
stateDiagram-v2
    state "No gesture" as Idle
    state "Forward: events go to the pane's program" as Forward
    state "Selection: events select text" as Select
    state "Plain: events are reported to the app" as Plain
    state "Gesture over: back to no gesture" as Over

    Idle --> Forward: press on a pane<br/>whose program<br/>takes the mouse
    Idle --> Select: left press on<br/>selectable text
    Idle --> Plain: any other press<br/>on a target
    Forward --> Over: release or<br/>cancel
    Select --> Over: release, cancel<br/>or cleared<br/>selection
    Plain --> Over: release or<br/>cancel
```

> *A gesture<sup>G10</sup> keeps its kind until it ends. Cancel means the owner<sup>G15</sup> is no longer drawn, or the terminal loses focus or is resized; a second press cancels the old gesture before starting its own.*

### 5.2 Whether a press or wheel turn over a pane goes to its program or stays in the app

A pane program<sup> G17</sup> asks its terminal for mouse events. The app's emulator<sup>G28</sup> records that request, and `Vt100Surface` hands it to the controller. Two functions with no side effects decide what happens: `press_route` for a button press, shown below, and `wheel_route` for the wheel:

**File: `crates/ratatui-mouse/src/passthrough.rs`**

```rust {7,8}
pub fn press_route(
    request: &PaneMouseRequest,
    modifiers: KeyModifiers,
    is_select_mode_on: bool,
    settings: &MouseSettings,
) -> PressRoute {
    if should_select(modifiers, is_select_mode_on, settings)
        || request.tracking == MouseTracking::Off
    {
        PressRoute::Select
    } else {
        PressRoute::Forward
    }
}
```

`should_select` is true when select mode<sup> G22</sup> is on for that pane<sup>G16</sup>, when Shift or Alt is held (the default selection modifiers<sup> G23</sup>), or when the app has turned pass-through<sup>G18</sup> off. The wheel uses the same override and then has two more cases:

| Wheel over a pane | Result |
| --- | --- |
| Select mode<sup> G22</sup>, a selection modifier<sup> G23</sup>, or pass-through<sup>G18</sup> off | Reported to the app as `Wheel` |
| The program asked for mouse events | Forwarded<sup>G9</sup> as a wheel event |
| No mouse events asked for, on the alternate screen<sup> G1</sup> (a full-screen program), with the app's wheel-to-arrows setting on | A vertical turn is sent as arrow keys, one per row the wheel would scroll; a horizontal turn is reported as `Wheel` |
| Otherwise | Reported to the app as `Wheel` |

**The route is decided once, at the press.** The controller stores the pane's<sup>G16</sup> request in the gesture<sup>G10</sup> and encodes every later drag and release with it:

**File: `crates/ratatui-mouse/src/controller/mod.rs`**

```rust
impl<T: Clone + PartialEq> MouseController<T> {
    ...
    fn route_press(...) -> MouseOutcome<T> {
        let request = surface.as_ref().and_then(|surface| surface.pane_request());
        if let Some(request) = request.filter(|request| {
            press_route(...) == PressRoute::Forward
        }) {
            self.clear_selection();
            self.gesture = Some(Gesture::Forward(forward::ForwardGesture {
                target: target.clone(),
                button: press.button,
                request,
            }));
            ...
        }
        ...
    }
}
```

Two stored facts each close a different failure. The kind of gesture<sup>G10</sup> is fixed, so pressing or releasing Shift mid-drag changes nothing; deciding again on each event would send the program a press with no release, or a release with no press. The program's request is copied, so a program that changes its mouse mode<sup> G29</sup> between press and release does not get the press in one protocol and the release in another, or no release at all.

### 5.3 The program's own mouse settings decide which events it receives, and in what bytes

`build_mouse_report` turns the event into pane<sup>G16</sup>-relative, one-based coordinates in the encoding the program asked for [1]. For a Control-click on the third column of the second row of a pane:

| Encoding | Press | Release |
| --- | --- | --- |
| SGR<sup>G24</sup> | `ESC [<16;3;2M` | `ESC [<16;3;2m` |
| Default | `ESC [M` then bytes 48, 35, 34 | `ESC [M` then bytes 51, 35, 34 |

SGR<sup>G24</sup> keeps the button in the release and marks it with a lowercase `m`. The default and UTF-8 forms replace the button with code 3. The default form cannot express a coordinate above 223, and UTF-8 above 2015; such an event is dropped. The program's tracking level<sup> G29</sup> also filters: press-only tracking receives no release, drag or wheel, and only the two motion levels receive drags. A program that asked for every movement receives movement only while a button is held. A dropped event reports `Consumed`.

## 6. A selection records positions in the text, not on the screen, and covers whole characters

This strand<sup>G25</sup> continues the selection gesture<sup>G10</sup> from §5: what gets highlighted, and what text reaches the app.

### 6.1 Text the app drew and terminal emulator history are selected the same way

A position on screen changes its meaning when a pane<sup>G16</sup> scrolls, so a selection is stored as content line<sup> G5</sup> and cell<sup>G3</sup> column (`ContentPoint`). The `SelectableSurface` trait answers questions in those coordinates: where the character, word and logical line<sup> G13</sup> at a point begin and end, what text a range holds, and how far a scroll actually moved.

| Surface | Text it reads | Line numbering |
| --- | --- | --- |
| `LineSurface` | Rows the app rendered itself, with flags for which rows soft-wrap into the next | Index into the rows |
| `Vt100Surface` (`vt100` feature) | A terminal emulator's<sup> G28</sup> cells<sup>G3</sup> and scrollback<sup>G21</sup> | Zero is the oldest retained history<sup> G21</sup> row |

Both copy text the same way: soft-wrapped rows are joined directly, other rows with a newline, trailing blanks are trimmed at the end of each logical line<sup> G13</sup>, and the range may be taller than the screen. Copying never moves the scroll position. `Vt100Surface` has to move the emulator<sup>G28</sup>'s scroll offset to read an old row, so a guard restores the offset when it goes out of scope.

For rows the app drew, column arithmetic uses ratatui's own cell<sup>G3</sup> width per grapheme (a user-perceived character), so a column in the selection is the same column ratatui drew. The workspace lint file `clippy.toml` disallows the other width functions for this reason. `Vt100Surface` instead reads the emulator<sup>G28</sup>'s own cells and their wide-character flags. A wide character, such as the Chinese character U+4E2D, occupies two cells, and selecting either half selects both.

### 6.2 A single press copies nothing until the pointer moves

```mermaid
%%{init: {'themeVariables': {'fontSize': '20px'}, 'state': {'nodeSpacing': 30, 'rankSpacing': 90}}}%%
stateDiagram-v2
    state "Pressed: button down, not moved" as Pressed
    state "Dragging: moved with button down" as Dragging
    state "Done: released, stays highlighted" as Done
    state "No selection" as Empty


    Empty --> Pressed: left press on<br/>selectable text
    Pressed --> Dragging: drag
    Dragging --> Empty: cancel or target<br/>no longer drawn
    Pressed --> Empty: cancel or target<br/>no longer drawn
    Pressed --> Empty: release of a single<br/>click reports Clicked,<br/>release of blank<br/>text drops it
    Pressed --> Done: release of a double<br/>click, triple click<br/>or extension
    Dragging --> Done: release
    Dragging --> Empty: release when the<br/>selected text is<br/>all blanks
    Done --> Pressed: Shift or Alt press<br/>on the same target<br/>extends it
    Done --> Empty: key press,<br/>resize, or clear
```

> *A single click never produces copied text: only a drag, a double or triple click, or an extension<sup>G8</sup> does.*

A single press already records a one-cell<sup>G3</sup> selection as a placeholder: `selection()` returns it, but `selected_text` returns `None` for it, and the documented rule is that an app skips the highlight in that case. A drag that returns to its starting cell stays a drag and copies that one character.

On release the text is returned as `Copy` for the app to put on its clipboard. Blank-only text is dropped. Two settings control what follows: whether release copies at all, and whether the highlight stays after a copy.

A finished selection survives losing terminal focus. A key press or a resize clears it unless a setting says otherwise. New output in a pane<sup>G16</sup> does not clear it (§12).

### 6.3 Double, triple and Shift or Alt clicks grow a selection from where it started

A second press within 500 ms and one cell<sup>G3</sup> of the first selects a word, and a third selects the logical line<sup> G13</sup>; the count then restarts. Word characters are letters, digits and a configurable set of punctuation whose default keeps paths and URLs whole, so `file.rs:12` is one word.

The selection keeps the character, word or line first pressed on as its **anchor<sup>G2</sup>**, and every later position is expanded to the same kind of unit and joined to it:

**File: `crates/ratatui-mouse/src/controller/select.rs`**

```rust {6,7,8}
impl<T: Clone + PartialEq> MouseController<T> {
    ...
    pub(super) fn continue_selection<S: SurfaceSet<T>>(...) -> MouseOutcome<T> {
        ...
        let point = ContentPoint::from_screen_position(position, area, surface.origin());
        selection.range = selection
            .anchor
            .union(self.expand_point(surface, point, selection.unit));
        ...
    }
}
```

Take three rows that are one soft-wrapped line: `soft wrap `, `over three `, `rows`. Double-clicking `wrap` sets the anchor<sup>G2</sup> to that word on the first row. Dragging onto the `h` of `three` expands that cell<sup>G3</sup> to the word `three` and joins the two, which selects from `w` to the last `e`. The copied text is `wrap over three`, with no newline. Dragging back above the anchor still includes `wrap`.

Extension<sup>G8</sup> with Shift or Alt reuses the same anchor<sup>G2</sup> and unit, so repeated extensions never drift.

## 7. Scrolling and redraws run on times the app supplies

This strand<sup>G25</sup> is what happens while a selection is being dragged and the wanted text is off screen. The crate starts no thread and reads no clock: the app passes `now`, waits no longer than `next_deadline()`, and calls `tick` on every loop pass.

### 7.1 A wheel turn during a drag follows the drag, and otherwise follows the area under the pointer

A wheel notch is three rows by default, in the direction the terminal reports. What it does depends on the moment:

- **During a selection drag** it scrolls the owner's<sup>G15</sup> text and moves the selection's end to whatever is now under the pointer.
- **During a forwarded<sup>G9</sup> gesture<sup>G10</sup>** it is forwarded with the request stored at the press.
- **Otherwise** it follows the pane<sup>G16</sup> routing table in §5.2, or is reported as `Wheel` for the target<sup>G27</sup> under the pointer, which need not be the focused one.

### 7.2 Dragging past a pane's edge scrolls on a timer, not on drag events

A drag outside the pane<sup>G16</sup> does not scroll by itself. It records where the pointer is and schedules a step; `tick` performs the step. A terminal sends nothing while the pointer is held still, so scrolling tied to drag events would stop there.

**File: `crates/ratatui-mouse/src/controller/timing.rs`**

```rust {5,6,10}
impl<T: Clone + PartialEq> MouseController<T> {
    ...
    fn scroll_edge<S: SurfaceSet<T>>(...) -> MouseOutcome<T> {
        ...
        let maximum = i32::from(self.settings.auto_scroll_max_rows);
        let rows = clamped.overshoot_rows.clamp(-maximum, maximum);
        ...
        let movement = surface.scroll_by(rows);
        ...
        if movement == rows {
            self.timing.edge = now
                .checked_add(self.settings.auto_scroll_interval)
                .map(|deadline| EdgeScroll { deadline, ..edge });
        }
        ...
    }
}
```

The step size is how far the pointer is past the edge. With the pointer four rows below a pane<sup>G16</sup>, each step scrolls four rows; thirty rows below, it scrolls the maximum of ten. Steps are 60 ms apart, measured from the tick that ran, so a late loop does not replay missed steps. A scroll that moves less than asked has reached the end of the text, and no further step is scheduled until the pointer drags again.

### 7.3 The crate asks for at most one redraw per 16 ms by default

A drag can produce events far faster than a screen needs drawing. When the selection or the select-mode cursor changes, the first report sets `is_redraw_due`; further changes within 16 ms are remembered and delivered by a later event or `tick`. `next_deadline()` returns the earlier of that moment and the next scroll step. Entering select mode<sup> G22</sup> is the one exception to the limit: that call is given no time, so it asks for a redraw at once. The flag covers only the crate's own visible changes: the app still decides when its focus or content change needs a frame.

## 8. Keyboard select mode reaches every selection the mouse can make

This strand<sup>G25</sup> exists because some terminals (§1) keep a drag for their own selection, so the app never receives it. An app binds its own command to `enter_select_mode`, which places a cursor on the last visible row of a pane<sup>G16</sup>.

```mermaid
stateDiagram-v2
    state "Off" as Off
    state "Cursor moving, nothing extending" as Moving
    state "Extending a selection with the cursor" as Extending

    Off --> Moving: app command<br/>calls<br/>enter_select_mode
    Moving --> Extending: v, Space, V, or W
    Extending --> Moving: same toggle again, or Esc to clear
    Extending --> Off: y or Enter copies
    Moving --> Off: Esc or q with<br/>no selection,<br/>or y or Enter
```

> *Esc takes two presses to leave when something is selected: the first clears, the second exits.*

| Keys | Action |
| --- | --- |
| h j k l, arrows | Move by character or row |
| w, b | Next or previous word |
| 0 or Home, $ or End | Start or end of the logical line<sup> G13</sup> |
| Ctrl+U, Ctrl+D, PageUp, PageDown | Half or full page |
| g, G | First or last row, including history<sup>G21</sup> |
| v or Space, V | Extend<sup>G8</sup> by character or by line |
| W | Select the word under the cursor |
| y or Enter | Copy and leave |
| Esc or q | Clear, then leave |

Key handling is split into a pure mapping from key to `SelectionCommand` and the controller applying a command, so an app can turn off the built-in map and bind its own keys through `apply_command`.

**While the mode is on, every key press is consumed**, bound or not, so no keystroke reaches the program in the pane<sup>G16</sup>. Pressing the mouse on the same pane selects even if its program asked for the mouse. Pressing on another target<sup>G27</sup> leaves the mode; a press outside every target clears the selection but leaves the mode on.

One detail differs from mouse selection: the cursor needs to know where a soft-wrapped row ends, including trailing blanks that copying would trim. The controller takes that from the registered rectangle's width, so the app must register the same rectangle it wrapped the text to.

## 9. An example program logs what it does, so test runners can check the crate in real terminals

This strand<sup>G25</sup> is independent of the library's design; it is how the claims above are checked where unit tests cannot reach.

### 9.1 `mouse_lab` logs what it received and what the crate decided

`mouse_lab` is an example program with two panes<sup>G16</sup>: fixed app-held rows on the left and a `vt100` emulator<sup>G28</sup> fed a script on the right. It has no clipboard and no child process. `Copy` text and `Forward` bytes go only to a log with one JSON record per line, covering each input event and its report, each `tick` that did something, selection changes, the layout of each drawn frame, deadlines, and the setup and teardown bytes. Each record is written in a single write, because a slow log delays the next input read and can split a double click into two single clicks.

The xterm.js and iTerm2 rigs<sup>G20</sup> aim the pointer from the logged rectangles. They assert on the log, the terminal's modes and, where the terminal makes its own selection, the text it selected, never on pixels. To know that an action has been fully processed, including when the expected result is that nothing happened, they send F2 afterwards and wait for that key and its report to appear. The Orca rig sends only keys, and waits for the `Copy` record instead.

```mermaid
flowchart TD
    Rig["Rig: xterm.js harness or iTerm2 in a VM"]
    Host["Terminal, with or without tmux"]
    Lab["mouse_lab running the crate"]
    Log["JSON lines log: events, reports, selection, layout, bytes"]

    Rig -->|"sends pointer and key input, then F2"| Host
    Host -->|"delivers what it does not keep for itself"| Lab
    Lab -->|"appends one record per line"| Log
    Log -->|"rig waits for F2, then asserts on records before it"| Rig
```

> *The rigs<sup>G20</sup> check outcomes and exact bytes from the log, so a gesture<sup>G10</sup> the host<sup>G12</sup> keeps for itself shows up as records that are absent.*

### 9.2 Where the fourteen scenarios run

The scenarios, named X1 to X14, cover setup and teardown, panic cleanup, ignored hover, click ownership, exact copied text, selection through history<sup>G21</sup>, wheel behavior, forwarded<sup>G9</sup> bytes, modifiers, keyboard-only copy, and whether rapid right and Control clicks arrive with their button and modifiers.

| Host | What runs | In CI |
| --- | --- | --- |
| xterm.js in headless Chromium | X1 to X14 on macOS, Linux and Windows | Yes |
| The same through tmux, stock and full configuration | X1 to X14 on macOS and Linux | Yes |
| Orca | X1 and X13, keyboard only | No: needs Orca |
| iTerm2 in a macOS virtual machine | X1 to X14, alone and in tmux | No: needs nested virtualization |

With its default settings tmux still delivers mouse events to an app that asks for them, and the tmux runs require it. That holds even in tmux 3.3a, whose own `mouse` option is off by default; tmux 3.8 turns it on by default.

CI also gains feature checks on macOS and Windows, which Linux already ran (no features, each feature alone, all of them), and a build and test on the current stable Rust on Linux.

### 9.3 Three races the rigs have to close

- **In the virtual machine, a click can arrive before the modifier key held for it.** Keyboard and pointer are separate devices. The iTerm2 runner presses the key, sends the click only once the guest<sup>G11</sup> reports the key down, and releases the key only after seeing the gesture<sup>G10</sup> take effect, such as the guest counting the button release.
- **A mouse button held down is lost between separate VNC commands.** Separate VNC commands each start with no buttons held, so one connection stays open for the whole session and releases anything held when it closes.
- **tmux can drop what the program in a pane<sup> G17</sup> writes.** While a redraw is pending, tmux discards escape sequences<sup> G7</sup> the program asks it to pass to the outer terminal, and when its client exits it discards unwritten output. The xterm.js runner lets the program start only after tmux has finished redrawing, and keeps the pane<sup>G16</sup> open until the outer terminal shows a final marker line.

### 9.4 Also in this branch

- `skills-lock.json` and the agent definition files under `.claude/agents/` are updated.
- `AGENTS.md` names `/review-prep` as the review preparation step.
- `docs/plans/2026-11-22_m1-dif-mouse-adoption.md` queues the three steps by which the `dif` app replaces its own mouse code with this crate. That work happens in the `AvandarLabs/avandar` repository and is not part of this branch.
- A backlog task, ATK-15, records a possible timing race, never reproduced, in the iTerm2 runner's clipboard checks under `tmux -CC`, the tmux mode that iTerm2 displays as native windows.
- The existing xterm.js scenario and unit test files, the runner tests under `rig/probe/tests/` and three iTerm2 driver modules are also split into smaller files.

## 10. Interface changes

The library draws nothing by itself, so the only new screen is `mouse_lab`. Image captures are omitted because only this Markdown file is published.

```text
mouse_lab | focus: left | mouse: 0 | alternate: false          (A)
┌left────────────────────┐ ┌right───────────────────┐
│alpha                   │ │right history 000 U+754C│
│beta                    │ │right history 001 U+754C│
│gamma                   │ │right history 002 U+754C│
│file.rs:12              │ │...                     │
│U+4E2D U+6587 wide cells│ │                        │
│soft wrap               │ │                        │
│over three              │ │                        │
│rows                    │ │                        │
Tab focus | s select | m mouse | a alt | PgUp/Dn scroll | q ...   (B)

A  header: focused pane; the right pane's mouse request (0 none,
   1 clicks, 2 clicks and drags, 3 clicks in the older default
   encoding); whether it is on the alternate screen
B  key help
U+nnnn  stands for the wide character at that Unicode code point,
   which fills two cells on screen
```

The column between the panes<sup>G16</sup> is a divider target<sup>G27</sup> that reports drags and resizes nothing.

## 11. Decisions

The reversal conditions for the event loop, hover reporting, teardown, button press, text position, clock and test assertion decisions are the walkthrough author's judgment; the project docs do not record them.

- **The app keeps its event loop, clock and I/O, and the crate only reports what to do.** A framework that owns<sup>G15</sup> the loop was rejected because the toolkit is meant to be adopted part by part into existing apps. An adoption that could not supply ticks or borrowed text without duplicating state would reopen it.
- **The crate never enables hover reporting.** Using crossterm's `EnableMouseCapture` on macOS and Linux was rejected because it sets mode 1003 and takes the terminal's own hover handling. A feature that needs pointer movement with no button down would reverse it.
- **Teardown resets every mouse mode<sup> G29</sup> and coordinate format.** Resetting only the three modes setup writes was rejected because the wider list also clears what a faulty earlier setup left behind. A terminal that misbehaves on one of those resets would reverse it.
- **The button press fixes which screen area handles the whole drag, and whether a pane's<sup>G16</sup> program receives it.** Deciding per event was rejected because a program could receive half a gesture<sup>G10</sup> (§5.2). A host<sup>G12</sup> that only reports modifiers after the press would reopen it.
- **Shift and Alt both select instead of forwarding<sup>G9</sup>.** Shift alone was rejected because xterm.js on Linux and Windows keeps Shift for its own selection; measurements showed Alt arrives there. The cost is that, by default, a press or wheel turn with Alt held never reaches a pane's<sup>G16</sup> program. `docs/testing.md` records a passing Windows run of `mouse_lab`, although the matching entry in `docs/decisions.md` still says that run is owed.
- **Every app with a selectable pane<sup>G16</sup> offers keyboard select mode<sup> G22</sup>.** Relying on a second modifier was rejected because iTerm2 keeps Option and tmux 3.8 drops Alt-drag movement. No measurement would remove the keyboard path.
- **A selection records positions in the text, not on the screen.** Screen coordinates were rejected because scrolling would move the highlight off the chosen text. A need to select a fixed region of the screen, whatever text scrolls through it, would reverse it.
- **The crate reads no clock: the app passes the current time to it.** A library thread or clock was rejected: with the app passing the time, tests can set exact times, and the app keeps one loop. An app that cannot wake at a deadline would reopen it.
- **The crate never flips the wheel direction.** Correcting for macOS natural scrolling was rejected because iTerm2 receives the direction with that preference already applied. A terminal measured to disagree with the system preference would reverse it.
- **iTerm2's Option and Option+Command drags stay with iTerm2.** Claiming them was rejected because no app event is delivered for them. A change in what iTerm2 intercepts would reopen it.
- **The crate does not clear a selection when a pane<sup>G16</sup> prints.** Clearing it was rejected because apps differ on what they want, and the crate does not see pane output. Several apps settling on the same rule would reverse it.
- **The crate depends on `ratatui` for now.** Depending on the smaller `ratatui-core` is deferred until just before crates.io publication, when the dependency becomes permanent. A needed type missing from `ratatui-core` would keep `ratatui`.
- **Tests assert on the example's log and terminal modes.** Comparing screenshots was rejected, and `docs/testing.md` states that no assertion compares pixels. The reason, that a screenshot cannot state which bytes or text were produced, is the walkthrough author's judgment. The gap this leaves is how the highlight looks, which was judged by a person and recorded in `docs/testing.md`. A highlight defect that the log and terminal modes cannot show would reverse it.

## 12. Deliberately not handled

- No reaction to hovering, no rectangular selection, no scrollbars, no pane<sup>G16</sup> resizing, no drag and drop between targets<sup>G27</sup>, and no clipboard.
- Only crossterm is supported, and `vt100` is the only emulator<sup>G28</sup> adapter, though the surface<sup>G26</sup> trait allows others.
- A double click selects a word within one visual row, even when the word wraps onto the next.
- Surfaces<sup>G26</sup> scroll vertically only, so horizontal wheel movement during a selection scrolls nothing.
- Once a `vt100` history<sup>G21</sup> is full, each discarded row shifts the retained text by one line, so an existing selection can then point at different text. Clearing it on output is the app's choice.
- tmux 3.8 drops Alt-drag movement and tmux 3.3a can swallow rapid right or Control presses. Both are documented limits. Select mode<sup> G22</sup> covers the lost drag; a swallowed right or Control press has no replacement in the crate, so the app needs a keyboard command for whatever that click does.
- Orca's own scroll preference is unmeasured, because its command line cannot move a pointer.
- Nothing is tagged or published, and `dif` has not adopted the crate.

## 13. Open questions

This choice is not settled. Merging this change as it is chooses the option marked "No action required".

1. **Should the example program `mouse_lab` stop highlighting the one cell<sup>G3</sup> under a plain click before release, as the documentation tells apps to?** `crates/ratatui-mouse/examples/mouse_lab/draw.rs` paints whatever `selection()` returns, while §6.2's rule is to skip it when `selected_text` returns `None`. From the code, a plain click shows a one-cell highlight until release.
   - **Recommendation:** Fix the example after merging, since it is the sample an adopting app is likely to copy and no library behavior is affected.
     - **Required after merging:** The reviewer files a task to add the `selected_text` check to `draw_pane` in `draw.rs`.
   - **Alternative:** Fix it before merging, so the published example follows the documented rule from the start.
     - **Required before merging:** The author adds that check and reruns the `mouse_lab` test scenarios.
   - **Alternative:** Leave it, treating the flash as acceptable in a test program.
     - **No action required.** The example keeps painting the placeholder.

## 14. Sources

[1] T. Dickey et al., "XTerm Control Sequences", sections on mouse tracking. https://invisible-island.net/xterm/ctlseqs/ctlseqs.html

<div style="page-break-before: always"></div>

## Appendix A. Manual testing

<small>

1. From the repository root, start `mouse_lab` in an interactive terminal. It needs no setup or data.

   ```sh
   cargo run -p ratatui-mouse --example mouse_lab --features vt100 -- --log target/mouse.jsonl
   ```

2. In a second terminal, follow the log. `Copy` text and `Forward` bytes appear only here.

   ```sh
   tail -f target/mouse.jsonl
   ```

3. Double-click `file.rs:12` in the left pane<sup>G16</sup>. Expect a `Copy` outcome with that text.
4. Triple-click the row `over three`. Expect the text:

   > soft wrap over three rows

5. Double-click `wrap`, holding the second press, and drag onto `three`. Release. Expect `wrap over three`.
6. Start a drag in the right pane<sup>G16</sup>, move below the pane and hold still. It keeps scrolling; release to copy.
7. Press `Esc`, then press `Tab` until the header shows `focus: left`. Press `s`, `g`, `j`, `j`, `j`, `W`, `y`. Expect a `Copy` of `file.rs:12` with no mouse records.
8. Press `m` once and click in the right pane<sup>G16</sup>. Expect `Forward` outcomes. Shift-click or Alt-click there instead and nothing is forwarded<sup>G9</sup>, where your terminal delivers the modifier.
9. Press `m` three more times (the header shows `mouse: 0`), press `a`, and turn the wheel over the right pane<sup>G16</sup>. Expect `Forward` outcomes carrying arrow-key bytes.
10. Press `q`. Moving the mouse afterwards prints nothing.
11. Start `mouse_lab` again and press `!`. The panic message prints on a restored terminal.
12. Run the automated layers. Each passes when it exits zero. The last three need Node.js 20 or later and these one-time installs, and the last two also need tmux.

    ```sh
    npm --prefix rig/xterm ci
    ```

    ```sh
    npx --prefix rig/xterm playwright install chromium
    ```

    Then run each layer:

    ```sh
    cargo test --workspace --all-features
    ```

    ```sh
    just xterm mouse_lab mouse
    ```

    ```sh
    just xterm-tmux stock mouse_lab mouse
    ```

    ```sh
    just xterm-tmux full mouse_lab mouse
    ```

</small>

<div style="page-break-before: always"></div>

## Appendix B. Glossary

<small>

| Term | Meaning |
| --- | --- |
| **G1** Alternate screen | The separate screen a full-screen terminal program, such as an editor, draws on. It keeps no scrolled-back history<sup>G21</sup>. |
| **G2** Anchor | The character, word or line first pressed on, which stays selected while the selection grows from it. |
| **G3** Cell | One character position in the terminal's grid. A wide character fills two. |
| **G4** Console mode | A Windows setting on the terminal's input that turns mouse input on or off without writing bytes to the screen. |
| **G5** Content coordinates (content line) | A position given as a line and column of the text, so it names the same text after the pane<sup>G16</sup> scrolls. |
| **G6** Drawing stream | The output the app writes its screen to, and on which the crate turns mouse reporting<sup> G14</sup> on and off. |
| **G7** Escape sequence (byte sequence, sequence) | A run of bytes that a terminal reads as a command or a program reads as input, not as text to show. |
| **G8** Extension (extend, extends, extensions) | Growing a finished selection by pressing again on the same area with Shift or Alt held. In select mode<sup> G22</sup>, growing a selection by moving the cursor. |
| **G9** Forward (forwarded, forwarding, forwards) | To send a mouse event on to the program running in a pane<sup>G16</sup>, instead of acting on it in the app. |
| **G10** Gesture | Everything from a mouse button going down to its release, including any drag between. |
| **G11** Guest | The operating system running inside a virtual machine. |
| **G12** Host | The terminal, or tmux, that sits between the user and the app and may keep some mouse actions for itself. |
| **G13** Logical line | A line of text as it was written, even when the screen soft-wraps it across several rows. |
| **G14** Mouse reporting | The terminal setting that makes clicks, drags and wheel turns reach the app as input. |
| **G15** Owner (owns) | The one screen area that receives every drag and the release after a button goes down on it. |
| **G16** Pane | A rectangular region of the app's screen. A terminal pane shows another program running inside it. |
| **G17** Pane program (program in a pane) | A program, such as a coding agent, running inside one of the app's panes<sup>G16</sup>. |
| **G18** Pass-through | Letting mouse events over a pane<sup>G16</sup> reach the program in it. An app can turn this off. |
| **G19** Pseudo-console (ConPTY) | The Windows layer that connects a terminal to the program running in it. |
| **G20** Rig (test runner, harness) | An automated test runner that sends real keys and mouse actions to a terminal and checks what the program received. |
| **G21** Scrollback (history, retained history) | Output that has scrolled off the top of a pane<sup>G16</sup> and is still kept, so the user can scroll back to it. |
| **G22** Select mode | Selecting text with the keyboard, using a cursor in one pane<sup>G16</sup>. While it is on, the mouse on that pane also selects. |
| **G23** Selection modifier | A key held with the mouse, Shift or Alt by default, that makes a press or wheel turn stay in the app. |
| **G24** SGR coordinates (SGR) | A format for mouse reports that writes the button and position as readable numbers, so large positions fit. |
| **G25** Strand | One of the separate parts of this change, each with its own section. |
| **G26** Surface | A source of selectable text the app lends the crate: rows the app drew, or a terminal emulator's<sup> G28</sup> screen and history<sup>G21</sup>. |
| **G27** Target | A clickable rectangle the app registers when it draws a frame, such as a pane<sup>G16</sup>, a tab or a divider. |
| **G28** Terminal emulator (emulator) | Code that reads a program's output and keeps the screen it would show, which lets an app display that program in a pane<sup> G17</sup>. |
| **G29** Tracking mode (tracking level, mouse mode) | A numbered terminal setting that chooses which mouse events are reported: presses, releases, drags or every movement. |
| **G30** Umbrella crate | The one library that re-exports the toolkit's parts, so an app can turn on only those it wants. |

</small>
