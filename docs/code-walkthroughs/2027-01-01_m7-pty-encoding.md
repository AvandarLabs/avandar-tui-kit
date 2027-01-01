# Terminal panes, first part: the code that works without starting another program

<small>Prepared January 1, 2027</small>

<small>

> <table border="0">
> <tr><th colspan="2">Files</th><th colspan="2">Lines</th></tr>
> <tr><td>Changed (total)</td><td>33</td><td>Insertions (+)</td><td>5,021</td></tr>
> <tr><td>Added</td><td>32</td><td>Deletions (-)</td><td>0</td></tr>
> <tr><td>Deleted</td><td>0</td><td>Net change</td><td>+5,021</td></tr>
> </table>

</small>

## 1. Purpose

A terminal app that runs a shell or another program, called the child<sup>G7</sup>, inside one of its own panes<sup>G21</sup> has to get a lot right around that program: which bytes a key or a paste becomes, which of the app's variables the program may see, how its output turns into a screen, and what to do when it ends. A program's output reaches the app in chunks that can end anywhere, even in the middle of a color code, and an app's environment often holds tokens. The toolkit had no part for any of this.

This change:

- Adds the unpublished crate `avandar-tui-pty`, holding only code that can run without starting a child<sup>G7</sup> (§3).
- Chooses a child's<sup>G7</sup> variables from a short allow list and finds its program, including Windows command scripts (§4).
- Turns keys and pastes into the bytes a child<sup>G7</sup> reads (§5).
- Turns a child's<sup>G7</sup> output into a screen with history<sup>G16</sup>, and builds replies to its terminal queries<sup> G29</sup> (§6).
- Finds the characters that lie over several screen cells<sup>G6</sup> (§7).
- Decides what follows when a child<sup>G7</sup> ends (§8).
- Keeps programs, arguments, variables and screen text out of error messages (§9).

No child<sup>G7</sup> is started, no thread is created and nothing is written to a terminal. Nothing was published.

## 2. Background technical context

```text
crates/
├── avandar-tui-kit/
├── avandar-tui-widgets/
└── avandar-tui-pty/        (new)
    └── src/
        ├── env.rs          (new)
        ├── lookup.rs       (new)
        ├── keys.rs         (new)
        ├── paste.rs        (new)
        ├── screen/         (new)
        └── supervise.rs    (new)
```

<small>

| Unit | What it is |
| --- | --- |
| `avandar-tui-kit` | The umbrella crate<sup> G30</sup> an app can depend on to get the toolkit. It owns no code and re-exports other crates, each behind a cargo feature. |
| `avandar-tui-widgets` | The toolkit's crate for styles and text layout. The new crate uses its `cell_width` function to count the columns a character takes, as other parts of the toolkit do. |
| `avandar-tui-pty` | The crate for running another program inside a pane<sup>G21</sup> of a terminal app, called the child<sup>G7</sup>. So far it starts none. |
| `env.rs` | Works out which environment variables a child<sup>G7</sup> would get, starting from the app's own. |
| `lookup.rs` | Finds the program file a child<sup>G7</sup> would run, and holds the extra Windows rules for it. |
| `keys.rs` | Turns one key press into the bytes a child<sup>G7</sup> reads. For arrow keys, Home and End they depend on a setting the child can turn on, which `screen/` reads from the child's output. |
| `paste.rs` | Does the same for pasted text, which depends on a second such setting. |
| `screen/` | Turns a child's<sup>G7</sup> output into rows of styled cells<sup>G6</sup>. It filters the bytes itself and then feeds them to `vt100`, a third-party terminal emulator<sup>G12</sup> library. |
| `supervise.rs` | Decides what should follow when a child<sup>G7</sup> ends, such as closing the pane<sup>G21</sup> or starting the program again. |

</small>

## 3. Shape of the solution

A **pane<sup>G21</sup>** here is a rectangle of a terminal app in which another program, the **child<sup>G7</sup>**, believes it has a terminal to itself. The finished crate will own the child and stand in for its terminal. This change adds the parts of that job that are functions of their inputs, so each is tested without a process, a clock or a real terminal. Outside the toolkit the crate builds on `ratatui` for text, style and position types, `crossterm` for key events, `unicode-segmentation` for finding what a reader sees as one character, and `vt100`, a terminal emulator<sup>G12</sup> library.

```mermaid
%%{init: {'flowchart': {'nodeSpacing': 140, 'wrappingWidth': 260}}}%%
flowchart TD
    app["The app: its keys, pastes, environment and own lines of text"]
    input["Input side: turn keys and pastes into bytes (key_to_bytes, paste_to_bytes), choose the child's variables (PaneEnvironment) and find its program"]
    later["The pane code (a later slice): starts the child and moves bytes"]
    screen["Output side: split the output into whole pieces, feed the vt100 emulator library, show the screen (PaneScreen)"]
    ending["PaneSupervisor: close the pane, start the child again or report how it ended"]
    app --> input
    input -->|"bytes, variables and program path"| later
    later -->|"output read from the child"| screen
    screen -->|"replies to the child's terminal queries"| later
    later -->|"child status and the time"| ending
```

> *The pane<sup>G21</sup> code is the one part that does not exist yet. The input side, the output side and the supervisor<sup>G28</sup> are in this change, and nothing connects them to a running program.*

Input, output and ending share only plain types, such as the child's<sup>G7</sup> modes<sup>G20</sup>, so the pane<sup>G21</sup> code added later is what joins them.

