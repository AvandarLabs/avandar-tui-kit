# Restoring the terminal after a terminal app: the guard, the panic hook and the term_lab checks

<small>Prepared January 1, 2027</small>

<small>

> <table border="0">
> <tr><th colspan="2">Files</th><th colspan="2">Lines</th></tr>
> <tr><td>Changed (total)</td><td>86</td><td>Insertions (+)</td><td>8,550</td></tr>
> <tr><td>Added</td><td>75</td><td>Deletions (-)</td><td>18</td></tr>
> <tr><td>Deleted</td><td>0</td><td>Net change</td><td>+8,532</td></tr>
> </table>

</small>

## 1. Purpose

A terminal app changes the terminal it runs in: keys arrive one at a time without being echoed, the app draws on a screen of its own, the cursor is hidden, and a paste or a mouse click arrives as an event. The app has to change all of it back. When it does not, for example because it panicked, or because the third of five changes failed at startup, the user is left at a shell that does not show what they type, or that prints garbage on every click. An app also has harder cases: it starts an editor in the same terminal, a background thread panics while the screen is in use, or it draws on standard error so that `app > file` keeps the result clean. The libraries an app already uses cover a simple full-screen setup, not these cases.

This change:

- Adds the unpublished crate `avandar-tui-term`, which switches the terminal into an app's modes<sup>G25</sup> and back, also after a setup that failed halfway (§4).
- Restores the terminal on a panic of the thread that has it, and keeps other threads' panics for the app to report (§5).
- Lets an app draw on standard output, standard error or the controlling terminal<sup> G11</sup>, and read what the environment variables say about the terminal (§6).
- Adds `term_lab`, an example program with shared checks for xterm.js, tmux, Orca<sup>G28</sup>, iTerm2 and Windows (§7).
- Fixes one way a test program under tmux got no reply when it asked for the terminal's colors, and leaves the wider problem open (§8).

No app uses the crate yet, and nothing is published.

## 2. Background technical context

```text
crates/
├── avandar-tui-term/   (new)
└── ratatui-mouse/
rig/
├── iterm2/             (changed)
├── orca/               (changed)
├── probe/
└── xterm/              (changed)
```

<small>

| Unit | What it is |
| --- | --- |
| `avandar-tui-term` | The toolkit's crate for borrowing the terminal: it holds the guard<sup>G20</sup>, the panic hook<sup> G35</sup> and the choice of output. An app calls it, and this change adds it with an example program, `term_lab`. |
| `ratatui-mouse` | The toolkit's existing crate for mouse support in ratatui apps. The new crate's optional mouse step<sup>G43</sup> calls it to turn mouse reporting on and off. |
| `iterm2` | The test driver<sup>G13</sup> that runs example programs in iTerm2, a macOS terminal app, inside a macOS virtual machine. This change adds the `term_lab` runs to it. |
| `orca` | The test driver<sup>G13</sup> that runs example programs in Orca's<sup>G28</sup> built-in terminals. This change adds the `term_lab` runs to it, and the color gate<sup> G8</sup> of §8 that runs before a program under tmux. |
| `probe` | The test program that asks a terminal what it supports, including its colors, and reports the answers. It is the capability probe<sup> G37</sup> of §8. |
| `xterm` | The test harness that runs example programs in xterm.js, the terminal emulator inside Orca<sup>G28</sup> and VS Code. The Orca and iTerm2 test drivers<sup>G13</sup> reuse its JavaScript, including the `term_lab` checks. |

</small>

## 3. Shape of the solution

This section shows the moving parts of the new crate and how they reach the terminal; the sections after it take them one at a time.

An app holds a `TerminalGuard`. Creating the guard<sup>G20</sup> takes a list of **steps<sup>G43</sup>**, one for each change to the terminal, and restoring undoes them in the exact reverse order. The app also installs a panic hook<sup> G35</sup> once. The hook and every guard share one piece of state in the process, which records the steps in force<sup> G21</sup> and which thread has the terminal.

```mermaid
flowchart TD
  app["The app"]
  guard["guard: takes terminal modes and gives them back"]
  hook["panic: the hook that knows which thread has the terminal"]
  active["guard/active.rs: every guard's steps, and which thread has the terminal"]
  ops["guard/operations.rs: one write or system call for each step"]
  screen["screen: a writer for stdout, stderr or the controlling terminal"]
  terminal["The terminal"]
  app -->|"enter, restore, resume"| guard
  app -->|"installs once"| hook
  guard -->|"registers its steps"| active
  hook -->|"reads which thread has the terminal, undoes steps"| active
  active -->|"takes and undoes"| ops
  ops -->|"writes mode sequences"| screen
  screen --> terminal
```

> *The guard<sup>G20</sup> and the panic hook<sup> G35</sup> reach the terminal through the same shared state, so a step<sup>G43</sup> undone by one is not undone again by the other. Not every step is a write: raw mode<sup> G39</sup>, and on Windows the mouse, are system calls.*
>
> **Diagram key**
>
> | | |
> | --- | --- |
> | **enter, restore, resume** | The guard's<sup>G20</sup> calls that take the steps<sup>G43</sup>, undo them and take them again. |

The crate is a set of parts the app calls. None of them runs the event loop, draws, reads a key or starts a thread. Three smaller modules sit beside the guard<sup>G20</sup>: `keyboard` has a pair of functions for each of the keyboard, paste and focus modes<sup>G25</sup>, one that turns it on and one that turns it off; the guard calls the paste and focus ones and writes the keyboard flags<sup> G22</sup> itself; `environment` takes a snapshot of what the environment variables say about the terminal; `error` holds the one error type. A private `char_boundary` helper cuts text without splitting a character, and the crate stores nothing on disk. The only Cargo feature, `mouse`, adds a step<sup>G43</sup> that turns mouse reporting on through the `ratatui-mouse` crate.

## 4. The guard changes the terminal in a fixed order and undoes every change

This section covers what happens between an app's startup and its exit, when nothing panics.

### 4.1 An app starts from one of two presets and adds or removes steps

**File: `crates/avandar-tui-term/src/guard/plan.rs`**

```rust
pub(super) const STEP_ORDER: &[TerminalStep] = &[
    TerminalStep::RawMode,
    TerminalStep::AlternateScreen,
    TerminalStep::HiddenCursor,
    TerminalStep::Paste,
    TerminalStep::Focus,
    TerminalStep::KeyboardFlags,
    #[cfg(feature = "mouse")]
    TerminalStep::Mouse,
    TerminalStep::App,
];
```

