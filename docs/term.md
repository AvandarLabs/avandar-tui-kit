# Borrowing the terminal

`avandar-tui-term` takes the terminal for an app and gives it back. This page
says how its parts fit together and why they are as they are. Signatures and
contracts are in the crate's rustdoc.

crossterm has a command for every mode, and `ratatui::init` sets up a simple
full-screen app in one call. The crate is for what lies around them: a setup
that fails halfway, a program the app starts in the same terminal, a panic on
another thread, and drawing somewhere other than standard output.

| Module | What it answers |
| --- | --- |
| `environment` | What the environment says about the terminal, read once |
| `screen` | Where the app draws, and a writer for it |
| `keyboard` | Keyboard flags, whole pastes and focus events, one function each |
| `guard` | Which modes the app holds, and how they are undone |
| `panic` | What a panic does to a terminal that is held |

None of them owns the event loop, draws, reads a key or starts a thread.

## Where the app draws

`ScreenChoice` names standard output, standard error or the controlling
terminal, and `TerminalOutput` writes to it. An app that prints a result draws
on standard error, so that `app > file` keeps the result clean. One that has to
work with all its streams redirected draws on the controlling terminal.
crossterm reads keys from standard input when it is a terminal and from the
controlling terminal otherwise, so neither needs anything special for input.

On Windows the controlling terminal is `CONOUT$`. A plain file handle to it
passes bytes through the console's code page and garbles everything outside
ASCII, so `screen/windows.rs` writes UTF-16 through `crossterm_winapi`.
`screen/whole_text.rs` holds back a character that arrives in two writes until
the rest is there. It is compiled for tests on every platform.

## The guard

`TerminalSettings` is a set of steps, built from one of two presets:

| Preset | Steps |
| --- | --- |
| `full_screen()` | Raw mode, the alternate screen, a hidden cursor, whole pastes |
| `inline_prompt()` | Raw mode and whole pastes, on the lines the shell is using |

There is no default: which of the two is right depends on the app, and taking
the wrong one by accident would clear someone's screen. An app adds and removes
steps, and there are three more: focus events, keyboard flags and, with the
`mouse` feature, mouse reporting.

**The order is fixed.** Steps are taken in the order of `TerminalStep` and
undone in its exact reverse. Two of them depend on it:

- On Windows crossterm saves the console mode when mouse input starts and puts
  it back when it stops. The saved mode is a raw one, so raw mode has to be
  undone after the mouse.
- Keyboard flags are on a stack that each screen has for itself, so they are
  taken off before the alternate screen is left.

**A step counts from before it writes.** A write that failed may have reached
the terminal in part, so that step is undone like the others. There are two
exceptions. One pop too many of the keyboard flags would take an entry that
belongs to someone else, and turning the mouse off on Windows is an error when
it was never on.

**The keyboard flags count once the writer has the whole sequence.** The guard
counts a push or a pop when the writer accepts all of it, and still tries to
flush. A failure of that flush alone leaves one pop due for an accepted push and
no retry due for an accepted pop, because otherwise a buffered writer could leave
a setting behind or pop someone else's entry. A later operation can report its
own error, but the flush failure may never surface. `report()` can list flags
still in the writer's buffer. A refused push gets no pop, and a failed write of
the pop is retried only on the screen the flags were pushed on. The public
`push_keyboard_flags` and `pop_keyboard_flags` still report flush errors.

**What a platform lacks is skipped and listed.** `report()` says what is in
force and what was skipped, with the reason. On Windows those are keyboard flags
and whole pastes, which its console does not have, and focus events, which it
always sends. A failure to write the keyboard flags does not stop an app either:
they are listed as refused. The guard asks nothing back, so a terminal that
ignores them goes unnoticed and they are listed as in force. They improve keys,
and no binding may depend on them.

**A restore tries everything.** Each step that cannot be undone is in the error,
and the next `restore`, or the drop, tries only those again, with two exceptions:

- A failed pop of the keyboard flags is not tried again once the alternate screen
  was left. The flags belong to the screen that is gone, and a later pop would
  take an entry from the main one.
- On Windows raw mode is undone again after a late undo of the app's step or the
  mouse, because either may put back a console mode that was saved as a raw one.

The cursor is shown whether the guard hid it or not, because ratatui hides it
while drawing.

The guard never asks the terminal a question. An answer arrives on the same
input as the keys, and could take the app's next key with it.

### Around a child program

`restore`, run the program, `resume`, then ratatui's `Terminal::resize` with the
current size. `resize` draws everything again. `Terminal::clear` would do so too,
but it asks for the cursor's position first. ratatui's inline viewport always
asks, so an app that uses one draws its prompt again from scratch.

### A step of the app's own