| | In this change | Later slices |
| --- | --- | --- |
| Child<sup>G7</sup> | No child<sup>G7</sup>. Program lookup, the Windows checks and the command line are functions. | `m7-pty-pane` starts children, writes input and replies in order, and ends process trees. |
| Screen | The emulator<sup>G12</sup> and the cluster<sup>G15</sup> search. Nothing draws them. | `m7-pty-render` draws panes<sup>G21</sup>, and adds selection, copying and the mouse. |
| Release | `publish = false`, not re-exported by `avandar-tui-kit`. | The crate can be published, and joins the umbrella<sup>G30</sup>, once `m7-pty-render` passes its checks. |
| Apps | No app uses it. | `m7-dif-panes` and the other app adoptions. |

What an app can call today is narrower than what the crate holds. `lib.rs` exports input encoding, `PaneEnvironment`, `PaneColors`, the screen trait and its cell<sup>G6</sup> type, status, errors and the supervisor<sup>G28</sup>. The scanner<sup>G25</sup>, the emulator<sup>G12</sup>, the cluster<sup>G15</sup> search, the query<sup>G29</sup> replies and the program lookup are private modules that only their tests reach, so each is marked to expect unused code until a pane<sup>G21</sup> calls it.

## 4. What a child would start with: its variables and its program file

This section covers what the child<sup>G7</sup> starts with. Nothing here starts it.

### 4.1 By default, only default, added and explicitly set variables reach the child

`PaneEnvironment::resolve` takes the app's variables and returns the child's<sup>G7</sup>, sorted by name. A later step replaces what an earlier one stored under the same name.

**File: `crates/avandar-tui-pty/src/env.rs`**

```rust {10,14,19}
impl PaneEnvironment {
    ...
    fn resolve_on(
        &self,
        platform: &PlatformVariables,
        parent: impl IntoIterator<Item = (OsString, OsString)>,
    ) -> Vec<(OsString, OsString)> {
        let mut variables = VariableMap::new(platform.is_case_ignored);
        for (name, value) in parent {
            if self.lets_through(platform, &name) {
                variables.insert(name, value);
            }
        }
        if let Some(terminal_name) = platform.terminal_name
            && !self.is_excluded(platform, OsStr::new(TERMINAL_NAME_VARIABLE))
        {
            variables.insert(TERMINAL_NAME_VARIABLE.into(), terminal_name.into());
        }
        for (name, value) in &self.variables {
            variables.insert(name.clone(), value.clone());
        }
        variables.into_sorted()
    }
}
```

First `lets_through` filters the app's variables. An app picks one of two kinds of environment. A cleared environment<sup> G8</sup>, the default, keeps only the default and added names or prefixes. An inherited environment<sup> G17</sup> keeps everything but the app's `TERM`, empty names and names containing `=`, such as the `=C:` in which Windows stores a drive's current directory. Exclusions apply to both. Then the platform's `TERM` is set, because the variable describes the pane<sup>G21</sup> and the app's own value would describe the outer terminal. Variables given with `with_variable` come last and win over exclusions too.

The platform rules are plain data in `env/defaults.rs`, so the Windows rules are tested on macOS and the reverse. With the Windows rules, a prefix `my_`, an exclusion `temp` and a variable `path=C:\new`:

| App's variable | Child gets | Why |
| --- | --- | --- |
| `Path=C:\old` | `path=C:\new` | Windows compares names ignoring ASCII case, so the explicit value replaces it. |
| `SYSTEMROOT=C:\Windows` | the same | A default name. |
| `Temp=no` | nothing | Excluded. |
| `MY_TOOL=1` | the same | Starts with the added prefix. |
| `Term=cygwin` | nothing | The app's `TERM` never passes, and Windows sets none. |
| `SHELL=no` | nothing | Not a Windows default. |

The list stops a secret from being handed on by accident. It is not a sandbox: it only decides what the pane<sup>G21</sup> itself hands over.

### 4.2 The program is looked for with the child's `PATH` and directory

A name without a separator is searched in the child's<sup>G7</sup> `PATH`, and any other path starts at the child's directory unless it is absolute. Using the app's own values could find a different program from the one the child's settings name.

**File: `crates/avandar-tui-pty/src/lookup.rs`**

```rust {3,10}
impl ProgramSearch<'_> {
    pub fn find(&self, program: &OsStr, kind_of: impl Fn(&Path) -> FileKind) -> Option<PathBuf> {
        if program.is_empty() || is_drive_relative(program) {
            return None;
        }
        if has_separator(program) {
            ...
        }
        std::env::split_paths(self.search_path?)
            .filter(|directory| directory.is_absolute())
            .flat_map(|directory| self.to_candidates(&directory.join(program)))
            .find(|candidate| kind_of(candidate) == FileKind::Executable)
    }
}
```

Empty and relative `PATH` entries are skipped, and a Windows path such as `C:tool` is not found, because either would let the app's current directory decide what runs. The file system is reached only through `kind_of`, so tests use a made-up disk.

Windows needs three more answers, all from `lookup/windows_programs.rs`. `split_path_extensions` reads `PATHEXT`, and falls back to `.COM;.EXE;.BAT;.CMD` when it names no usable ending. `is_command_script` says whether only `cmd.exe` can run the file, the case of §4.3. `is_console_program` reads the subsystem field of the program file's header [1]; the pane<sup>G21</sup> code added later refuses a program that is not for a console, because such a program would run outside the pane.

### 4.3 Arguments to a Windows `.cmd` or `.bat` script are quoted to survive `cmd.exe` twice and then the program