Steps<sup>G43</sup> are turned on from top to bottom and undone from bottom to top; `App` is a step the app supplies itself (§4.5). Keyboard flags<sup> G22</sup> (a setting that makes keys such as Esc and Alt distinguishable) are kept on a stack that the main screen and the alternate screen<sup> G1</sup> each have for themselves [1], so the guard<sup>G20</sup> removes them before it leaves the alternate screen. On Windows, crossterm saves the console's input mode<sup> G10</sup> the first time mouse input starts in the process, and stopping mouse input writes that mode<sup>G25</sup> back. With raw mode<sup> G39</sup> already on, the saved mode is a raw one, so raw mode has to be undone after the mouse.

`TerminalSettings::full_screen()` holds raw mode<sup> G39</sup>, the alternate screen<sup> G1</sup>, a hidden cursor and whole pastes<sup> G48</sup>. `TerminalSettings::inline_prompt()` holds raw mode and whole pastes, for a prompt on the lines the shell is already using. The type has no `Default`, because choosing the full screen by accident would clear the user's screen.

A platform can leave a step<sup>G43</sup> out. The differences are data (`UNIX_RULES` and `WINDOWS_RULES` in `plan.rs`), so tests on any machine check both. On Windows the guard<sup>G20</sup> skips whole pastes<sup> G48</sup> and keyboard flags<sup> G22</sup>, which the platform does not support, and focus events<sup> G16</sup>, which Windows always reports. The guard's `report()` lists which steps are on and which were skipped, with the reason. If writing the keyboard flags fails, they are also listed as skipped and the app still starts. A terminal that ignores the flags is not noticed, because the guard never asks (§4.4): the report then lists them as on.

### 4.2 The guard records a change before writing it, so a half-written change is undone too

A write that fails may already have reached the terminal in part. The guard<sup>G20</sup> therefore records a step<sup>G43</sup> as on before writing it, and a failed setup undoes that step along with the earlier ones.

**File: `crates/avandar-tui-term/src/guard/session.rs`**

```rust {4-7,9-11}
impl Session {
    ...
    fn take_step(&mut self, step: TerminalStep) -> io::Result<()> {
        let is_armed_early = self.rules.is_armed_early(step);
        if is_armed_early {
            self.active_steps.push(step);
        }
        self.operations.take(step, &self.settings)?;
        if !is_armed_early {
            self.active_steps.push(step);
        }
        self.is_cursor_due = true;
        Ok(())
    }
    ...
}
```

There are two exceptions, where undoing something that was never done causes damage. One pop too many of the keyboard flags<sup> G22</sup> removes an entry that belongs to whoever started the app. On Windows, turning the mouse off without having turned it on is an error. Those steps<sup>G43</sup> count only once their write succeeded.

Take a full screen with focus events<sup> G16</sup> and keyboard flags<sup> G22</sup> on macOS or Linux, where writing the focus sequence fails:

| Moment | Steps in force | Written |
| --- | --- | --- |
| Before the focus step<sup>G43</sup> | raw mode<sup> G39</sup>, alternate screen<sup> G1</sup>, hidden cursor, paste | `?1049h`, `?25l`, `?2004h` |
| Focus write fails | the same, and focus | possibly part of `?1004h` |
| Rollback | none | `?1004l`, `?2004l`, `?25h`, `?1049l`, then raw mode<sup> G39</sup> off |

Keyboard flags<sup> G22</sup> were never pushed, so nothing is popped. `enter` returns `TermError::Enter`, which names focus as the failed step<sup>G43</sup> and lists any step the rollback could not undo. The guard<sup>G20</sup> object exists before the first step is taken, so even a writer that panics during setup leaves something whose drop undoes the earlier steps.

A keyboard push or pop counts as done once the writer has accepted the whole sequence, even if flushing it then fails:

**File: `crates/avandar-tui-term/src/guard/operations.rs`**

```rust {3}
fn write_flags(writer: &mut impl Write, command: impl Command) -> io::Result<()> {
    writer.queue(command)?;
    let _ = writer.flush();
    Ok(())
}
```

A buffered writer keeps the accepted bytes and sends them later. Treating the push as not written would leave the flags set for the shell, and treating a pop as not written would pop a second entry. The cost is that this flush error may never surface, and `report()` can list flags that are still in the writer's buffer.

### 4.3 Restoring tries every step and keeps the ones that failed for a later try

`restore()` walks `STEP_ORDER` backwards, undoes each step<sup>G43</sup> in force<sup> G21</sup>, and collects the failures instead of stopping at the first. A step that failed stays in force, so the next `restore()`, or the drop<sup> G14</sup>, tries only those again. The cursor is shown whether or not the guard<sup>G20</sup> hid it, because ratatui hides it while drawing.

**File: `crates/avandar-tui-term/src/guard/session.rs`**

```rust {4,11-16}
impl Session {
    ...
    fn undo_step(&mut self, step: TerminalStep) -> io::Result<()> {
        self.rearm_raw_mode_before(step);
        let result = self.operations.undo(step, &self.settings);
        if result.is_ok() {
            self.active_steps.retain(|&active_step| active_step != step);
            if step == TerminalStep::HiddenCursor {
                self.is_cursor_due = false;
            }
            if step == TerminalStep::AlternateScreen {
                // Flags whose pop failed belong to the screen just left. A
                // later pop would take an entry from the main screen.
                self.active_steps
                    .retain(|&active_step| active_step != TerminalStep::KeyboardFlags);
            }
        } else if !self.is_active(step) {
            self.active_steps.push(step);
        }
        result
    }
    ...
}
```

Two cases break the plain "try it again later" rule:

- **If removing the keyboard flags<sup> G22</sup> fails, the guard<sup>G20</sup> stops retrying once it has left the alternate screen<sup> G1</sup>.** If the pop fails and leaving the screen works, `restore()` reports the flags, and a second call writes nothing: a pop now would take an entry from the main screen's stack. While the alternate screen is still on, the pop is retried.
- **On Windows, retrying the mouse step<sup>G43</sup> or the app's own step turns raw mode<sup> G39</sup> off a second time, because the retry may turn it back on.** Suppose the app's own step fails to undo on the first `restore()`, and raw mode is undone after it. On the second call, undoing the app's step may write back a console mode<sup> G10</sup> saved while raw. `rearm_raw_mode_before` therefore marks raw mode as in force<sup> G21</sup> again before that try, and since raw mode is last in the reverse order, the same pass undoes it, whether the retry succeeded or not. A guard<sup>G20</sup> that never took raw mode leaves it alone.

Dropping the guard<sup>G20</sup> also does something `restore()` does not: if undoing a step<sup>G43</sup> panics, the remaining steps are still undone, and the first panic is passed on afterwards unless the thread is already panicking.

### 4.4 Only one guard can hold the terminal at a time, even a guard that has turned nothing on

A guard<sup>G20</sup> is in one of these states:

```mermaid
stateDiagram-v2
  state "Held: the app has the terminal" as Held
  state "Held: an undo failed" as Stuck
  state "Not held: restored" as Idle
  [*] --> Held: enter
  Held --> Idle: every undo works
  Held --> Stuck: an undo fails
  Stuck --> Idle: a later restore undoes the rest
  Stuck --> Held: resume turns the undone steps on again
  Idle --> Held: resume takes the steps again
```

