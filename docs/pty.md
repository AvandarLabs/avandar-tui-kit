# Terminal panes

`avandar-tui-pty` is for putting a child program into a pane of a terminal app.
This page says how its parts fit together and why they are as they are.
Signatures and contracts are in the crate's rustdoc.

The crate cannot start a child yet. What is here needs none: every decision a
pane makes about bytes, cells and endings, as code that can be tested without a
process, a clock or a terminal.

## From a key to the child

`key_to_bytes` gives the bytes xterm sends for a key, with the two forms arrow
keys have, and `paste_to_bytes` those for a paste. Both take the child's modes
as a value, `PaneModes`, so they never touch a pane.

- **A key without bytes is `None`.** Key releases, media keys, and anything with
  Super, Hyper or Meta stay with the app. What the pane does not send, the app
  can still act on.
- **AltGr.** Windows reports it as Control with Alt. There, both together with a
  character that is no ASCII letter, ASCII digit or space mean the character
  itself.
- **A paste cannot end itself.** Line breaks become Enter, tabs stay, and every
  other control character is removed from the text, the escape character among
  them, so a marker inside the text is harmless.

## What a child starts with

`PaneEnvironment::cleared`, the default, takes from the app only a short list of
names per platform, because an app's environment often holds secrets. This stops
a secret from being handed on by accident. It is not a sandbox: a child runs as
the same user and can often read the app's own environment from the system. An
app can allow more names and prefixes, and set variables of its own.
`inherited` takes everything and is asked for by name, though it too drops empty
names and names with `=`, such as `=C:`. The rules are data in
`env/defaults.rs`, so both platforms' lists are tested on every platform.

On macOS and Linux only the standard locale variables pass by default, named one
by one and with no prefix: a child is told about the pane, not about the outer
terminal, and some terminals describe themselves in other names that start with
`LC_`.

The app's own `TERM` never passes: the name describes the pane. On Windows a
child's terminal is the console, and the pane does not set the variable at all.

`lookup.rs` finds the program with the child's `PATH` and directory, not with
the app's. On Windows a pane has more to decide, and the pieces for it are in
`lookup/`:

| File | What the pane is to do with it |
| --- | --- |
| A program for a console | Start it |
| A program for a window, or one whose header cannot be read | Refuse it: it would run without the pane |
| A `.cmd` or `.bat` | Have `cmd.exe` run it, with a line from `lookup/cmd_shim.rs` |

The line for `cmd.exe` is the one place where text is quoted. It is read twice
by `cmd.exe` and once by the program, and each reader has rules of its own. The
test holds a small model of all three readers and sends every argument through
it. What `cmd.exe` cannot carry, a line break for example, is refused and never
changed.

## From output to cells

```text
bytes -> scanner -> emulator (vt100) -> ScreenView -> PaneScreen
             \-> questions -> replies
```

- **The scanner cuts output into whole pieces.** Output arrives cut anywhere.
  Half a character or half a sequence waits in the scanner, so the emulator is
  always between two sequences. That is why the app's own text and a new size
  may come at any time.
- **App text has rows of its own.** It goes below everything on the live screen,
  and does not destroy rows under a child's scroll region. On the alternate
  screen, which has no history, rows that scroll off the top are not kept.
- **The scanner drops what is not for the pane.** Titles, clipboard requests,
  hyperlinks and images belong to the outer terminal. A child cannot reach that
  one through the pane.
- **Questions are answered from data.** A child may ask for the cursor, the kind
  of terminal, and its two colors. The scanner finds the question,
  `queries.rs` writes the reply, and the colors are the ones the app knows. An
  unknown color gets no reply. Everything else a child asks stays unanswered.
- **`emulator.rs` is the only file that feeds `vt100`.** The scanner and the
  screen view agree on two reserved characters.

| `vt100` | Here |
| --- | --- |
| Needs room for a wide character and a scroll | No size is under 2 by 2 |
| Takes one step for each unit of a count, however large, to insert cells or lines and to scroll down | A count is cut to the screen's columns or rows, which draws the same |
| Skips U+FFFD and has no three-column cell | Malformed text, literal U+FFFD and U+17D8 use U+FDD0 internally. Readers see one U+FFFD and the next column stays in place. |
| Resizes both grids, even the hidden one | A temporary decoder clears just the wide characters cut at the new edge of either live grid. The child's decoder, partial input, origin mode, saved cursors and history position stay intact. |
| Does not mark a row as wrapped when a wide character did not fit in its last column | The column gets a filler, U+10FFFE, that no reader of the screen ever sees |

When a pane gets shorter, rows leave at the top until the cursor row fits,
and the rest are cut from the bottom. This holds for both screens, hidden or
shown. Rows that leave the main screen go into the history, and a user who has
scrolled back keeps their place. The temporary decoder does this too.

A test feeds random output, sizes and app text with fixed seeds and expects no
panic.

`PaneScreen` is a trait, so an app can test code that reads a screen without a
child. Its rows and columns are those of the view, which may be scrolled back.

## Characters over several cells

`vt100` gives every code point that has a width its own cells, while zero-width
joiners and combining marks join the previous cell. A family of three is three
cells with text there, two columns each, and may even lie on two rows. What a
reader sees as one character must be drawn and copied as one, so
`screen/clusters.rs` finds them: it joins the rows that belong together, cuts
the text into grapheme clusters, and returns those that cover more than one
cell.

A console may break a row inside such a character without marking it. So a row
also goes on in the next one when it ends in a joiner and the next begins with
an emoji. Other scripts use the same joiner to shape letters, and a row that
ends in one of those ends there.

## When a child ends

`PaneSupervisor` turns what is known about a child into one decision: close,
start again, start a new conversation, or tell the user. It takes the status,
the time, and whether a refusal is proven, and returns each decision once.

| What was seen | Decision |
| --- | --- |
| The child was still running after the grace period, then ended | `Close`, or `Relaunch` when the settings say so |
| It ended early with code 0 | `Close` |
| It ended early with a failure | `StartupFailed`. Starting it again would likely fail again. |
| The same, it was asked to resume, and something besides the exit proves it refused | `RelaunchFresh`. The conversation is remembered, and `was_refused` tells the app not to resume it again. |
| Something else collected it | `Lost`, and never started again by itself |
| The system could not say | Nothing. The child may still run. |

A refusal is not believed once something was submitted to the child, because its
output may then hold the user's own words.

## Tests

Layers 1 and 2 of [testing.md](testing.md). Nothing here writes to a terminal.
Most rules that differ per platform are data or arguments, so they are tested on
every platform.