`cmd.exe` reads the line once for the script and again when the script passes `%*` on, and the program it calls then splits the text into arguments by its own rules [2]. `build_command_line` quotes each argument so that all three readings give back the original.

**File: `crates/avandar-tui-pty/src/lookup/cmd_shim.rs`**

```rust {7,8}
fn quote_for_cmd(argument: &str) -> Result<String, PtyError> {
    ...
    for character in argument.chars() {
        match character {
            '\\' => num_backslashes += 1,
            '"' => {
                quoted.extend(std::iter::repeat_n('\\', num_backslashes));
                quoted.push_str("\"\\^^^\"\"");
                num_backslashes = 0;
                continue;
            }
            _ => num_backslashes = 0,
        }
        quoted.push(character);
    }
    ...
}
```

A quote inside an argument closes the quoted part, appears as `\^^^"`, and opens the next part, so each pass through `cmd.exe` removes one layer of carets<sup>G5</sup> while `cmd.exe` operators stay inside quotes. The argument `say "hi"` travels like this:

| Reader | Text it leaves |
| --- | --- |
| Line as built | `"say "\^^^""hi"\^^^"""` |
| After the first `cmd.exe` pass | `"say "\^""hi"\^"""` |
| After the second pass | `"say "\""hi"\"""` |
| What the program's argument parser returns | `say "hi"` |

Line breaks, zero bytes, text that is not Unicode and lines over 8191 UTF-16 units are refused as `PtyError::Unsupported`. The unit test imitates all three readers and does not run `cmd.exe`, so tests that start real programs, added later, have to confirm that the imitation is accurate.

## 5. The bytes for a key or a paste depend on what was typed and on two settings of the child

This section is independent of §4. `key_to_bytes` and `paste_to_bytes` take `PaneModes` as a plain value: the two settings a child<sup>G7</sup> can change that alter input, application cursor keys<sup> G3</sup> and bracketed paste<sup> G4</sup>.

`key_to_bytes` returns what xterm sends [3]. It returns `None` for a key release, for anything held with Super, Hyper or Meta, and for keys with no bytes, so the app can still act on them.

| Key | Bytes |
| --- | --- |
| Control+C | `0x03` |
| Up | `ESC [ A`, or `ESC O A` when the child<sup>G7</sup> asked for application cursor keys<sup> G3</sup> |
| Shift+Up | `ESC [ 1 ; 2 A` |
| Alt+x | `ESC x` |

Windows reports AltGr<sup>G2</sup> as Control with Alt. There, both together with a character that is not an ASCII letter, digit or space send the character itself, so AltGr symbols can be typed.

A paste has its line breaks turned into Enter (`CR`), keeps tabs and loses every other control character.

**File: `crates/avandar-tui-pty/src/paste.rs`**

```rust {2,3,6}
pub fn paste_to_bytes(text: &str, modes: PaneModes) -> Vec<u8> {
    let typed = text_to_typed(text);
    if typed.is_empty() || !modes.is_bracketed_paste {
        return typed.into_bytes();
    }
    [PASTE_START, typed.as_bytes(), PASTE_END].concat()
}
```

When the child<sup>G7</sup> asked for bracketed paste<sup> G4</sup>, the text goes between `ESC [ 200 ~` and `ESC [ 201 ~`. `text_to_typed` has already removed the escape character, and U+009B, which stands for `ESC [` in one character, so an end marker inside the pasted text cannot close the paste: `a ESC [201~ b` arrives as `a[201~b` inside one pair of markers.

## 6. A child's output becomes a screen with history that survives app text, resizes and restarts

This section covers how bytes read from a child<sup>G7</sup> become a screen that can be scrolled, drawn and written to by the app.

### 6.1 From a chunk of child output to screen cells and query replies

The reads do not go straight to `vt100`, the emulator<sup>G12</sup> library. A scanner<sup>G25</sup> in front of it holds back anything unfinished, so the emulator is only ever between two characters or sequences. `screen/emulator.rs` is the only file that feeds it.

```mermaid
flowchart TD
    read["One read from the child, cut anywhere"]
    scan["OutputScanner::scan: whole pieces in order"]
    apply["Emulator::apply: feed vt100, collect terminal queries"]
    reply["Question::to_reply: bytes for the child"]
    view["ScreenView: the visible rows as PaneScreen"]
    read --> scan
    scan -->|"text, sequences, wide characters, counts"| apply
    apply -->|"query with the cursor position at that moment"| reply
    apply -->|"vt100 screen"| view
```

> *Only whole pieces<sup>G22</sup> reach the emulator<sup>G12</sup>. Replies are built here and sent by nothing yet.*
>
> **Diagram key**
>
> | | |
> | --- | --- |
> | **vt100** | The third-party terminal emulator<sup>G12</sup> library the crate uses. |

#### Step 1. `OutputScanner::scan`

It takes the bytes of one read and returns `Piece` values: a run of one-column text and escape sequences<sup> G13</sup>, one wide character<sup> G31</sup>, a counted command (insert cells<sup>G6</sup>, insert lines or scroll down) with its count, or a terminal query<sup> G29</sup>. Half a UTF-8 character or half a sequence stays in the scanner<sup>G25</sup> for the next read, up to 256 bytes; a longer sequence is dropped whole. Titles, clipboard requests, hyperlinks, images and other control strings are dropped here, because they are meant for the outer terminal, which a child<sup>G7</sup> must not reach through the pane<sup>G21</sup>. Without this step, app text or a resize arriving between two reads could land inside a sequence. It does not interpret cursor movement or color; those bytes pass on unchanged.