> *`restore`, the drop<sup> G14</sup> and the panic hook<sup> G35</sup> all move a guard<sup>G20</sup> out of Held. Only `enter` and `resume` move one into it, and both are refused while a different guard is in either Held state. One failed undo does not keep the terminal held: removing the keyboard flags<sup> G22</sup>, once the guard has left the alternate screen<sup> G1</sup> (§4.3).*
>
> **Diagram key**
>
> | | |
> | --- | --- |
> | **enter** | The call that creates a guard<sup>G20</sup> and takes its steps<sup>G43</sup>. |

Around a program the app starts, such as an editor, the app calls `restore()`, runs the program, calls `resume()`, and then, for a full-screen app, ratatui's `Terminal::resize` with the current size, which clears the screen and makes the next `draw` write every cell. While a guard<sup>G20</sup> is restored, another may be entered, for example by a short prompt; `resume()` on the first then returns `TermError::AlreadyActive` until the second is restored.

"Held" is not the same as `is_active()`, which says whether any step<sup>G43</sup> is in force<sup> G21</sup>. A guard<sup>G20</sup> entered with no steps, or one whose only step was paste reporting<sup> G48</sup> and had it turned off, has none in force, yet it still holds the terminal: a second guard is refused, and `restore()` still shows the cursor. This is what lets `set_paste_enabled(true)` take effect at once on such a guard. On a restored guard the same call writes nothing and is remembered for `resume()`.

The guard<sup>G20</sup> never asks the terminal a question. An answer would arrive on the same input as the user's keys, and reading it could take the next key with it.

`TerminalGuard::inactive()` returns a guard<sup>G20</sup> that never holds anything, for an app's own tests.

### 4.5 An app adds a mode of its own as two plain functions

`with_app_step(enter, leave)` adds one step<sup>G43</sup> of the app's own. The guard<sup>G20</sup> calls `enter` last, so `enter` may rely on the steps the guard took. On restore or rollback the guard calls `leave` before undoing the other steps. A `leave` that failed is tried again later, when some or all of those steps may already be undone, so `leave` must not need them. The halves are function pointers and not closures, because `leave` can run inside the panic hook<sup> G35</sup>: a closure could capture something that is locked or half changed at that moment. `leave` has to be safe to run twice and after an `enter` that did not finish, and must not panic or wait for a lock. An app that sets up the mouse itself does it here and leaves the mouse step out.

## 5. A panic restores the terminal only when it happens on the thread that has it

This section follows §4 into the failure that skips `restore()`.

Rust runs the panic hook<sup> G35</sup> on the thread that panicked, before `catch_unwind` or a thread's `join` turns the panic into a value. A hook that restored on every panic would take a live screen away for a background panic<sup> G3</sup> the app is about to handle. The owner thread<sup> G32</sup> is the one that called `enter` or `resume`.

| Guard | Thread that panicked | What the hook does |
| --- | --- | --- |
| Held | The owner | Restores, then calls the previous hook<sup> G36</sup> |
| Held | Any other | Calls the previous hook<sup> G36</sup>, then keeps a `BackgroundPanic` |
| None held | Any | Calls the previous hook<sup> G36</sup> |

**File: `crates/avandar-tui-term/src/panic/response.rs`**

```rust {4-5,8-9}
pub(super) fn run_hook(info: &PanicHookInfo<'_>, previous_hook: &dyn Fn(&PanicHookInfo<'_>)) {
    match choose_response(active::find_owner(), thread::current().id()) {
        PanicResponse::Restore => {
            active::try_undo_active_steps();
            previous_hook(info);
        }
        PanicResponse::Record => {
            previous_hook(info);
            active::keep_background_panic(BackgroundPanic::from_hook_info(info));
        }
        PanicResponse::Nothing => previous_hook(info),
    }
}
```

For the owner, restoring comes first, so the message and any log the app's hook writes appear on the normal screen. That is why an app calls `install_panic_hook()` after its own hooks and before entering the guard<sup>G20</sup>.

An interface that runs on another thread than the one holding the guard<sup>G20</sup> calls `claim_terminal_for_current_thread()`; without the claim<sup>G6</sup>, its panic counts as a background one, and the terminal comes back only when the app restores or drops the guard. With a current-thread async runtime the opposite happens: a spawned task runs on the interface's thread, so its panic restores even if the runtime catches it. The app checks `is_active()` and calls `resume()`.

An app that calls `ratatui::init` already has ratatui's own panic hook<sup> G35</sup>, which restores for a panic on any thread and stays installed. A process uses either that or this guard<sup>G20</sup>, not both.

### 5.1 The app is told about a background panic only after its text has been printed

```mermaid
sequenceDiagram
  participant W as Background thread
  participant H as Panic hook
  participant A as App loop
  W->>H: panic
  Note over H: run the previous hook,<br/>which may print<br/>into the frame
  Note over H: queue a BackgroundPanic
  A->>H: take_background_panics()
  H-->>A: the record
  Note over A: Terminal::resize<br/>clears the screen,<br/>the next draw<br/>writes every cell
```

> *The record is queued after the previous hook<sup> G36</sup> returns, so the repaint it triggers cannot happen before the text has been printed.*
>
> **Diagram key**
>
> | | |
> | --- | --- |
> | **panic** | A panic on the background thread, for which Rust calls the panic hook<sup> G35</sup>. |
> | **BackgroundPanic** | The record the crate keeps of that panic. |
> | **take_background_panics()** | The call by which the app collects the records. |

Rust's default hook prints to standard error at once, which can put the panic's text in the middle of the app's frame<sup>G17</sup>. ratatui does not know about that text, so an ordinary redraw leaves it there. The app collects the records on the next turn of its event loop and tells the user in its own way. A full-screen app also calls `Terminal::resize` with the current size, which clears the screen and makes the next `draw` write every cell, without asking for the cursor's position.

Because the record is queued only after the previous hook<sup> G36</sup> returns, a slow hook delays its own record, one that never returns leaves none, and two concurrent panics can be queued in the other order. At most 16 records are kept, each with at most 4,096 bytes of the message. `Display` and `Debug` of a record do not show the message, which can quote anything; the app reads the `message` field when it wants it.

### 5.2 The panic hook never waits for the lock on the guard's list of changes

The shared state has two locks in `guard/active.rs`. One covers the steps<sup>G43</sup> of every guard<sup>G20</sup>, and terminal writes and the app's own step run under it. The other covers the owner and the kept records, and nothing writes to a terminal or runs app code under it. A panicking thread can therefore always learn whether it is the owner. To undo steps, the hook only tries the first lock.