`with_app_step` adds a mode this crate does not have, as two plain functions. The
first runs after every other step and can rely on the ones the guard took. The
second runs before any is undone, but when it fails the other steps are still
undone. On a later try some or all of them may already be undone, so it must not
need them. The second one:

- may run twice, and after a first one that did not finish,
- may run in the panic hook, where it must not panic and must not wait for a
  lock the app may hold.

That is why they are functions and not closures: nothing they captured can be
locked, borrowed or half changed when a panic calls them.

An app that sets up the mouse itself does it here, and then does not use
`TerminalStep::Mouse`: mouse reporting is one setting with one owner.

### What an error shows

The crate adds no typed or pasted text, panic message or environment value to
errors. An app's writer or step can supply its own error text. `Debug` can show
it, `source()` exposes the cause (the first failure for a restore), and
`SkipReason::Refused` retains the writer's message for a refused keyboard push.
`TermError`'s own `Display` omits the cause text. An app keeps private text out
of the errors it supplies, also when its logger prints the source chain.

## Panics

Rust runs the panic hook on the thread that panicked, before `catch_unwind` or a
join turns the panic into a value. A hook that always gave the terminal back
would take a live screen away for a panic that the app is about to handle. So
`install_panic_hook` looks at which thread it was:

| Guard | The thread that panicked | What the hook does |
| --- | --- | --- |
| Active | The one that owns the terminal | Restores, then calls the previous hook |
| Active | Another one | Calls the previous hook, then keeps a `BackgroundPanic` |
| None | Any | Calls the previous hook |

An app installs it after its own hooks and before it enters the guard. Its hooks
then log and print on a normal screen.

**A background panic's text may land in the frame.** Rust's own hook prints to
standard error at once. The app learns of it from `take_background_panics`,
repaints with `Terminal::resize`, and tells the user in its own way. Holding the
text back would be worse: a hook cannot keep what it was given, so the app's log
would never see the panic.

**The notice comes after the text.** Whose terminal it is is decided at the
moment of the panic. The previous hook then runs, once and with no lock of the
crate held, and the notice is queued when it has returned, also if the guard was
restored meanwhile. An earlier notice could bring the only repaint before the
hook had finished printing. A slow hook delays its own notice, and one that never
returns leaves none. Concurrent hooks can return in another order than their
panics, and `take_background_panics` gives the queue's order.

**The owner is a thread.** It is the one that called `enter` or `resume`, until
another calls `claim_terminal_for_current_thread`. An app whose interface runs
on another thread than the one that holds the guard claims it there. Without
that, a panic of the interface counts as a background one, and the terminal
comes back only when the guard is dropped.

| Runtime | What follows |
| --- | --- |
| The interface is the future given to `block_on` | Nothing special. It stays on the calling thread, and spawned tasks run on others. |
| A current-thread runtime | A spawned task's panic restores, because it runs on the interface's thread. The app looks at `is_active` and calls `resume`. |
| The interface is itself a spawned task | It may move between threads. Avoid it, or claim the terminal at the top of every pass. |

**Two locks.** `guard/active.rs` keeps the active session behind one lock, which
the hook tries and never waits for. The owning thread and the kept panics are
behind another, under which nothing writes to a terminal and no code of the app
runs. So a background thread can always tell whose terminal it is, and a panic
inside the guard's own work ends in the drop and not in a deadlock.

`ratatui::init` installs a hook that restores for every thread and stays for
good. A process uses that or this guard, never both.

## Reading input on Linux