#### Step 2. `Emulator::apply`

It feeds the pieces<sup>G22</sup> to `vt100` in order. It runs after the scanner<sup>G25</sup> because three kinds of piece need the screen's current state: a wide character<sup> G31</sup> needs the cursor column (§6.3), a counted command needs the screen size (§6.6), and a query<sup>G29</sup> records where the cursor is after all output before it.

Malformed UTF-8, a literal U+FFFD and the three-column character U+17D8 would be skipped or misplaced by `vt100` 0.16. The scanner<sup>G25</sup> replaces each with the reserved<sup>G23</sup> U+FDD0, which takes one cell<sup>G6</sup>, and the view shows it as U+FFFD, so the next character keeps its column. Only a stray byte from `0x80` to `0x9F`, an old control character, is dropped without a replacement.

#### Step 3. `Question::to_reply`

Four queries get a reply: cursor position, device attributes<sup> G11</sup>, and the foreground and background colors. A color is reported only when the app supplied an RGB value in `PaneColors`; otherwise there is no reply, because a wrong color can make a child's<sup>G7</sup> text unreadable. Everything else a child asks stays unanswered.

Suppose one read ends `ab ESC [ 6` and the next is `n cd`. The first read draws `ab` and asks nothing. The second yields the query<sup>G29</sup> with the cursor at column 2, row 0, before `cd` is drawn, and the reply is `ESC [ 1 ; 3 R` (rows and columns count from 1).

#### Step 4. `ScreenView`

It presents `vt100`'s screen through the public `PaneScreen` trait: cells<sup>G6</sup>, cursor, text, wrapped<sup>G32</sup> rows, scroll position and modes<sup>G20</sup>. It hides the two reserved characters<sup> G23</sup> the scanner<sup>G25</sup> and emulator<sup>G12</sup> use between themselves: the replacement of step 2 and the filler of §6.3. An app's own tests can implement the same trait without a child<sup>G7</sup>.

### 6.2 Text the app adds lands below the child's output without overwriting rows the child keeps in place

`write_app_text` lets the app add its own lines to a pane<sup>G21</sup>, for example a notice after a program ends. A child<sup>G7</sup> may have limited scrolling to part of the screen (a **scroll region<sup> G26</sup>**), for instance to keep a status line at the bottom. Writing inside that region would overwrite the status line or drop scrolled rows.

**File: `crates/avandar-tui-pty/src/screen/emulator.rs`**

```rust {5,12}
impl Emulator {
    ...
    pub fn write_app_text(&mut self, text: &Text<'_>) {
        ...
        self.set_scroll_region(0, self.size().height - 1);
        self.start_fresh_row();
        let pieces = OutputScanner::default().scan(text_to_output(text).as_bytes());
        self.apply(pieces);
        self.scroll_cursor_up_to(bottom);
        // A region of one row, which only a shrinking resize can leave, comes
        // back as the whole screen.
        self.set_scroll_region(top, bottom);
        self.parser.process(&child_style);
    }
}
```

The region is lifted, the text is written on fresh rows through a second scanner<sup>G25</sup> (so a half sequence<sup>G13</sup> the child<sup>G7</sup> has pending is untouched), and then the region and the child's text style return. The cursor is left no lower than the region's last row, or the child's line feeds would neither move it nor scroll.

With rows `a b c d status` on a 5-row screen and a region of rows 1 to 4, writing `app` leaves `d`, `status`, `app` and two empty rows on the live screen<sup> G19</sup>, and scrolling to the oldest row shows `a b c d status`.

`vt100` does not report the region. The emulator<sup>G12</sup> reads it by moving the cursor to each row in turn and sending it far up and far down; from inside the region it stops at the region's edges. The cursor's row is restored afterwards.

The text cannot change a mode<sup>G20</sup>, because `text_to_output` removes control characters. On the alternate screen<sup> G1</sup>, which full-screen programs use and which has no history<sup>G16</sup>, rows scrolled off the top are lost.

### 6.3 A wide character that wraps still marks its row as wrapped

#### The Problem

`vt100` marks a row as continued only when its last column is filled. A two-column character that finds one column left moves to the next row and leaves that column empty, and a later copy would break the line there.

#### The Solution

The emulator<sup>G12</sup> first writes the reserved<sup>G23</sup> filler U+10FFFE into the empty column.

In a 6-column screen, `abcde` followed by the two-column Chinese character U+4E2D reads as `abcde` on row 0 and that character on row 1, with row 0 marked as wrapped<sup>G32</sup>. The filler never appears in text or cells<sup>G6</sup> read through `PaneScreen`, and a filler sent by a child<sup>G7</sup> is dropped by the scanner<sup>G25</sup>.

### 6.4 A shorter pane keeps the cursor's row, and a narrower one cuts no wide character in half on the live screen

#### The Problem

Left to itself, `vt100` resizes by cutting rows from the bottom, which is where a shell's prompt usually is. It would also leave half of a wide character<sup> G31</sup> at a new right edge.

#### The Solution

| | `vt100` alone | `Emulator::resize` |
| --- | --- | --- |
| Shorter pane<sup>G21</sup>, cursor below the new height | Rows leave at the bottom | Rows leave at the top into the history<sup>G16</sup> until the cursor's row fits; the rest are cut |
| Narrower pane<sup>G21</sup> through a wide character<sup> G31</sup> | The character is cut | That cell<sup>G6</sup> is cleared first |
| Hidden second screen (normal or alternate) | Resized as it is | Treated the same way as the visible one |