That lock can be busy during an owner's panic for two reasons. The panic may come from the guard's<sup>G20</sup> own work on the same thread: waiting would deadlock, and returning lets the stack unwind so the guard's drop<sup> G14</sup> undoes the steps<sup>G43</sup>. Or a different thread may be inside a short call such as `is_active()` at that instant. In both cases nothing is restored before the message prints, and with `panic = "abort"`, where no stack unwinds and no drop runs, the terminal stays borrowed.

## 6. The app chooses where it draws, and reads the environment once

This section covers two choices made around the guard<sup>G20</sup>, where the app draws and what it learns from the environment; neither depends on the order of the steps<sup>G43</sup>.

`ScreenChoice` names one of three outputs, and `TerminalOutput` is a writer for it:

| Choice | macOS and Linux | Windows | Typical use |
| --- | --- | --- | --- |
| `Stdout` | A duplicate of the stream | The standard library's handle, flushed after each write | A plain full-screen app |
| `Stderr` | A duplicate of the stream | The standard library's handle | An app that prints a result on standard output |
| `ControllingTerminal` | `/dev/tty` | `CONOUT$`, the console's screen buffer | An app with all its streams redirected |

On macOS and Linux the writer is a plain file, because the standard library's handle for standard output holds back a line that has not ended. Keys need no choice of their own: on macOS and Linux crossterm reads standard input when it is a terminal and the controlling terminal<sup> G11</sup> otherwise, and on Windows it always reads the console.

On Windows, a file handle to `CONOUT$` would pass bytes through the console's code page and garble text outside ASCII, so `screen/windows.rs` writes UTF-16 through the `crossterm_winapi` crate. That call takes whole characters, so `screen/whole_text.rs` holds back a character split across two writes until the rest arrives: writing the first two bytes of the CJK character U+754C (`界`) sends nothing, and writing the third sends the character.

`TerminalGuard::enter` refuses an output that is a file or a pipe with `TermError::NoTerminal`, which an app usually treats as "not interactive". `enter_with` takes a writer the app made and does not check it.

`TerminalEnvironment::detect()` records the host system (with WSL told apart from Linux), `TERM`, `TERM_PROGRAM` and `TERM_PROGRAM_VERSION`, whether tmux, SSH, `NO_COLOR` and a display server are present, and which standard streams are terminals. An empty variable counts as absent. The guard<sup>G20</sup> does not decide anything from it. Its `Debug` output shows only whether the three text values are set.

The crate puts no typed or pasted text, panic message or environment value into its errors. An app's writer or step<sup>G43</sup> can put its own text into the errors it returns: `Debug` and `source()` of a `TermError` expose them, and the reason for a refused keyboard push keeps the writer's message, so an app keeps private text out of the errors it creates.

## 7. `term_lab` checks that a real terminal is left as it was found

This section is about the evidence for §4 to §6: unit tests run the guard<sup>G20</sup> over a terminal that only records, and `term_lab` runs it in real ones.

### 7.1 Each run compares the terminal's line settings before and after, and checks that no mode is left on

The lab draws a screen full of one-cell and two-cell characters (wireframe in §9), and does one thing per key: `q` quits, `e` returns an error, `!` panics, `t` panics on another thread in the middle of a frame<sup>G17</sup>, `s` runs another program, and `p` switches whole pastes<sup> G48</sup>. Options choose which output it draws on, leave steps<sup>G43</sup> out, and make a write or the app's step fail.

With `--supervise` the lab runs itself as a child in the same terminal, and the two processes write one log:

1. The supervisor<sup>G45</sup> records the terminal's line settings<sup> G24</sup> (whether typed text is echoed and read by line).
2. The child enters the guard<sup>G20</sup>, runs, and ends in the way the scenario<sup>G41</sup> asks.
3. The supervisor<sup>G45</sup> records the line settings<sup> G24</sup> again and, except on Windows, asks the terminal which modes<sup>G25</sup> are still on and which keyboard flags<sup> G22</sup> are set.
4. The driver<sup>G13</sup>, the script that presses the keys in that terminal (§7.2), then pastes text, clicks and changes the focus, where it can, and presses Enter. The supervisor<sup>G45</sup> logs the line it reads.

The line has to equal the pasted text exactly, because paste, mouse or focus reporting left on adds bytes to it. The modes<sup>G25</sup> are checked to be off, not compared with an earlier answer, because the supervisor<sup>G45</sup> does not ask about them before the child starts. On Windows the console does not answer the mode questions, so the lab compares the console's input mode<sup> G10</sup>, and the xterm.js driver<sup>G13</sup> reads the modes from outside.

### 7.2 The scenarios are written once and every terminal runs the same checks

The scenarios<sup>G41</sup> are data in `rig/xterm/src/labs/term_lab/runs.mjs` and the assertions are in `checks.mjs` and `state_checks.mjs` beside it. A driver<sup>G13</sup> brings the keys, waits for the screen and collects the evidence. The waiting rule of §7.3 exists twice, in `evidence.mjs` and, for iTerm2, in Python in `rig/iterm2/driver/labs/term_scenarios/lab_session.py`; the final checks exist once.

| Driver | How it acts | What it cannot do |
| --- | --- | --- |
| xterm.js in a headless browser, alone (macOS, Linux, Windows) or with tmux (macOS, Linux) | Real key, paste, pointer and focus events<sup> G16</sup> | Nothing the scenarios<sup>G41</sup> ask, except that stock tmux<sup> G44</sup> drops focus events<sup> G16</sup> |
| Orca<sup>G28</sup> (`rig/orca`) | Sends text to a live terminal | No pointer, focus change or Shift+Enter |
| iTerm2 in a macOS virtual machine (`rig/iterm2`) | Keys and pointer over VNC; calls the JavaScript checks through `cli.mjs` | Without tmux it cannot read the screen's rows |

The 14 scenarios<sup>G41</sup> cover a clean exit, an error, a panic, a setup that fails halfway, drawing on standard error and the controlling terminal<sup> G11</sup>, the inline prompt, a child program, a background panic<sup> G3</sup>, a panic on an interface thread with and without a claim<sup>G6</sup>, the app's own step<sup>G43</sup>, the paste switch, mouse, focus and keyboard flags<sup> G22</sup>.

### 7.3 A driver reads the screen only after the frame its key caused is there

#### The Problem

A driver<sup>G13</sup> presses a key and then reads the screen. Reading at once can return the frame<sup>G17</sup> from before the key, which passes a check that says nothing about what the key did.

#### The Solution

Each look names what it waits for: a frame<sup>G17</sup> the lab drew for a given key, a repaint, or a frame drawn since a given paste switch. The lab logs every row of every frame, so the driver<sup>G13</sup> compares the screen with that frame row by row, and a look that never sees it fails the run. This does not cover iTerm2 without tmux, whose rows cannot be read: a look there waits only until the log has such a frame, which does not prove that the screen shows it. In xterm.js under tmux 3.3 the paste runs also wait until the outer terminal's<sup> G31</sup> paste mode<sup> G48</sup> matches the guard's<sup>G20</sup>, because that version changes it a moment after the pane<sup>G34</sup> does.