This part is not ready to land: see
[Calls that outlast their wait](#calls-that-outlast-their-wait) (ATK-91).

crossterm 0.29 reads 1,024 bytes for one wakeup and is woken only when more
input arrives. When more than that is waiting, the rest stays unread: a paste
that arrives as keys would be cut, and discarding could leave a quit key behind.
Bracketed pastes are unaffected.

`InputReader` and its `CrosstermEvents` source repair this. When a poll without
waiting finds nothing, they count what is queued on the terminal crossterm reads
(standard input when it is a terminal, else the controlling terminal) and, if
there is something, write the terminal's line settings back unchanged. The Linux
line discipline wakes its readers for that, and crossterm is asked once more.

- The terminal is touched only while it is raw and this process is in its
  foreground. A pipe or file on standard input is never touched.
- The wake relies on how Linux behaves, not on a promise. If it takes nothing
  from the queue, reading fails with `TermError::Read`.
- The reader expects to be the only thing reading the terminal.

A discard can still report success with input left queued, and any quit key in
it unvisited, wherever the terminal may not be touched: it is not raw, another
process group is in the foreground, or the foreground group belongs to another
PID namespace, as it can in a container.

While another thread is inside crossterm's `poll` or `read`, the reader's own
poll finds nothing at once. With input queued it then reports that input as
stuck, with `TermError::Read`, although the other thread was only holding
crossterm's lock.

`tests/linux_queued_input.rs` checks the recovery on real pseudoterminals, and
prints how much a direct crossterm caller received.

### Calls that outlast their wait

crossterm reads a blocking terminal again whenever a read completes no event,
and looks at its time limit only afterwards. So with half a character or an
unfinished escape sequence queued, `next_event`, `next_input` and
`discard_pending` wait for the rest, whatever wait they were given. A sender
that stops there holds the app, and a discard that already saw a quit key does
not return to report it. After a hangup that the process survives, the same
loop spins.

- This is so on a fresh read without the workaround. The wake adds the same
  wait for an event cut after the first 1,024 bytes, which without it stayed
  queued until more input came.
- The reader cannot repair it from outside. It can count queued bytes but not
  look at them, so it cannot tell whether crossterm will get a whole event.
- By reading its source, crossterm runs the same loop on macOS. That is not
  tested.

`tests/linux_incomplete_input.rs` withholds the rest of an event until the call
has returned. The cases that wait fail today, and stay failing until crossterm,
or a replacement for it, returns in time. The `use-dev-tty` feature is not
that: a zero wait there reads nothing.

## What is not covered

- Reading an incomplete event can outlast the wait it was given: see
  [Calls that outlast their wait](#calls-that-outlast-their-wait).
- On Linux, code that calls crossterm 0.29 directly can be left with waiting
  input unread: see [Reading input on Linux](#reading-input-on-linux). Read
  through `InputReader` instead.
- A resize can be lost on Unix: when a key and a new size reach crossterm 0.29
  in the same wait, it returns the key and forgets the size, so `InputReader`
  never delivers that `Resize`. The next resize arrives as usual.
- While `InputReader` wakes queued input on Linux, a guard on another thread
  waits to turn raw mode on or off. Raw mode changed by other means at that
  instant, or a shell that takes the foreground at that instant, is not seen.
- `SIGKILL`, `abort` and `std::process::exit` run no restore. An app that ends
  with `exit` calls `restore` first. A build with `panic = "abort"` restores
  from the hook, so only for the thread that owns the terminal.
- Two processes that share a terminal do not know of each other.
- On Windows, use raw mode from the guard or have the app manage it around the
  guard. crossterm saves the console input mode the first time mouse capture
  starts in the process; if it saved a raw mode, a later mouse-only guard can
  leave echo and line input off.
- If undoing a step panics during a drop, the message prints before the alternate
  screen is left, so it may not be visible afterwards.
- If another thread is inside `is_active`, `report` or `set_paste_enabled` at the
  instant the owning thread panics, the hook does not wait. Nothing is restored
  before the message and no `BackgroundPanic` is kept. Under `panic = "abort"`
  the terminal stays borrowed.
- An app's own panic hook must not call a guard's methods: when the panic came
  from the guard's own work, that call never returns.
- On Windows, standard output and standard error are written through the standard
  library's handles. If another thread holds `stdout().lock()` or
  `stderr().lock()` when the owner panics, the hook waits for it. The controlling
  terminal is not affected. This is from reading the code, not measured.

## The laboratory

`term_lab` is the example that proves all this in real terminals:

```sh
cargo run -p avandar-tui-term --example term_lab --features mouse -- --log /tmp/term_lab.jsonl
```

It fills the screen, or shows a one-line prompt with `--profile inline`, and
does one thing per key:

| Key | What it does |
| --- | --- |
| `q` | Ends normally |
| `e` | Ends with an error |
| `!` | Panics on the interface's thread |
| `t` | Panics on another thread while a frame is being drawn |
| `s` | Runs another program in the same terminal and comes back |
| `p` | Turns whole pastes on, and off again |
| `F2` | Writes a numbered fence to the log |

`--help` lists the options, which choose the screen, the steps and what fails.
With `--supervise` the lab runs itself as a child. It records the line settings
from before and after, so a test compares the terminal with itself, and the
terminal's own mode reports from after. Every scenario then types a line, clicks and changes
the focus after the lab has ended, and reads what a shell would have read: only
the line may be there.

The scenarios are plain data in `rig/xterm/src/labs/term_lab/runs.mjs`, and the
checks are in `checks.mjs` beside it. The browser harness, Orca and iTerm2 only
bring the keys and collect the evidence, so all of them assert the same.

A look at the screen is tied to what it is there to see. After a key it waits for
a frame the lab drew for that key, or a later one, and after a redraw for a
repaint. A look after a paste switch waits for a frame drawn since that switch,
not one of an earlier `p`. A look that never sees its frame fails the run. Only
iTerm2 without tmux may have no rows to read, and under tmux 3.3 the looks of the
paste switch runs also wait for the outer terminal's paste mode.
[`testing.md`](testing.md) has the commands of each layer.