Only the live screen<sup> G19</sup> and the hidden second screen are repaired. Rows already in the history<sup>G16</sup> keep the width they were written with, so after a pane<sup>G21</sup> narrows, a history row can still report a two-column character in its last column.

A user who has scrolled back keeps their place. A 10 by 5 screen holding `l1` to `l5$` and shrunk to 3 rows shows `l3`, `l4`, `l5$`, and its history<sup>G16</sup> starts at `l1`. Rows leaving the alternate screen<sup> G1</sup> are dropped, since it has no history.

Moving those rows and clearing that cell<sup>G6</sup> takes cursor moves and erases. Feeding those to the child's<sup>G7</sup> emulator<sup>G12</sup> would corrupt a command it had read only in part. The scanner<sup>G25</sup> already prevents that state (§6.1), and the resize does not rely on it: the screen, and only the screen, is swapped into a temporary emulator, repaired there, and swapped back.

### 6.5 A new child starts below the old child's output, with the old child's settings turned off

`start_child` only prepares the screen and starts no program. It drops the scanner's<sup>G25</sup> unfinished bytes, returns to the normal screen, empties the alternate screen<sup> G1</sup>, turns off cursor-key, mouse, paste, origin and scroll-region settings, shows the cursor, clears the text style, moves to a fresh row and saves the cursor there. The history<sup>G16</sup> stays. A program started again in the same pane<sup>G21</sup> therefore cannot inherit a hidden cursor, a mouse mode<sup>G20</sup> or a saved cursor position.

### 6.6 A very large count in an insert or scroll command is cut to the screen's size

#### The Problem

For three commands (insert cells<sup>G6</sup>, insert lines, scroll down) `vt100` performs one step per unit of the count, up to 65535, which takes seconds.

#### The Solution

The scanner<sup>G25</sup> sets them apart, and the emulator<sup>G12</sup> cuts the count to the screen's columns or rows. Further steps change nothing, and a test compares the screen with an uncut run.

The emulator<sup>G12</sup> also keeps every size at least 2 by 2, since a wide character<sup> G31</sup> needs two columns and `vt100` cannot scroll a single row.

## 7. One character can lie over several cells, even on two rows

This section builds on the cells<sup>G6</sup> of §6. The drawing and copying code added later will call the search described here, so that a joined emoji is handled as one character.

`vt100` gives each code point<sup> G9</sup> that has a width its own cells<sup>G6</sup>, while joiners<sup>G18</sup> and combining marks<sup> G10</sup> attach to the cell before. A family of three people is therefore three cells with text. `find_clusters` joins the rows that continue into each other, cuts their text into grapheme clusters<sup> G15</sup> (the units a reader sees as one character [4]) and returns each cluster that covers more than one cell with text, with the row and column of each. A single wide character<sup> G31</sup> is not returned, because only the first of its two cells holds text.

A Windows console may break a row inside such a character without marking the row as wrapped<sup>G32</sup>, so one more rule applies.

**File: `crates/avandar-tui-pty/src/screen/clusters.rs`**

```rust {2,8-10,16}
pub fn does_row_continue(row: &CellRow<'_>, next_row: &CellRow<'_>) -> bool {
    if row.is_wrapped {
        return true;
    }
    let mut from_the_end = row.cells.iter().rev().filter(|cell| cell.columns > 0);
    let is_joined = from_the_end
        .by_ref()
        .take(2)
        .find(|cell| !cell.text.is_empty())
        .is_some_and(|cell| cell.text.ends_with(JOINER));
    is_joined
        && next_row
            .cells
            .first()
            .and_then(|cell| cell.text.chars().next())
            .is_some_and(is_emoji)
}
```

A row also continues when the last text in its final two cells<sup>G6</sup>, counting a wide character<sup> G31</sup> once, ends in a joiner<sup>G18</sup> and the next row starts with an emoji. Other scripts use the same joiner to shape letters, which is why the next row is checked. In a 5-column screen, `ab` followed by a family of three is found as one cluster<sup>G15</sup> at row 0 column 2, row 1 column 0 and row 1 column 2; the empty last column of row 0 is not part of it. Task ATK-47 (§11) tracks a case in which this rule joins two lines that should stay apart.

## 8. The supervisor turns a child's status and the time into one decision

This section is independent of the screen. `PaneSupervisor` has no clock and no process. Some apps start a child<sup>G7</sup> and ask it to resume<sup>G24</sup>, meaning to continue an earlier conversation, which the app names with an `Id` of its choosing. The caller passes the supervisor<sup>G28</sup> the status it saw, the current time, and whether something besides the exit proves that the child refused to resume.

```mermaid
stateDiagram-v2
    direction TB
    [*] --> Settled
    Settled --> Starting: note_spawned
    Starting --> Started: seen running once the grace period is over
    Starting --> Settled: ended or lost, decision returned
    Started --> Settled: ended or lost, decision returned
```

> *Every end leads back to Settled, where a further status gets no decision, so each end is reported once. `note_stopped` also returns to Settled from any state, without a decision.*
>
> **Diagram key**
>
> | | |
> | --- | --- |
> | **Settled** | No child<sup>G7</sup> is waiting for a decision. |
> | **Starting** | A child<sup>G7</sup> was started and has not yet been seen running once the grace period<sup> G14</sup> was over. |
> | **Started** | The child<sup>G7</sup> was seen running once the grace period<sup> G14</sup> was over. |
> | **note_spawned** | The call by which the caller says it started a child<sup>G7</sup>. |
> | **grace period<sup> G14</sup>** | How long a child<sup>G7</sup> must be seen running to count as started, 5 seconds by default. |
> | **lost** | Something else collected the child's<sup>G7</sup> exit status, so how it ended is unknown. |