### 7.4 The Orca signal tests stop when the runner stops early

The Orca<sup>G28</sup> signal tests send the Orca runner a termination signal and check that it closes the Orca terminal it opened.

#### The Problem

A test of the Orca<sup>G28</sup> runner read a named pipe that a stand-in `orca` command writes to once the runner has called it. When the runner stopped before that, for example over an invalid lab file, the read never returned and the test hung.

#### The Solution

`waitForHeldCall` in `rig/orca/test/signals.test.mjs` watches for a marker file and rejects when the runner's process closes first, with its error output. `early_exit.test.mjs` runs the tests against a broken copy of the rig<sup>G46</sup> and requires a failure within ten seconds. The change also corrects two code comments that said more than the code does, one in `rig/xterm/src/lab_registry.mjs` and one in `rig/xterm/src/describe_lab.mjs`.

### 7.5 In iTerm2 runs, one process writes the shared copy of the lab's log, and clipboard text no longer uses the shared folder

#### The Problem

The virtual machine and the host exchange files through a shared folder. Log lines were lost when the supervisor<sup>G45</sup> and its child appended to one log there, and the guest could paste a clipboard file's previous content after the host had rewritten it.

#### The Solution

`term_lab` logs to the guest's own disk, and one process copies whole lines into the shared folder. A lab asks for this with `should_relay_log`, which is off by default. The exact trigger of the lost lines is unknown: the change removes the arrangement in which they were seen. Clipboard text travels base64-encoded inside the command. [`docs/testing.md`](docs/testing.md) records the measurements behind both.

## 8. Color queries under tmux can still go unanswered, which blocks the input work that comes next

This strand does not involve the guard<sup>G20</sup>, which sends no query. It is here because an existing test program, the capability probe<sup> G37</sup>, sometimes got no color answer<sup> G9</sup> under tmux (tracked as ATK-30<sup>G2</sup>), and the next piece of the crate will read such answers.

### 8.1 In Orca runs under tmux, a program starts only once tmux can answer a color query

#### The Problem

tmux answers a program's background color query<sup> G9</sup> from what the outer terminal<sup> G31</sup> reported to it. tmux 3.8 drops a query that arrives before that report, and never answers it later, so waiting longer after asking does not help.

#### The Solution

In Orca<sup>G28</sup> runs under tmux, `rig/orca/labs/support/color_gate.mjs` runs before the program. It asks for the color followed by a device query<sup> G12</sup> that is always answered, and asks again each time only the device reply comes back.

**File: `rig/orca/labs/support/color_gate.mjs`**

```javascript {6-7,13-14}
export function waitForColorAnswer(terminal, timeoutMs) {
  return new Promise((resolve, reject) => {
    ...
    terminal.onData((chunk) => {
      received += chunk;
      if (isDone || !DEVICE_REPLY_PATTERN.test(received)) return;
      if (received.includes(COLOR_REPLY_PREFIX)) {
        isDone = true;
        clearTimeout(timer);
        resolve();
        return;
      }
      received = '';
      terminal.write(COLOR_QUERY);
    });
    ...
  });
}
```

The gate is skipped under tmux 3.3, which never asks the outer terminal<sup> G31</sup> for its colors, and without a terminal.

### 8.2 Not every cause of a missing color answer is proven, so the task for it (ATK-30) stays open

The repair covers a loss that was demonstrated in Orca<sup>G28</sup>. That it explains the recorded misses is an inference, and no cause is demonstrated for the iTerm2 palette query that also went unanswered. [`docs/tmux-color-answers.md`](docs/tmux-color-answers.md) records what is known, what has to hold before the input work starts, and the procedure to get there. The task, the roadmap and the plan of that input work now say it is blocked on this.

## 9. Interface changes

No app changes, because none uses the crate yet. The new surface is the crate's public API and the laboratory's screen.

No screenshots: they are blocked, because starting a terminal was not allowed while this walkthrough was prepared. The lab's screen, as a wireframe:

```text
A  00 term_lab frame 3 é界 ─ü🦀 é界 ─ü🦀 ...
B  01  last event: Char('x') é界 ─ü🦀 é界 ─ü🦀 ...
C  02  é界 ─ü🦀 é界 ─ü🦀 é界 ─ü🦀 ...

Key: A = frame counter. B = the last event the lab read
("not a key" for a paste, click or focus change).
C = filler, repeated to the last row of the screen.
The letters A, B and C are not on the real screen.
In the filler, é is followed by U+754C (a CJK
character) and ü by U+1F980 (the crab emoji). Each
takes two cells.
```

With `--profile inline` the lab draws one line on the shell's own screen instead, such as `term_lab frame 1 last event: none`.

## 10. Decisions

- **The crate gives the app a guard<sup>G20</sup> to hold and does not run the app.** The alternative was a function that sets up the terminal, runs the app's loop and restores. The toolkit promises parts and not a framework; an app that cannot fit a guard value into its own loop would reverse this.
- **The guard's<sup>G20</sup> settings have no default value; an app picks the full-screen preset or the inline-prompt preset.** A `Default` would match the other settings types of the planned crate, but the wrong choice clears the user's screen. Apps that all turn out to want the same preset would be a reason to revisit it.
- **The guard<sup>G20</sup> records a step<sup>G43</sup> as on before writing it, so that a half-written change is undone, except for keyboard flags<sup> G22</sup> and the Windows mouse.** Counting only after success would leave a half-written mode<sup>G25</sup> on. A terminal on which undoing an unwritten mode does harm would add an exception.
- **When undoing one change fails, the guard<sup>G20</sup> still undoes the others and keeps the failed one for another try.** Stopping at the first failure would leave raw mode<sup> G39</sup> on after, say, a failed cursor write.
- **The panic hook<sup> G35</sup> restores only for the owner thread<sup> G32</sup>.** Restoring on every panic, as `ratatui::init` does, takes the screen away for a panic the app handles. Apps whose interface moves between threads in ways a claim<sup>G6</sup> cannot follow would reverse this.
- **Background panic<sup> G3</sup> text is not held back.** Holding it would keep the frame<sup>G17</sup> clean, but a hook cannot keep what it was given and call the previous hook<sup> G36</sup> later, so the app's log would never see the panic.
- **The panic hook<sup> G35</sup> never waits for the lock on the steps<sup>G43</sup> of every guard<sup>G20</sup>.** Waiting would deadlock when the panic came from the guard's own work. A lost restore seen in practice from a busy lock on another thread would reverse it.
- **The app's own step<sup>G43</sup> is two function pointers.** Closures would be easier to write but can capture state that is unusable during a panic.
- **The guard<sup>G20</sup> sends no query to the terminal.** An answer would arrive on the same input as the user's keys, and could take the app's next key with it. The cost is that the guard does not know which modes<sup>G25</sup> were already on. No source records that an alternative was considered. One reader that owns all input could make a query safe.
- **Which steps<sup>G43</sup> differ between Unix and Windows is written as tables of data, not compiled in per platform.** Conditional compilation inside the session would let only a Windows machine test the Windows order.
- **The Windows console is written through `crossterm_winapi`.** A file on `CONOUT$` garbles text outside ASCII, and calling the system directly needs `unsafe`, which the repository does not allow.
- **The lab's scenarios<sup>G41</sup> and checks are written once in JavaScript.** Writing them again in Python for iTerm2 would let the terminals assert different things. Only the rule for how long to wait for a frame<sup>G17</sup> is repeated there.
- **In Orca<sup>G28</sup> runs under tmux, the test rig<sup> G46</sup> holds back a program's start until tmux can answer a color query<sup> G9</sup>.** A longer timeout cannot help a query tmux has dropped, and rerunning a failed probe<sup>G37</sup> or making the answer optional would hide the loss.