| State when it ends | What was seen | Decision |
| --- | --- | --- |
| Started | Any exit | `Close`, or `Relaunch` when the app's settings ask for one |
| Starting | Exit code 0 | `Close` |
| Starting | Failure, was resuming<sup>G24</sup>, refusal proven, nothing yet submitted to the child<sup>G7</sup> | `RelaunchFresh`, and the `Id` is remembered as refused |
| Starting | Any other failure | `StartupFailed` |
| Either | Something else collected the child's<sup>G7</sup> exit status | `Lost` |

An `Unknown` status decides nothing, since the child<sup>G7</sup> may still be running. The grace period<sup> G14</sup> is 5 seconds by default: a child seen running at 4.999 seconds is still starting, and one seen at 5 seconds has started. A child that was never seen running that late counts as still starting however long it ran, so a caller has to pass `Running` to `observe` once the grace period is over. Apart from a proven refusal, a child that fails while starting is never started again by itself, so a broken installation cannot loop, and an early failure alone never counts as a refusal, so it cannot discard a saved conversation. After `note_submitted`, output may hold the user's own words, so no refusal is believed.

`next_deadline` returns the end of the grace period<sup> G14</sup> and keeps returning it, even once it is past, until `observe` sees the child<sup>G7</sup> ended, or running at or after that time. A caller must not wait on that value alone.

## 9. Error messages and debug output of environments and screen cells leave out private text

No `PtyError` variant has a field for a program, an argument, a directory, a variable or typed text, and `Display` writes a fixed sentence per variant, plus a count or, for `Unsupported`, a phrase fixed in the code. Six variants can carry the system's `io::Error` as their `source`; ATK-50 tracks completing the tests of this rule. `PaneEnvironment` prints only its kind and counts, and `PaneCell`, one cell<sup>G6</sup> of the screen, prints its style and width but not its text. `PaneSupervisor` and `PaneEnding::RelaunchFresh` do print the app's own `Id` values.

## 10. Decisions

- **On macOS and Linux, a child<sup>G7</sup> that gets only allowed variables receives locale settings by exact variable name, not by the `LC_` prefix.** The rejected prefix would also pass variables in which some terminals describe themselves, and any unrelated `LC_` name. Programs that commonly need a locale variable outside the list would be the case for revisiting it.
- **By default a child<sup>G7</sup> gets only allowed variables, and an app must ask to pass everything.** Inheriting by default was rejected because an app's environment often holds tokens. Apps that mostly need the full environment would be the case for changing it.
- **The child's<sup>G7</sup> output is split into whole pieces<sup>G22</sup> before the `vt100` emulator<sup>G12</sup> library reads it.** Feeding reads straight in was rejected because app text and resizes could then land inside a sequence<sup>G13</sup>, and queries would not carry the cursor of their moment. An emulator that reports partial state and queries itself would remove the need.
- **When a pane<sup>G21</sup> shrinks, its screen is adjusted in a second, temporary emulator<sup>G12</sup>.** Sending repair commands to the child's<sup>G7</sup> emulator was rejected because that is safe only while it holds no partly read command, and the resize would then depend on the scanner<sup>G25</sup> for it. A resize in `vt100` that keeps the cursor row and leaves no half character would replace it.
- **A shorter pane<sup>G21</sup> scrolls rows off the top until the cursor's row fits.** Cutting from the bottom was rejected because it removes the line the user is typing on.
- **While the app writes its own text, the child's<sup>G7</sup> limit on scrolling is removed, then restored.** Writing inside the region was rejected because it overwrites or drops the child's rows.
- **An argument that cannot reach a Windows command script unchanged is an error.** Removing or rewriting the characters was rejected because the program would receive different arguments from those given.
- **The supervisor<sup>G28</sup> receives the child's<sup>G7</sup> status and the time as arguments.** Letting it own a timer or poll the child was rejected because every rule can then only be tested with real processes.
- **The crate stays `publish = false` and out of the umbrella<sup>G30</sup>.** Releasing the pure parts first was rejected because a pane<sup>G21</sup> that cannot yet be started or drawn is not a complete capability.

## 11. Deliberately not handled

Starting, writing to, resizing and ending a child<sup>G7</sup> belong to `m7-pty-pane`. Drawing, selection, copying and mouse forwarding belong to `m7-pty-render`. Terminal queries<sup> G29</sup> other than the four in §6.1 are not answered.

`NO_COLOR` is not one of the default names, so a child<sup>G7</sup> that gets only allowed variables does not see it unless the app adds it. The pane<sup>G21</sup> specification leaves it out of the first release.

These known gaps are tracked in `docs/product-manager/tasks`:

| Task | What it will do | Where it is placed |
| --- | --- | --- |
| ATK-44 | Draw curses line-drawing characters and characters sent with the repeat command, which now arrive as letters or are lost | `m7-pty-render`, before the crate can be published |
| ATK-45 | Keep soft wraps when only the height changes | `m7-pty-render` |
| ATK-46 | Stop panics at the largest pane<sup>G21</sup> widths | Not placed in a slice<sup>G27</sup> |
| ATK-47 | Keep a hard line break after a joiner<sup>G18</sup> at a line end | `m7-pty-render` |
| ATK-48 | Keep combining marks<sup> G10</sup> that follow a character shown as U+FFFD | Not placed in a slice<sup>G27</sup> |
| ATK-49 | Ignore `PATHEXT` entries that are path fragments | Not placed in a slice<sup>G27</sup> |
| ATK-50 | Settle and test what the `Debug` text of pane<sup>G21</sup> errors prints, and complete the tests of their messages | `m7-pty-pane` |
| ATK-51 | Move a saved cursor with its rows when a pane<sup>G21</sup> gets lower | Not placed in a slice<sup>G27</sup> |
| ATK-52 | Answer the cursor position relative to the scroll region<sup> G26</sup>, not the whole screen, when origin mode<sup>G20</sup> is on | Not placed in a slice<sup>G27</sup> |

## Decisions made for you

### PX1 Size of a change

Keep each change independently testable. Split large crates by module family and move real callers early so interface gaps surface in time. Each app’s changes run in order because they share files.

### PX2 Shared edits

Only disjoint registration rows and derived lockfile updates may overlap. Order shared code, feature keys, glue and tests explicitly. Rebase the later change, reconcile both sets of rows, regenerate and inspect the lockfile, and rerun checks on the combined result.

### PX9 Panes and child lifetime

Support bounded replies to split terminal queries<sup> G29</sup>, caller-provided colors and environment prefixes. Default to a cleared allowlist and offer inheritance with exclusions explicitly. Use staged, retryable cleanup. Keep the Unix session leader uncollected until no live member remains, including commands given their own groups by interactive shells. Verify Windows cleanup separately.

### PX10 Dependency choices as amended by PX15 and PX23

Use `vt100` 0.16 with the existing mouse screen exception and `walkdir` 2 for the tree walker. Keep process dependencies private. `process-wrap` 11.1 is for Windows tasks only, and the toolkit has no direct `nix` dependency. Check Rust 1.88 with all features.

### PX14 Crate boundaries

The design uses one roadmap and seven crate specifications with shared interfaces. Apps move after the capabilities they use, with Rust 1.88. The brain upgrade can start independently. Platform behavior and the editor choice require evidence in the slices<sup>G27</sup> that own them.

### PX16 Source text and display width

Draw an emoji family as its first person because its full form measures two, six or eight cells<sup>G6</sup> across terminals. Preserve its original cluster<sup>G15</sup> in storage, editing and copying, including soft wraps and split spans. Keep non-emoji joiners<sup>G18</sup> and emulator<sup>G12</sup> cell positions.

### PX17 Visible behavior during adoption

Enable forwarding when a pane<sup>G21</sup> can accept multiline paste. Check function keys, modified arrows and cleanup in dif. Keep a pane open when the system cannot determine whether the child<sup>G7</sup> has ended in brain.

### PX19 Complete capabilities only

Keep a new crate at `publish = false` and outside the umbrella<sup>G30</sup> until its first complete capability passes its checks. Style and read-only documents qualify separately from later extensions. Test features in every crate and package publishable crates with their dependencies. Publication requires separate approval.

### PX20 Verification and integration

Keep encoding pure. Cover split child<sup>G7</sup> queries, environment policy, paste encoding, emulator<sup>G12</sup> clusters, command lookup and redacted diagnostics. This slice<sup>G27</sup> opens no terminal and starts no child.

### PX24 Approval for planning

The revised roadmap and seven crate specifications are approved for the user as the basis for writing plans. This covers technical design only. Releases, merges, signed-in access, changes to recorded user choices and closeout retain their separate approval requirements.

### PX73 Exact locale names for a cleared pane

On macOS and Linux, a cleared pane<sup> G8</sup> passes `LANG` and these exact locale names by default: `LC_ALL`, `LC_COLLATE`, `LC_CTYPE`, `LC_MESSAGES`, `LC_MONETARY`, `LC_NUMERIC`, `LC_TIME`, `LC_ADDRESS`, `LC_IDENTIFICATION`, `LC_MEASUREMENT`, `LC_NAME`, `LC_PAPER`, `LC_TELEPHONE`. It has no default prefixes. This keeps the outer terminal’s identity and unrelated variables out of the child’s<sup>G7</sup> environment while preserving locale settings. The pane<sup>G21</sup> supplies its own `TERM`.

Apps can add a missing name explicitly. A caller-supplied prefix still permits every matching name subject to the existing exclusions and `TERM` rule. Explicit values, inheritance and Windows defaults are unchanged.

## 12. Open questions

There are no open questions for the reviewer.

## 13. Sources

[1] Microsoft, "PE Format". https://learn.microsoft.com/en-us/windows/win32/debug/pe-format

[2] Microsoft, "Parsing C command-line arguments". https://learn.microsoft.com/en-us/cpp/c-language/parsing-c-command-line-arguments

[3] T. E. Dickey, "XTerm Control Sequences". https://invisible-island.net/xterm/ctlseqs/ctlseqs.html

[4] Unicode Consortium, "Unicode Text Segmentation", Unicode Standard Annex #29. https://www.unicode.org/reports/tr29/

<div style="page-break-before: always"></div>

## Appendix A. Manual testing

<small>

There is no screen to look at yet: nothing starts a child<sup>G7</sup> or draws a pane<sup>G21</sup>. The steps below run this change's code through its tests.

1. In a fresh checkout, install a Rust toolchain from rustup.rs. No database, app or sign-in is involved.
2. Run the crate's tests and its two compiled examples. Everything passes.

   ```sh
   cargo test -p avandar-tui-pty
   ```