## 11. Decisions made for you

These record choices made for the whole roadmap and while this change was built. Some bear only on other work and are listed for completeness. The entries are given as recorded at the time, except where a wording was corrected afterwards. "Task 11a" and "Task 12" in them are tasks of the guard's<sup>G20</sup> plan, which this change removes; the procedure and findings of Task 11a are kept in [`docs/tmux-color-answers.md`](docs/tmux-color-answers.md).

### Size of a change

Keep each change independently testable. Split large crates by module family<sup> G26</sup> and move real callers early so interface gaps surface in time. Each app’s changes run in order because they share files.

### Shared edits

Only disjoint registration rows<sup> G40</sup> and derived lockfile updates may overlap. Order shared code, feature keys<sup> G15</sup>, glue<sup>G19</sup> and tests explicitly. Rebase the later change, reconcile both sets of rows, regenerate and inspect the lockfile, and rerun checks on the combined result.

### Human release checks

A person judges the affected palettes and scrolling before a release, including any authorized app push that itself publishes. Engineering checks still gate landing<sup>G23</sup>. Record the judgment and retest changes before release.

### Crate boundaries

The design uses one roadmap and seven crate specifications with shared interfaces. Apps move after the capabilities they use, with Rust 1.88. The brain<sup>G5</sup> upgrade can start independently. Platform behavior and the editor choice require evidence in the slices<sup>G42</sup> that own them.

### Visible behavior during adoption

When brain’s<sup>G5</sup> interface crashes, restore the terminal before printing the message. Keep its mouse policy separate and unchanged pending a decision on it.

### Complete capabilities only

Keep a new crate at `publish = false` and outside the umbrella<sup>G47</sup> until its first complete capability passes its checks. Style and read-only documents qualify separately from later extensions. Test features in every crate and package publishable crates with their dependencies. Publication requires separate approval.

### Verification and integration

Prove startup, partial rollback, owner-thread panic, background panic<sup> G3</sup>, app steps<sup>G43</sup> and restoration in the applicable terminal configurations before landing<sup>G23</sup>. A background panic must leave the active interface usable.

### Approval for planning

The revised roadmap and seven crate specifications are approved as the basis for writing plans. This covers technical design only. Releases, merges, signed-in access, changes to recorded user choices and closeout<sup>G7</sup> retain their separate approval requirements.

### A guard can hold the terminal with no steps in force

An entered or resumed guard<sup>G20</sup> holds the terminal until it gives it back. Even if its step<sup>G43</sup> list is empty and `is_active()` is false, a second guard gets `AlreadyActive`. The first can turn paste on immediately where supported, and restore shows the cursor because the app may have hidden it. A restored guard saves paste changes for resume.

### Keep keyboard cleanup on the original screen

Report a failed keyboard-flags pop and continue restoring the terminal. Once the guard<sup>G20</sup> leaves the alternate screen<sup> G1</sup>, retire that pop. Retrying it on the main screen could remove someone else’s keyboard settings. A failed pop remains eligible for retry while its original screen is held.

### Disable raw mode last on Windows retries

Mouse cleanup and the app’s `leave` function can write back a console mode<sup> G10</sup> saved while raw. If the guard<sup>G20</sup> already undid its own raw mode<sup> G39</sup>, retrying either operation makes raw-mode<sup>G25</sup> cleanup due again. Disable raw mode last even if that attempt reports an error. A guard that omitted raw mode leaves it alone.

### Finish the guard while keeping ATK-30 open before input

The instruction to stop applies to `m3-term-input`. The guard<sup>G20</sup> reads no input and sends no color query<sup> G9</sup>. Its Task 12, review and CI may proceed under all usual checks. The independent guard proofs do not establish color reliability. The Orca<sup>G28</sup> change prevents a demonstrated early-query loss, but the link to the earlier misses remains inferred. In the iTerm2 runs, four sessions lost six palette queries (five replies arrived late and one query was cancelled by a late reply to the one before it), and the existing re-asking recovered all of them. They do not explain a complete failed round trip.

Keep ATK-30<sup>G2</sup> open. The guard’s<sup>G20</sup> Task 11a remains mandatory MS-3<sup>G27</sup> work before input starts. Preserve its procedure or a pinned reference and the findings in the task before deleting the guard plan. Correct the entry suggesting it is fixed. Keep the input prerequisite explicit even after the guard lands<sup>G23</sup>. It cannot be discharged by a passing rerun, by starting input to fix it there or by waiting for the probe move<sup> G38</sup>.

Explain the Orca<sup>G28</sup> OSC 11<sup> G29</sup> loss under parallel startup and the iTerm2 OSC 4<sup> G30</sup> failure around the clipboard separately. Capture each observed order in a deterministic failing regression, repair the demonstrated loss and pass the owning suites. On one clean repaired revision compare 20 loaded Orca full-tmux<sup>G18</sup> probes<sup>G37</sup> in five groups of four with verified overlap and 20 complete serial iTerm2 full-tmux VM probes against the unchanged baselines. Verify all 40 comparisons, the background replies<sup> G4</sup> and both palette fences<sup> G33</sup>. Keep bounded deadlines and mandatory answers. Preserve the first failure and resume diagnosis instead of rerunning a failed probe. Record causes, regressions, fix revision, counts and report locations with ATK-30<sup>G2</sup>. Only after verifying the landed<sup>G23</sup> fix is in the input base and the evidence remains valid may input work begin.

### Count complete keyboard writes in the guard

The guard<sup>G20</sup> counts a keyboard push or pop when the writer accepts the whole sequence. It still tries to flush. A failure confined to that flush leaves one pop due for an accepted push and no retry due for an accepted pop. Otherwise a buffered writer could leave a setting behind or pop someone else’s entry. A later operation can report its own error, but the flush failure may never surface. `report()` can list flags still in the writer’s buffer. The public push and pop functions still report flush errors. A refused push gets no pop. Retry a failed pop write only on its original screen.

### Use the Windows mouse step with raw mode

On Windows, use raw mode<sup> G39</sup> from the guard<sup>G20</sup> or have the app manage it around the guard. crossterm saves the console input mode<sup> G10</sup> the first time mouse capture starts in the process. If it saved a raw mode, a later mouse-only guard can leave echo and line input off. Document this limit now. Before the terminal crate is first published, ATK-69 must restore the mode<sup>G25</sup> each guard found, even on late retries and for callers already raw. Verify on Windows with two guards in one process, first raw plus mouse and then mouse only.

### Keep private text out of app-supplied errors

The crate adds no typed or pasted text, panic message or environment value to errors. An app’s writer or step<sup>G43</sup> can supply its own error text. `Debug` can show it, `source()` exposes the cause (the first failure for restore), and `SkipReason::Refused` retains the writer’s message for a refused keyboard push. `TermError`’s own `Display` omits the cause text. Apps must keep private text out of errors they supply, including when a logger prints the source chain.

### Queue a background panic notice after the previous hook returns

Decide ownership at the panic. On a background thread, call the previous hook<sup> G36</sup> once without a crate lock and queue the notice after it returns, even if the guard<sup>G20</sup> was restored meanwhile. An earlier notice could trigger the only repaint before the hook finished printing. A slow hook delays its own notice. A hook that never returns leaves none. `take_background_panics()` returns records in queue order. Concurrent hooks can return and enqueue in different orders. Keep at most 16 records and always chain the hook. An owner panic still restores before chaining. With no guard, only the previous hook runs.

### What the app step can rely on

The guard<sup>G20</sup> calls `enter` last. On restore or rollback it calls `leave` before undoing the other steps<sup>G43</sup>. On a retry, some or all of those steps may already be undone, so `leave` must not need them. If the app step and raw mode<sup> G39</sup> both fail to undo, for example, the guard retries `leave` while raw cleanup is still due.

`leave` can run in a panic hook<sup> G35</sup>, where captured state is a risk, and `enter` may rely on the other steps<sup>G43</sup> the guard<sup>G20</sup> took. This clarifies the existing order and retry behavior.

## 12. Deliberately not handled

Later work on this crate:

- Reading input, the terminal's background color and the clipboard. These are the next piece of the crate, which is blocked on ATK-30<sup>G2</sup>.
- Publishing the crate and adding it to the `avandar-tui-kit` umbrella crate<sup> G47</sup>.