3. Run one area at a time while reading its section. For §4:

   ```sh
   cargo test -p avandar-tui-pty --lib env::
   ```

   ```sh
   cargo test -p avandar-tui-pty --lib lookup::
   ```

4. For §5:

   ```sh
   cargo test -p avandar-tui-pty --lib keys::
   ```

   ```sh
   cargo test -p avandar-tui-pty --lib paste::
   ```

5. For §6 and §7:

   ```sh
   cargo test -p avandar-tui-pty --lib screen::
   ```

   ```sh
   cargo test -p avandar-tui-pty --lib queries::
   ```

6. For §8:

   ```sh
   cargo test -p avandar-tui-pty --lib supervise::
   ```

7. Lint for this platform, then for Windows and Linux after adding both targets with `rustup target add`.

   ```sh
   cargo clippy -p avandar-tui-pty --all-targets -- -D warnings
   ```

   ```sh
   cargo clippy -p avandar-tui-pty --all-targets --target x86_64-pc-windows-msvc --target x86_64-unknown-linux-gnu -- -D warnings
   ```

8. Confirm the umbrella<sup>G30</sup> does not include the crate. The command prints `0`.

   ```sh
   cargo tree -p avandar-tui-kit --all-features | grep -c avandar-tui-pty
   ```

</small>

<div style="page-break-before: always"></div>

## Appendix B. Glossary

<small>

| Term | Meaning |
| --- | --- |
| **G1** Alternate screen | A second screen that full-screen programs such as editors draw on; it keeps no history<sup>G16</sup>. The other is the normal screen. |
| **G2** AltGr | A key on many non-US keyboards used to type extra symbols; Windows reports it as Control with Alt. |
| **G3** Application cursor keys | A setting a child<sup>G7</sup> can turn on so that arrow keys, Home and End reach it as different bytes. |
| **G4** Bracketed paste | A setting a child<sup>G7</sup> can turn on so that pasted text arrives between two markers, which tells it apart from typing. |
| **G5** Caret | The `^` character, which `cmd.exe` uses to make the next character ordinary text. |
| **G6** Cell | One character position on a terminal screen. |
| **G7** Child | The program that runs inside a pane<sup>G21</sup>, such as a shell. |
| **G8** Cleared environment (cleared pane) | The default set of variables for a child<sup>G7</sup>: only those the platform's allow list or the app names, plus the pane's<sup>G21</sup> own `TERM` on macOS and Linux. |
| **G9** Code point | One Unicode number. What a reader sees as one character can be made of several. |
| **G10** Combining mark | A code point<sup> G9</sup>, such as an accent, drawn on top of the character before it. |
| **G11** Device attributes | A terminal query<sup> G29</sup> with which a program asks what kind of terminal it is talking to. |
| **G12** Emulator | Code that reads a program's output as a terminal would and keeps the resulting screen. This crate uses the `vt100` library. |
| **G13** Escape sequence (sequence) | A short run of bytes, starting with the escape character, that tells a terminal to move the cursor, change color or the like. |
| **G14** Grace period | How long a new child<sup>G7</sup> must be seen running before it counts as started. |
| **G15** Grapheme cluster (cluster) | A run of code points<sup> G9</sup> that a reader sees as one character, such as a family emoji. |
| **G16** History | Rows that have scrolled off the top of a pane<sup>G21</sup>, which the user can scroll back to. |
| **G17** Inherited environment | The choice to give a child<sup>G7</sup> all the app's variables except its `TERM`, empty names, names containing `=`, and excluded names. |
| **G18** Joiner | The invisible Unicode code point<sup> G9</sup> U+200D, which asks for its neighbors to be drawn as one character. |
| **G19** Live screen | What the child<sup>G7</sup> is showing now, as opposed to the history<sup>G16</sup> the user may have scrolled back to. |
| **G20** Mode | A setting of a terminal that the program inside it turns on or off, such as whether the cursor is hidden or the mouse is reported. |
| **G21** Pane | A rectangle of a terminal app in which another program believes it has a terminal to itself. |
| **G22** Piece | One whole unit of a child's<sup>G7</sup> output, handed to the emulator<sup>G12</sup> only once all its bytes have arrived. |
| **G23** Reserved character (reserved, reserved filler) | A code point<sup> G9</sup> Unicode never assigns to text, which this crate puts on the screen as an internal marker. |
| **G24** Resume (resuming, resumed) | To have a newly started child<sup>G7</sup> continue an earlier conversation. |
| **G25** Scanner | The code that splits a child's<sup>G7</sup> output into whole pieces<sup>G22</sup> before the emulator<sup>G12</sup> reads it. |
| **G26** Scroll region | The rows a child<sup>G7</sup> has limited scrolling to, for example to keep a status line fixed at the bottom. |
| **G27** Slice | One planned change in the toolkit's roadmap, named like `m7-pty-pane`. |
| **G28** Supervisor | The part that decides what should happen when a child<sup>G7</sup> ends. |
| **G29** Terminal query (query) | A sequence<sup>G13</sup> with which a program asks its terminal something, such as where the cursor is, and expects a reply. |
| **G30** Umbrella crate (umbrella) | `avandar-tui-kit`, the one crate an app can depend on to get the toolkit's other crates. |
| **G31** Wide character | A character that takes two cells<sup>G6</sup>, such as a Chinese character or most emoji. |
| **G32** Wrapped (soft wrap) | Said of a row whose line carries on to the next row because it did not fit, so copying must not break it there. |

</small>