Limits of the design, described in [`docs/term.md`](docs/term.md) and [the crate's spec](docs/specs/avandar-tui-term.md):

- `SIGKILL`, `abort` and `std::process::exit` run no restore, and the crate handles no signals. An app that ends with `exit`, or on `SIGTERM`, calls `restore()` first.
- Two processes that share a terminal do not know of each other.
- A panic hook<sup> G35</sup> of the app's own must not call a guard's<sup>G20</sup> methods: for a panic from the guard's own work, that call never returns.
- If undoing a step<sup>G43</sup> panics during a drop, the message prints before the alternate screen<sup> G1</sup> is left, so it may not be visible afterwards.
- On Windows, if another thread holds `stdout().lock()` or `stderr().lock()` when the owner panics, the hook waits for it. This comes from reading the code and was not measured.

Known gaps with their own tasks:

- A panic of a previous owner can, in a narrow handover between two guards<sup>G20</sup>, restore the newer one (ATK-65).
- After an interrupted write, Windows console output can repeat or lose bytes (ATK-66).
- A later Windows guard<sup>G20</sup> with the mouse step<sup>G43</sup> and no raw mode<sup> G39</sup> can leave echo and line input off, if an earlier guard saved a raw console mode<sup> G10</sup>; the fix is due before the first publication (ATK-69).
- In the test rig<sup> G46</sup>: a very large guest clipboard cannot be restored (ATK-67), the color gate<sup> G8</sup> accepts an incomplete color answer<sup> G9</sup> (ATK-68), some Orca<sup>G28</sup> runs under tmux end without an exit status (ATK-72), the lab's check for a cursor query misses one written by crossterm itself (ATK-73), the iTerm2 preferences file is reused between sessions (ATK-74), and the outer paste mode<sup> G48</sup> is awaited only under tmux 3.3 (ATK-75). As [`docs/milestones.md`](docs/milestones.md) requires, ATK-68 and ATK-72 must close before or with ATK-30<sup>G2</sup>.

## 13. Open questions

There are no open questions for the reviewer.

## 14. Sources

[1] K. Goyal, "Comprehensive keyboard handling in terminals", kitty documentation. https://sw.kovidgoyal.net/kitty/keyboard-protocol/

<div style="page-break-before: always"></div>

## Appendix A. Manual testing

<small>

1. From the repository root of a fresh checkout, with Rust 1.88 or later, start the lab in the terminal under test. There is no database or seed data.

   ```sh
   cargo run -p avandar-tui-term --example term_lab --features mouse -- --log target/term_lab.jsonl
   ```

   The screen fills with numbered rows, and row `01` reads `last event: none`.

2. Copy this text, whose letters are not keys of the lab. While whole pastes<sup> G48</sup> are off, each pasted letter acts as a key press, so a text with a `q`, `e`, `s`, `t`, `p` or `!` in it would trigger that key:

   > abc

   Press `p`, then paste it. Row `01` shows `last event: Char('c')`, because whole pastes<sup> G48</sup> are off. Press `p` again and paste: it shows `last event: not a key`. On Windows every paste shows a character.
3. Press `t`. The frame<sup>G17</sup> is redrawn and no panic text is left on it.
4. Press `s`. The lab gives the terminal to another program and takes it back.
5. Press `q`. The shell's screen shows `term_lab child: é 界 🦀` and `term_lab result: é 界 🦀`. After the `é`, each line has U+754C (a CJK character) and U+1F980 (the crab emoji). Type a few characters: they are echoed. Click and switch windows: nothing is added to the line.
6. Start the lab again and press `!`. The message `the interface was told to panic` is on the shell's screen, and typing behaves normally.
7. Run a setup that fails halfway:

   ```sh
   cargo run -p avandar-tui-term --example term_lab --features mouse -- --log target/term_lab.jsonl --fail-after alternate-screen
   ```

   It ends with `Could not turn on the hidden cursor: the writer was told to fail`, on the shell's screen.

8. Run the interface on a thread that has not claimed<sup>G6</sup> the terminal, and press `!`:

   ```sh
   cargo run -p avandar-tui-term --example term_lab --features mouse -- --log target/term_lab.jsonl --ui-thread other
   ```

   The terminal comes back when the guard<sup>G20</sup> is dropped, and the lab prints which thread panicked.

9. Draw on standard error with standard output in a file, press `q`, then read the file. It holds only the result line.

   ```sh
   cargo run -p avandar-tui-term --example term_lab --features mouse -- --log target/term_lab.jsonl --screen stderr > target/result.txt
   ```

10. Start the lab with `--profile inline` added. It draws one line and does not clear the screen. Press `q`.
11. Run the unit tests of the crate.

    ```sh
    cargo test -p avandar-tui-term --all-features
    ```

12. Run the scenarios<sup>G41</sup> in xterm.js, alone and inside tmux. This needs Node.js 22 or later, and the two tmux commands need tmux 3.3 or later on macOS or Linux. Each run exits with status 0 when every check holds.

    ```sh
    npm --prefix rig/xterm ci
    npx --prefix rig/xterm playwright install chromium
    ./rig/xterm/run.sh term_lab
    ./rig/xterm/run-tmux.sh stock term_lab
    ./rig/xterm/run-tmux.sh full term_lab
    ```

13. With Orca<sup>G28</sup> installed, and with the prepared macOS virtual machine that [`docs/testing.md`](docs/testing.md) describes, run the same scenarios<sup>G41</sup> there.

    ```sh
    ./rig/orca/run.sh term_lab
    ./rig/iterm2/run.sh term_lab
    ```

</small>

<div style="page-break-before: always"></div>

## Appendix B. Glossary

<small>

| Term | Meaning |
| --- | --- |
| **G1** Alternate screen | A second screen a terminal offers to full-screen programs. Leaving it brings back the shell's screen as it was. |
| **G2** ATK-30 | The repository's tracked task for color queries<sup> G9</sup> that sometimes get no answer under tmux. Other ATK numbers are other tracked tasks. |
| **G3** Background panic | A panic on a thread other than the one that has the terminal. |
| **G4** Background reply | The terminal's answer to the color query<sup> G9</sup> for its background color. |
| **G5** brain | One of the existing apps that will use the toolkit. |
| **G6** Claim | A call by which a thread that did not create the guard<sup>G20</sup> says that it now runs the interface, so that its panic restores the terminal. |
| **G7** Closeout | The roadmap's last piece of work: the final checks are recorded, its planning documents are archived and the maintainer declares the work closed. |
| **G8** Color gate | A small test script that runs before a program in Orca<sup>G28</sup> runs under tmux and lets it start only once tmux can answer a color query<sup> G9</sup>. |
| **G9** Color query (color answer, color reply) | A request a program writes to the terminal to learn one of its colors. The terminal's reply arrives on the same input as the user's keys. |
| **G10** Console mode (console input mode, console's input mode) | The Windows console's input settings, such as whether typed text is shown and read a line at a time. |
| **G11** Controlling terminal | The terminal a program was started from, which it can still open when its input and output are redirected to files or pipes. |
| **G12** Device query (device reply) | A request asking a terminal to identify itself. Terminals always answer it, so its reply shows that an earlier request has been passed over. |
| **G13** Driver | The test script that presses keys in one kind of terminal and collects what the screen and logs show. |
| **G14** Drop of the guard (the drop, guard's drop) | The moment Rust destroys the guard<sup>G20</sup> value and runs its cleanup. |
| **G15** Feature key | The name of an optional part of a crate that an app can turn on when it builds. |
| **G16** Focus events | Messages a terminal sends when its window gains or loses focus, once a program asks for them. |
| **G17** Frame | One full drawing of an app's screen. |
| **G18** Full tmux (full-tmux) | tmux running with the test rig's<sup> G46</sup> configuration, which turns on more of its features. |
| **G19** Glue | Small code that joins two separately built parts. |
| **G20** Guard | The value an app holds while it has changed the terminal. It undoes the changes when asked, or when it is destroyed. |
| **G21** In force | Said of a terminal change the guard<sup>G20</sup> has recorded as made and not yet undone. |
| **G22** Keyboard flags | A terminal setting that makes keys which would otherwise look the same, such as Esc and Alt, arrive as different input. |
| **G23** Land | Merge a finished change into its base branch. |
| **G24** Line settings | The terminal settings that decide whether typed text is shown and whether a program receives it a whole line at a time. |
| **G25** Mode | A setting a program switches on in a terminal, which stays on until something switches it off. |
| **G26** Module family | A group of related modules inside one crate, such as those that hold its styling. |
| **G27** MS-3 | The task tracker's name for milestone M3, which builds the terminal crate. |
| **G28** Orca | An app with built-in terminals, one of the terminals the toolkit is tested in. |
| **G29** OSC 11 | The color query<sup> G9</sup> that asks for the terminal's background color. |
| **G30** OSC 4 | The color query<sup> G9</sup> that asks for one entry of the terminal's palette, its numbered set of colors. |
| **G31** Outer terminal | The terminal window that tmux itself is running in. |
| **G32** Owner thread | The thread that created or resumed the guard<sup>G20</sup>, or claimed<sup>G6</sup> the terminal. Only its panic restores the terminal. |
| **G33** Palette fence | A check in the iTerm2 tests that a palette color query<sup> G9</sup> is answered, made before and after a clipboard operation. |
| **G34** Pane | One terminal inside tmux. |
| **G35** Panic hook | A function Rust calls when a thread panics, before anything else handles the panic. |
| **G36** Previous hook | The panic hook<sup> G35</sup> that was installed before the crate's own, such as Rust's default one that prints the message. The crate's hook still calls it. |
| **G37** Probe (capability probe) | A test program that asks a terminal what it supports, including its colors, and reports the answers. |
| **G38** Probe move | The planned later change that moves the capability probe<sup> G37</sup> out of `rig/probe` and into the terminal crate, as an example program. |
| **G39** Raw mode | A terminal setting in which each key reaches the program at once and is not shown on screen. |
| **G40** Registration row | A line a change adds to a shared list, such as the workspace's list of crates. |
| **G41** Scenario | One scripted run of the lab: its options, the keys pressed and what is checked. |
| **G42** Slice | One separately planned and merged piece of the roadmap. |
| **G43** Step | One change the guard<sup>G20</sup> makes to the terminal and can undo, such as hiding the cursor. |
| **G44** Stock tmux | tmux running with an empty configuration file. |
| **G45** Supervisor | The first copy of the lab, which starts a second copy in the same terminal and records the terminal's state before and after it. |
| **G46** Test rig (rig) | The repository's programs and scripts that test the toolkit inside real terminals. |
| **G47** Umbrella crate (umbrella) | The one crate, `avandar-tui-kit`, that re-exports the toolkit's other crates as optional parts. |
| **G48** Whole paste (paste reporting, paste mode) | A setting that makes pasted text reach the program as one piece instead of as typed keys. |

</small>
