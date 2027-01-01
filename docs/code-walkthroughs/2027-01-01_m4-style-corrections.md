# A selected row that shows on near-black backgrounds, and one stretch of original text for each character drawn

<small>Prepared January 1, 2027</small>

<small>

> <table border="0">
> <tr><th colspan="2">Files</th><th colspan="2">Lines</th></tr>
> <tr><td>Changed (total)</td><td>21</td><td>Insertions (+)</td><td>1,831</td></tr>
> <tr><td>Added</td><td>13</td><td>Deletions (-)</td><td>175</td></tr>
> <tr><td>Deleted</td><td>0</td><td>Net change</td><td>+1,656</td></tr>
> </table>

</small>

## 1. Purpose

The styling code of the widgets crate<sup> G20</sup> decides the colors of a terminal app and, because terminals disagree about how wide some characters are, rewrites
those characters before drawing them. Two parts of it had defects. On a pure
black terminal, the background behind a selected row was `#060606`, so a person
could not tell which row was selected. Separately, when a line held an invisible
character between certain others, such as a zero-width space<sup> G22</sup> between flag
letters<sup> G5</sup>, one flag on screen could stand for two different stretches of the
original text. Copying from the screen relies on knowing which stretch of the original each
thing drawn came from. Two functions that shorten a line to fit could also cut
the same text in different places. The same
rewriting<sup>G12</sup> also slowed down with the square of the line's length on some input.

This change:

- Makes the selected row's background visible on black and near-black terminals (§4).
- Gives each character a person sees on screen exactly one stretch of the original text, with rewriting<sup>G12</sup> time proportional to line length (§5).
- Makes wrapping time proportional to line length when it must leave out characters too wide to fit a row (§6).

## 2. Background technical context

```text
crates/
└── avandar-tui-widgets/   (changed)
    └── src/
        └── style/         (changed)
            ├── theme.rs   (changed)
            ├── oklab.rs
            ├── width.rs   (changed)
            ├── wrap.rs    (changed)
            ├── fit.rs
            ├── portable.rs (changed)
            └── portable/        (new)
                ├── rewrite.rs   (new)
                ├── rules.rs     (new)
                ├── settle.rs    (new)
                └── stand_in.rs  (new)
```

<small>

| Unit | What it is |
| --- | --- |
| `avandar-tui-widgets` | The toolkit's library of parts for drawing a terminal app, which apps call from their own code. The umbrella crate<sup> G18</sup> `avandar-tui-kit` re-exports it as an optional feature. |
| `style` | The crate's module for colors and text: how text looks, how many screen columns (cells<sup>G2</sup>) it takes, and how it wraps. It never reads or writes the terminal. |
| `theme.rs` | Gives each purpose, such as a selected row or an error, its colors and text effects. An app builds the theme<sup>G17</sup> from the background color its terminal reports. |
| `oklab.rs` | Converts colors to and from Oklab<sup>G8</sup>, a color space that measures how light a color looks. `theme.rs` calls it. |
| `width.rs` | Counts the cells<sup>G2</sup> text takes. Also rewrites a plain string so that terminals agree on its width. |
| `wrap.rs` | Breaks a styled line into rows that remember where their text came from, so an app can copy a selection. |
| `fit.rs` | Cuts a string or a styled line to a number of cells<sup>G2</sup>, ending it in `…`. |
| `portable.rs` | Turns a styled line into the list of pieces to draw, which `wrap.rs` and `fit.rs` read. |
| `portable/` | The files behind `portable.rs`: the rules that rewrite<sup>G12</sup> text terminals disagree about, and the steps that apply them to a whole line. |
| `rewrite.rs` | Applies the rewriting<sup>G12</sup> rules to a whole line until nothing changes. |
| `rules.rs` | Says what one grapheme<sup>G6</sup> is rewritten<sup>G12</sup> to. |
| `settle.rs` | Leaves out graphemes<sup>G6</sup> wider than a row, when wrapping. |
| `stand_in.rs` | Builds the short substitute<sup>G16</sup> that wrapping reads in place of a long grapheme<sup>G6</sup>. |

</small>

## 3. Shape of the solution

The change has two independent parts. The first is a few lines in the theme<sup>G17</sup>,
the code that picks colors: on a dark background, the color behind a selected
row now has a minimum lightness (§4).

The second is in the code that turns a line of text into what is drawn. A
terminal app works with **graphemes<sup>G6</sup>**: a grapheme is what a person sees as one
character, even when it is several Unicode code points<sup> G3</sup>, such as a letter with a
separate accent. The toolkit rewrites graphemes that terminals disagree about
before drawing them. Removing or replacing code points can leave neighbors that
now form one new grapheme. The old code rewrote the original graphemes one at a
time and tried to repair each join as it went. The new code rewrites the whole
line, splits the **result** into graphemes, and repeats until nothing changes.
Every code point of the result remembers which byte of the original it came
from.

Wrapping does one more thing when it meets a grapheme<sup>G6</sup> wider than the row. It
leaves that grapheme out, and its two neighbors, now side by side, may form one
grapheme.

```mermaid
%%{init: {'flowchart': {'wrappingWidth': 400, 'rankSpacing': 40}}}%%
flowchart TD
    A["A wrapping, cutting or<br/>line-rewriting function<br/>receives a line"] --> B["rewrite.rs applies the rules in rules.rs<br/>to the whole text until it stops changing"]
    B --> C{"Is a drawn<br/>grapheme wider<br/>than the row?"}
    C -->|"No"| E["portable.rs lists the drawn graphemes,<br/>each with one range of source bytes"]
    C -->|"Yes, only when wrapping"| D["settle.rs leaves it out and rejoins<br/>its neighbors, comparing long graphemes<br/>through a short substitute from stand_in.rs"]
    D --> E
    E --> F["wrap.rs breaks the list into rows,<br/>fit.rs cuts it to a width"]
```

> *Every function that wraps, cuts or rewrites a styled line gets its drawn graphemes<sup>G6</sup> from this one path. Only wrapping leaves some out, so only its list can differ from the others.*
>
> **Diagram key**
>
> | | |
> | --- | --- |
> | **`rules.rs`** | Says what one grapheme<sup>G6</sup> is rewritten<sup>G12</sup> to. It is in `style/portable/`, as are the next three. |
> | **`rewrite.rs`** | Applies those rules to a whole line until nothing changes. |
> | **`settle.rs`** | Leaves out graphemes<sup>G6</sup> wider than a row. |
> | **`stand_in.rs`** | Builds the short substitute<sup>G16</sup> for a long grapheme<sup>G6</sup>. |
> | **`portable.rs`, `wrap.rs`, `fit.rs`** | Files under `style/`: they list the drawn graphemes<sup>G6</sup>, wrap them into rows, and cut them to a width. |

`text_to_portable`, which rewrites a plain string, calls `rewrite` directly and
needs only the resulting text, not the list. `truncate_to_width`, which
shortens a plain string, goes through `text_to_portable`.

## 4. On near-black backgrounds the selected row's background now has a minimum lightness

### The Problem

When the terminal reports its background color, the theme<sup>G17</sup> marks a selected row
with a **band<sup>G1</sup>**: the terminal's own background color, moved a fixed step toward
the text color. The step is 0.125 of lightness in Oklab<sup>G8</sup> [1], a color space built
so that equal steps in its lightness number look like roughly equal steps to a
person. Near black that assumption gives a band too close to the background to
see. On `#000000` the band was `#060606`, a contrast ratio<sup> G4</sup> of 1.04 against the
background by the WCAG definition [2], where 1.00 is no difference at all.

![The same four list rows on a black terminal, twice. On the left the band behind the second row is almost invisible. On the right it is a clear dark gray.](walkthrough-assets/selected-row-on-black.png)

> *The second row of each list is selected. These are the band<sup>G1</sup> colors the theme<sup>G17</sup> returns for a `#000000` background before and with this change, drawn in the xterm.js terminal emulator.*

### The Solution

**File: `crates/avandar-tui-widgets/src/style/theme.rs`**

```rust {7}
impl Theme {
    ...
    pub fn from_background(background: Option<Color>, is_color_disabled: bool) -> Self {
        ...
        let band_color = if palette == Palette::Dark {
            Oklab::from_color(color).map_or(color, |lab| {
                let lightness = (lab.lightness + step).clamp(DARK_BAND_LIGHTNESS_FLOOR, 1.0);
                Oklab { lightness, ..lab }.to_color()
            })
        } else {
            shift_lightness(color, step)
        };
        ...
    }
    ...
}
```

The highlighted line raises the band's<sup>G1</sup> lightness to at least
`DARK_BAND_LIGHTNESS_FLOOR`, which is 0.25. Only the lightness is clamped, so a
tinted background keeps its tint in the band. The floor changes the result only
when the background's own lightness is below 0.125, which for grays means
`#060606` and darker. A `#282C34` background and every light background get the
same band as before.

| Background | Band before | Band now | Contrast now |
| --- | --- | --- | --- |
| `#000000` | `#060606` | `#222222` | 1.32 |
| `#060606` | `#212121` | `#222222` | 1.27 |
| `#070707` | `#222222` | `#222222` | 1.27 |
| `#282C34` | `#484C55` | `#484C55` | unchanged |

The test `near_black_bands_meet_contrast` checks all 343 backgrounds whose red,
green and blue are each 0 to 6. It requires a ratio of at least 1.30 on pure
black and 1.25 on the others.

## 5. Each character drawn on screen now stands for exactly one stretch of the original text

This strand is independent of §4. It concerns how a line of text is
drawn, and how an app copies text back out of what was drawn. A
**wrapped row<sup> G21</sup>** (`WrappedRow`) is one of the rows a line of text is drawn as at a given width.
For any column<sup>G2</sup> of the row, `source_at(column)` answers which bytes of the
original line are drawn there, and an app copies a selection by slicing the
original with those answers.

### 5.1 The two columns of one drawn flag could point to different stretches of the original

#### The Problem

A flag emoji is two "regional indicator<sup> G5</sup>" letters side by side, and terminals
pair such letters from the left. Take this line, written as code points<sup> G3</sup>:

| Source bytes | Code point | What it is |
| --- | --- | --- |
| 0 to 4 | U+1F1FA | Flag letter<sup> G5</sup> U |
| 4 to 7 | U+200B | Zero-width space<sup> G22</sup>, which takes no cells<sup>G2</sup> and is removed |
| 7 to 11 | U+1F1F8 | Flag letter<sup> G5</sup> S |
| 11 to 15 | U+1F1E8 | Flag letter<sup> G5</sup> C |
| 15 to 16 | `x` | The letter x |

A range such as 0 to 4 includes byte 0 and stops before byte 4.

In the original, S and C are a pair, because the space separates U from them.
Once the space is removed, a terminal pairs U with S and leaves C alone. The old
code kept the original's grouping, U as one grapheme<sup>G6</sup> and S with C as the next. Wrapped to four
columns, column<sup>G2</sup> 0 answered bytes 0 to 7 and column 1, the other half of the same
drawn flag, answered bytes 7 to 15. `truncate_to_width`, which shortens a
plain string, cut the text to three columns as the U-S flag and an ellipsis.
`truncate_line`, which shortens a styled line, cut the same text, split into two
colors, as the letter U and an ellipsis.

#### The Solution

The drawn graphemes<sup>G6</sup> are now found in the rewritten<sup>G12</sup> text, not in the original.
The U-S flag is one drawn grapheme that owns bytes 0 to 11, the letter C owns
11 to 15, and `x` owns 15 to 16. Both shortening functions now cut after the
flag. The tests `drawn_flag_owns_one_range` and `the_drawn_flag_is_cut_whole`
check this with the line in one color and in two.

### 5.2 The rewriting rules run over the whole line until no rule changes it

The rules for a single grapheme<sup>G6</sup> are the same as before, apart from the very
long graphemes of §6.3: a control character becomes a
space, joined emoji become the first one, variation selectors<sup> G19</sup> and skin tones are
dropped, a grapheme with no cells<sup>G2</sup> is removed, and a letter with a separate mark
becomes one code point<sup> G3</sup> where the crate's table for Latin, Greek, Cyrillic and kana has one. They moved to `portable/rules.rs`.
What is new is the loop around them.

**File: `crates/avandar-tui-widgets/src/style/portable/rewrite.rs`**

```rust {3,10,11}
/// `text` rewritten until no rule changes it. `None` when none does.
pub fn rewrite(text: &str) -> Option<Draft> {
    (!is_stable(text)).then(|| Draft::from_text(text).into_stable())
}
...
impl Draft {
    ...
    /// Passes over the text until one changes nothing.
    pub fn into_stable(mut self) -> Self {
        while !is_stable(&self.text) {
            self = self.rewritten();
        }
        self
    }
    ...
}
```

A `Draft` is the text as far as it has been rewritten<sup>G12</sup>, plus one origin<sup>G9</sup> record
per code point<sup> G3</sup>. Text is **stable<sup>G15</sup>** when no rule would change any of its
graphemes<sup>G6</sup>. Returning `None` for text that is already stable lets
`text_to_portable` hand back the caller's own string without allocating.

The loop has no pass counter. The module's comment argues that it still ends
quickly, because at most two passes change anything. The first pass removes
everything with no cells<sup>G2</sup>, removes emoji joiners and replaces control characters.
The second pass can only meet graphemes<sup>G6</sup> made of what the first one left, and the only
change it can make that moves a grapheme boundary<sup> G7</sup> is removing a skin tone from
an emoji, which can let two flag letters<sup> G5</sup> pair. Pairs of flag letters do not change again.

An input that needs both passes is flag letter<sup> G5</sup> U, a zero-width space<sup> G22</sup>, a skin
tone and flag letter S (15 bytes):

| Step | Graphemes | What happened |
| --- | --- | --- |
| Original | U, zero-width space<sup> G22</sup>, skin tone, S | Nothing yet |
| Pass 1 | U with skin tone, S | The zero-width space<sup> G22</sup> is removed, so the tone now attaches to U |
| Pass 2 | U-S flag | The tone is dropped from U, and U now pairs with S |

The result is one drawn flag that owns bytes 0 to 15.

### 5.3 Every code point of the result remembers its source byte and its style

Each origin<sup>G9</sup> holds two numbers: the byte where the code point's<sup> G3</sup> source starts,
and the byte of the character whose span<sup>G14</sup> gives it its color. A **span** is a run
of a line that has one style.

**File: `crates/avandar-tui-widgets/src/style/portable/rewrite.rs`**

```rust {5-7,15-18}
impl Draft {
    ...
    fn push_rewritten(&mut self, cluster: &str, origins: &[Origin]) {
        ...
        if drawn == cluster {
            self.origins.extend_from_slice(origins);
            return;
        }
        ...
        let style_offset = cluster
            .chars()
            .zip(origins)
            .find(|(character, _)| !is_variation_selector(*character))
            .map_or(origins[0].style_offset, |(_, origin)| origin.style_offset);
        self.origins.push(Origin {
            style_offset,
            ..origins[0]
        });
        ...
    }
}
```

A grapheme<sup>G6</sup> that no rule touches keeps a separate origin<sup>G9</sup> for each code point<sup> G3</sup>.
That is what lets a later pass split it: in §5.1, S and C were one grapheme of
the original, and their own offsets 7 and 11 are still there when they end up in
different drawn graphemes. A grapheme that is rewritten<sup>G12</sup> gives its first drawn
code point the start of the whole grapheme, so that `é` composed from `e` and a
separate accent stands for both.

Only start offsets are recorded. The ends are filled in afterwards, once it is
known what is drawn.

**File: `crates/avandar-tui-widgets/src/style/portable.rs`**

```rust
fn close_sources(clusters: &mut [PortableCluster<'_>], text_len: usize) {
    let mut end = text_len;
    for cluster in clusters.iter_mut().rev() {
        cluster.source.end = end;
        end = cluster.source.start;
    }
    if let Some(first) = clusters.first_mut() {
        first.source.start = 0;
    }
}
```

Each range ends where the next one starts. So in this list every source byte belongs to
exactly one drawn grapheme<sup>G6</sup>. A code point<sup> G3</sup> removed from a grapheme that is still drawn
belongs to that grapheme. A grapheme removed whole belongs to the one before it, or to the
first one when it is at the very start. Breaking the list into rows then drops the
whitespace at a break, which belongs to no row. In this code a
`PortableCluster` is one drawn grapheme with its width and source range<sup> G13</sup>.

The drawn grapheme<sup>G6</sup> takes its color from the first code point<sup> G3</sup> of the original
that has a part in it. A
variation selector<sup> G19</sup> (a code point that asks for the text or emoji form of the
character before it) is removed and no longer counts: a red selector followed by
a blue Japanese sound mark is now drawn blue.

### 5.4 The stretch of original text behind a drawn character can now split a character of the original

Every range starts and ends between code points<sup> G3</sup>, so slicing the original with it
is always valid UTF-8. It need not fall between the original's graphemes<sup>G6</sup>. In
§5.1 the flag's range ends at byte 11, in the middle of the original's S-C pair.
Before this change ranges always fell between original graphemes, so this is the
behavior an app that copies text has to allow for.

The contract in `docs/widgets.md` is that the app takes one slice, from the
start of the first selected cell's<sup>G2</sup> range to the end of the last one's, and then
moves only those two outer ends out to grapheme boundaries<sup> G7</sup> of the original, once
for the whole selection. Widening each cell on its own would give two
neighboring drawn graphemes<sup>G6</sup> overlapping bytes, and joining such pieces would
copy text twice.

### 5.5 Rewriting takes time in proportion to the line's length

#### The Problem

The old code joined a rewritten<sup>G12</sup> grapheme<sup>G6</sup> to the one before it by building a new
string from both and rewriting that string. When each addition joined the same
grapheme, each step re-read everything collected so far. The input below does
that: `x`, then a zero-width space<sup> G22</sup> and a halfwidth Japanese sound mark (U+200B
U+FF9E) repeated. Each mark attaches to the text before it once the space is
gone. Measured with `text_to_portable` in release builds of the old and new
code:

| Line length | Before | Now |
| --- | --- | --- |
| 24 KB | 272 ms | 0.31 ms |
| 48 KB | 1.09 s | 0.62 ms |
| 96 KB | 4.48 s | 1.26 ms |
| 192 KB | 16.6 s | 2.57 ms |

#### The Solution

The new code reads the text a fixed number of times and fills in every range's
end in one pass over the graphemes<sup>G6</sup>. Giving the drawn graphemes their colors was
also slower than needed, because the code searched the span<sup>G14</sup> list once for each
grapheme. `to_spans_from`, which turns drawn graphemes back into colored spans,
now walks the span list forward, and `wrap_line_to_rows` carries its place in
that list from one row to the next. The test
`span_ends_are_compared_once_across_all_rows` bounds the comparisons by the
number of spans plus the number of drawn graphemes.

`portable_rows_match_the_seeded_reference` compares the new code on 4,096
generated lines, at widths 1 to 7, with a short and slow version that applies
the rules to the whole string until it stops changing and, for wrapping, leaves out the
first grapheme<sup>G6</sup> that is too wide and starts again. It also checks that the
ranges in each row follow one another without gaps or overlaps. The slow version
uses the same per-grapheme rules, so the comparison tests the code around
them, not the rules.

## 6. Wrapping leaves out characters too wide for a row without re-reading a very long character at each join

This strand continues §5 and covers the branch in the figure of §3 that only
wrapping takes. A grapheme<sup>G6</sup> wider than the row, for example a two-column<sup>G2</sup> Chinese
character wrapped to one column, cannot be drawn. Removing it puts its two
neighbors side by side, and they may now be one grapheme, which may itself be
too wide.

### 6.1 A stack keeps what is drawn and rejoins neighbors from left to right

`leave_out_overwide` reads the drawn graphemes<sup>G6</sup> from left to right and keeps the
drawable ones on a stack. Each new one is compared only with the top of the
stack. Each entry of the stack, a `Kept`, holds one grapheme with its origins<sup>G9</sup>
and its width.

**File: `crates/avandar-tui-widgets/src/style/portable/settle.rs`**

```rust {6-9}
impl Settler {
    fn place(&mut self, cluster: Draft) {
        let mut pending = vec![cluster];
        while let Some(cluster) = pending.pop() {
            ...
            match self.find_joined_stand_in(&cluster.text) {
                Some(short_stand_in) => self.join(short_stand_in, cluster, &mut pending),
                None => self.keep_apart(cluster),
            }
        }
    }
    ...
}
```

`find_joined_stand_in` answers whether the next grapheme<sup>G6</sup> joins the last one
kept. The stand-in<sup>G16</sup> it returns is the short substitute string that §6.2 explains.

```mermaid
flowchart TD
    A["Take the next waiting grapheme"] --> B{"Does it form one grapheme with the last one kept?"}
    B -->|"No"| C{"Is it wider than the row?"}
    C -->|"No"| D["Keep it on top of the stack"]
    C -->|"Yes"| E["Leave it out, and record on the last one kept the byte where the left-out one started"]
    B -->|"Yes"| F["Join the two, and put any code points left over back on the waiting list"]
    F --> G{"Is the joined grapheme wider than the row?"}
    G -->|"No"| H["Keep the joined grapheme"]
    G -->|"Yes"| I["Remove it, which exposes the one kept before it"]
```

> *Removing a joined grapheme<sup>G6</sup> exposes an earlier one, so a chain of joins is followed as far as it goes.*

For a trace, let K be a Devanagari consonant with its vowel-suppressing mark
(U+0915 U+094D, one cell<sup>G2</sup>) and W a Chinese character (U+6F22, two cells). Wrap
K W K W K to one column. Two K's side by side form one two-cell grapheme<sup>G6</sup>.

| Next grapheme (source bytes) | Last one kept | Outcome |
| --- | --- | --- |
| K (0 to 6) | none | Kept |
| W (6 to 9) | K | Does not join, too wide: left out |
| K (9 to 15) | K | Joins into a two-cell<sup>G2</sup> grapheme<sup>G6</sup>: both leave |
| W (15 to 18) | none | Too wide: left out |
| K (18 to 24) | none | Kept |

One K is drawn, and it owns bytes 0 to 24. Which of two
too-wide graphemes<sup>G6</sup> is left out first decides what the other one joins, so the
code always works from left to right.
`what_is_too_wide_is_left_out_from_left_to_right` checks that order.

The step that fills each row now always takes at least one grapheme<sup>G6</sup>. No grapheme
wider than the row should reach that step, so this only guarantees that wrapping
ends if one did.

### 6.2 Wrapping reads a short substitute string instead of a very long character

A grapheme<sup>G6</sup> can grow very long without getting wider. In Khmer script, a
consonant written under another (joined by the sign U+17D2) takes no cell<sup>G2</sup> of its
own, so a one-cell grapheme can hold thousands of consonants. The old code re-read the kept
grapheme at every join, which took quadratic time in wrapping too, as it did in rewriting<sup>G12</sup> (§5.5).

So when wrapping checks whether the next grapheme<sup>G6</sup> joins a kept one, it reads a
**stand-in<sup>G16</sup>** instead of the kept one: a short string that behaves as the long
grapheme does for anything added after it. Adding the same text to either must
give the same grapheme boundary<sup> G7</sup>, the same rewriting<sup>G12</sup> and the same change of
width. A grapheme of up to 64 bytes is its own stand-in. For the Khmer example
of one consonant followed by 2,000 stacked ones (12,003 bytes), the stand-in is
51 bytes.

A stand-in<sup>G16</sup> is the first two code points<sup> G3</sup> followed by the end of the grapheme<sup>G6</sup>.
The last nine code points are kept as they are. Before those nine, the code keeps reading
backwards, and keeps each mark at most twice between two code points that are
not marks. It stops once it has gathered at least eight code points that are not
marks and what it has kept from the end forms one grapheme with the first two. Here a **mark** is a code point that
takes no cell<sup>G2</sup> or attaches to what is before it.

In the Khmer example the consonant is U+1780, and each stacked one is the pair U+17D2 U+1780. The code
builds the stand-in<sup>G16</sup> in these states:

| State | Code points, in text order | What happened |
| --- | --- | --- |
| Start | U+1780 U+17D2 | The first two are set aside |
| Last nine | U+1780, then U+17D2 U+1780 four times | Kept as they are; five of them are not marks |
| Read further back | U+1780, then U+17D2 U+1780 seven times | Three more consonants make eight that are not marks |
| Stand-in<sup>G16</sup> | U+1780, then U+17D2 U+1780 eight times | Start and end form one grapheme<sup>G6</sup>: 17 code points<sup> G3</sup>, 51 bytes |

**File: `crates/avandar-tui-widgets/src/style/portable/stand_in.rs`**

```rust {6-10}
impl Tail {
    ...
    fn push(&mut self, character: char) -> bool {
        ...
        if is_mark(character) {
            let num_kept = self.marks.entry(character).or_default();
            if *num_kept == 2 {
                return false;
            }
            *num_kept += 1;
        } else {
            self.keep_letter();
        }
        ...
    }
    ...
}
```

Each part of the rule answers a specific Unicode behavior, listed in the file's
opening comment. The grapheme boundary<sup> G7</sup> rules [3] that look backwards stop at the
first code point<sup> G3</sup> of another kind, so two of each mark are enough. Nine code
points cover the longest emoji flag sequence whose width depends on its tags.
For two vowel signs of the Kirat Rai script, only whether one of them occurs an
odd number of times matters, and one code point records it.

That a stand-in<sup>G16</sup> behaves like its grapheme<sup>G6</sup> depends on how `unicode-segmentation`, `unicode-width` and ratatui<sup>G10</sup>
behave in the versions it was written against. `docs/architecture.md` asks
anyone changing one of those versions to run the style tests again, which include
`a_stand_in_answers_as_the_whole_cluster_does`, a comparison over 4,000 long
generated graphemes. An app that depends on the crate can lock other versions.

The tests bound the work by counting bytes instead of timing:
`joining_costs_no_more_as_the_kept_cluster_grows` allows 64 bytes read per byte
of input on five kinds of growing text. The look backwards that the
segmentation library asks for during a comparison is not counted.

### 6.3 ratatui's cell count wraps around past 65,535

#### The Problem

The test for "too wide" has one special case, for graphemes<sup>G6</sup> wider than ratatui<sup>G10</sup>
can count. ratatui stores a width in a 16-bit number, so a grapheme of exactly 65,536 cells<sup>G2</sup>
measures 0, and the old rules removed it as if it were invisible. One of 65,538 cells measures 2, and the old
code drew it in a two-column row.

#### The Solution

**File: `crates/avandar-tui-widgets/src/style/width.rs`**

```rust
pub(super) fn is_past_limit(cluster: &str) -> bool {
    // No character takes more cells than bytes.
    cluster.len() > MAX_COUNTED_CELLS && sum_character_widths(cluster) > MAX_COUNTED_CELLS
}
```

A grapheme<sup>G6</sup> whose code points<sup> G3</sup> add up to more than 65,535 cells<sup>G2</sup> is no longer
removed by the no-cells rule, and when wrapping it counts as too wide for any
row. The byte-length test comes first so that this check never adds up the code points of a
grapheme of 65,535 bytes or fewer.

## 7. Interface changes

No public function or type changes its signature. What an app can observe:

- On a dark background darker than about `#070707`, the selected row's band<sup>G1</sup> is
  lighter, as in the figure in §4.
- `source_at`, `source_range` and `next_start` on a wrapped row<sup> G21</sup>, and `wrap_ranges`, can
  now give an offset inside a grapheme<sup>G6</sup> of the original (§5.4). `column_of` can give two
  columns for two offsets inside one grapheme of the original.
- On the inputs of §5.1, rows can break elsewhere, both halves of a flag take the color of
  its first letter, and `truncate_line` now cuts where `truncate_to_width` does.
- Wrapping now decides what is too wide from the graphemes<sup>G6</sup> that would be drawn.
  At widths narrower than a grapheme that forms only after rewriting<sup>G12</sup>, or after a
  too-wide one is left out, a row can
  show a character it used to drop, or drop one it used to show.
- A line drawn in several colors can color a grapheme<sup>G6</sup> differently when it starts
  with a variation selector<sup> G19</sup> (§5.3).
- `text_to_portable`, `line_to_portable`, `truncate_to_width`, `truncate_line` and, in its left
  line, `join_to_width` now keep a grapheme<sup>G6</sup> of
  exactly 65,536 cells<sup>G2</sup>, which they dropped before this change. ratatui<sup>G10</sup> counts
  it as 0 cells, so a cut can return it uncut (§6.3).
- A wrapped row<sup> G21</sup> no longer shows a grapheme<sup>G6</sup> whose code points<sup> G3</sup> add up to more than 65,535
  cells<sup>G2</sup>, even one that ratatui<sup>G10</sup> measures as narrow enough to fit (§6.3, §9).

## 8. Decisions

- **Only dark backgrounds get a minimum lightness of 0.25 for the selected row's background.** The
  alternative was to keep the fixed step everywhere, which leaves the band<sup>G1</sup>
  invisible on black. This would be reversed if the judgment on the release
  checklist finds the band too strong or still too faint. The choice is
  recorded in `docs/specs/roadmap.md`.
- **Decide where each drawn character begins and ends after rewriting<sup>G12</sup> the line, and repeat until nothing changes.** The
  alternative, rewriting original graphemes<sup>G6</sup> one at a time and repairing joins, only joined
  whole graphemes, so it missed a new one that takes just part of the next, as in §5.1. A new rule that can make passes
  feed each other without limit would undo the time bound.
- **Let the stretch of original text behind a drawn character split a character
  of the original, and widen only the two ends of a selection when copying.** The alternative, keeping ranges on original
  graphemes<sup>G6</sup>, would give two drawn graphemes the same bytes. The choice, though not this alternative, is
  recorded in `docs/specs/roadmap.md`. The planned document view finding
  that it has to widen each cell<sup>G2</sup> on its own would reopen it.
- **Color a drawn character like the first code point<sup> G3</sup> of the original that ends
  up in it, ignoring variation selectors<sup> G19</sup>.** The alternative was the first code point of
  the original, which for a selector is one that is never drawn. No evidence that would reverse this
  is recorded.
- **When wrapping checks whether two characters join, it reads a short
  substitute<sup>G16</sup> for a very long one, not all of it.** The
  alternative re-reads the grapheme<sup>G6</sup> at every join, which is quadratic. A failure
  of the comparison tests after a dependency upgrade would reopen this.
- **To tell whether a character is wider than ratatui<sup>G10</sup> can count, add up the
  widths of its code points<sup> G3</sup>.** The alternative,
  trusting ratatui's measured width, reads 0 for 65,536 cells<sup>G2</sup>. An exact count that
  does not wrap, and that wrapping could keep up to date without re-reading a long grapheme<sup>G6</sup>
  at each join, would remove the need for the separate sum. ratatui's `Span::width` does not
  wrap, but it is not that count on its own: it leaves out the extra cell ratatui counts for
  each halfwidth Japanese sound mark (U+FF9E or U+FF9F) when it draws.

## 9. Deliberately not handled

- The crate offers no function that widens a copy selection to original grapheme
  boundaries<sup> G7</sup>. An app does it, and the planned scrollable view for reading
  documents, which will do it for its own text, is a later milestone.
- Apart from the `join_to_width` case at the end of this item, only wrapping leaves out a
  grapheme<sup>G6</sup> past 65,535 cells<sup>G2</sup>. Other functions keep
  it, and ratatui's<sup>G10</sup> count of it wraps around, so a shortening function may return it
  uncut. At exactly 65,536 cells the count is 0, and this is new: `text_to_portable`,
  `line_to_portable`, `truncate_to_width`, `truncate_line` and `join_to_width` dropped such a
  grapheme before this change. `join_to_width` keeps it in its left line only: its right line then
  counts as 0 cells and is still left out.
- The sum of code point<sup> G3</sup> widths can exceed what the grapheme<sup>G6</sup> measures, as with
  stacked Khmer consonants. Past 65,535 such a grapheme is left out of wrapped
  rows<sup> G21</sup> even if ratatui<sup>G10</sup> would measure it as narrower.
- The tests check the band's<sup>G1</sup> contrast number. Whether it reads well is for a person
  to say: the change adds that question to the palette row of the release judgments<sup> G11</sup> in `docs/testing.md`.
- The list of texts whose on-screen width the project measures in each terminal
  (`rig/width-samples.json`) and the results each terminal is expected to report
  (`rig/expected/`) do not change.

## 10. Open questions

There are no open questions for the reviewer.

## 11. Sources

[1] B. Ottosson, "A perceptual color space for image processing", 2020.
    https://bottosson.github.io/posts/oklab/

[2] W3C, "Web Content Accessibility Guidelines (WCAG) 2.1", definition of
    contrast ratio. https://www.w3.org/TR/WCAG21/#dfn-contrast-ratio

[3] Unicode Consortium, "Unicode Standard Annex #29: Unicode Text Segmentation".
    https://www.unicode.org/reports/tr29/

<div style="page-break-before: always"></div>

## Appendix A. Manual testing

<small>

1. From a checkout of this change, install a Rust toolchain if there is none.
   There is no database, server or app to start.
2. In a terminal with 24-bit color and a pure black background, draw one list whose
   second row has the old band<sup>G1</sup> color and whose third row has the new one. These are the two colors from
   §4, printed directly.

   ```sh
   for row in '0;0;0:  notes.txt' '6;6;6:  band before this change' '34;34;34:  band with this change' '0;0;0:  todo.md'; do printf '\033[48;2;%sm\033[38;2;208;208;208m%-32s\033[0m\n' "${row%%:*}" "${row#*:}"; done
   ```

   - **Before this change:** the selected row looked like its neighbors.
   - **Now:** the row stands out as a dark gray band<sup>G1</sup>.

3. Check that the theme<sup>G17</sup> gives every near-black background of §4 a band<sup>G1</sup> with enough contrast.
   One test should pass.

   ```sh
   cargo test --locked -p avandar-tui-widgets --lib near_black_bands_meet_contrast
   ```

4. Run the flag example of §5.1. One test should pass. Step 7 also runs
   `the_drawn_flag_is_cut_whole`, which cuts the same line to three columns.

   ```sh
   cargo test --locked -p avandar-tui-widgets --lib drawn_flag_owns_one_range
   ```

   - **Before this change:** the two columns of the flag answered bytes 0 to 7 and 7 to 15.
     `truncate_line` cut the line to the letter U and an ellipsis, while `truncate_to_width` kept
     the flag.
   - **Now:** both columns answer bytes 0 to 11, and both functions cut after the flag.

5. Run the comparison with the slow reference. A pass reports no failed tests.

   ```sh
   cargo test --locked -p avandar-tui-widgets --lib portable_rows_match_the_seeded_reference
   ```

6. Run the work bounds for leaving graphemes<sup>G6</sup> out, then for styling rows. Both
   commands should report only passing tests.

   ```sh
   cargo test --locked -p avandar-tui-widgets --lib costs
   ```

   ```sh
   cargo test --locked -p avandar-tui-widgets --lib span_ends_are_compared_once_across_all_rows
   ```

   - **Before this change:** rewriting<sup>G12</sup> a line (§5.5), and wrapping past too-wide graphemes<sup>G6</sup>
     (§6.2), re-read a long grapheme at every join. Where the joins kept adding to one grapheme, time
     grew with the square of the line's length.
   - **Now:** both take time in proportion to the line's length. The first command bounds the bytes
     wrapping reads as it leaves graphemes<sup>G6</sup> out; no test measures the work of rewriting<sup>G12</sup>.

7. Run the whole crate, and the style module compiled on its own. A pass
   reports no failed tests.

   ```sh
   cargo test --locked -p avandar-tui-widgets -p style-alone
   ```

   The run includes the cases at and past 65,535 cells<sup>G2</sup> in `style/wrap/tests/limit.rs`.

   - **Before this change:** a grapheme<sup>G6</sup> of exactly 65,536 cells<sup>G2</sup> measured 0 and was removed,
     and wrapping to two or more columns drew one of 65,538 cells, which measured 2 (§6.3).
   - **Now:** `text_to_portable`, `truncate_to_width` and `truncate_line` keep the first, and wrapping
     leaves out both.

</small>

<div style="page-break-before: always"></div>

## Appendix B. Glossary

<small>

| Term | Meaning |
| --- | --- |
| **G1** Band | The background color drawn behind a selected row so a person can tell which row is selected. |
| **G2** Cell (column) | One character position in a terminal's grid. A Chinese character or a flag usually takes two. |
| **G3** Code point | One Unicode character number, such as U+200B. What a person sees as one character can be made of several. |
| **G4** Contrast ratio | The measure, from the Web Content Accessibility Guidelines (WCAG), of how different two colors are in brightness, from 1.00 (identical) to 21 (black against white). |
| **G5** Flag letter (regional indicator) | One of 26 special Unicode letters. A terminal draws two of them side by side as one flag, pairing them from the left. |
| **G6** Grapheme | What a person sees as one character, even when it is made of several code points<sup> G3</sup>. The code calls it a cluster. |
| **G7** Grapheme boundary | A point in a text where one grapheme<sup>G6</sup> ends and the next begins. Unicode's rules decide where these are. |
| **G8** Oklab | A way of describing colors whose lightness number runs from 0 for black to 1 for white, in steps meant to look even to a person. |
| **G9** Origin (origin record) | What the code keeps for each code point<sup> G3</sup> of rewritten<sup>G12</sup> text: where its source starts in the original line, and which character gives it its color. |
| **G10** ratatui | The Rust library the toolkit uses to draw terminal screens. It also decides how many cells<sup>G2</sup> each grapheme<sup>G6</sup> takes. |
| **G11** Release judgment | A check a person makes by eye or hand before a first release, listed in `docs/testing.md`, for things a test cannot decide. |
| **G12** Rewriting (rewrite, rewritten) | Changing text just before it is drawn so that terminals agree on its width, for example by removing an invisible character. The original text is not changed. |
| **G13** Source range (range of source bytes, ranges of source bytes) | The stretch of the original line, counted in bytes, that one drawn grapheme<sup>G6</sup> or row stands for. An app copies it when a user selects that part of the screen. |
| **G14** Span | A run of a line that has one style, such as one color. |
| **G15** Stable | Said of text that no rewriting<sup>G12</sup> rule would change any further. |
| **G16** Stand-in (substitute) | A short string the code reads in place of a very long grapheme<sup>G6</sup>, because both behave the same when more text is added. |
| **G17** Theme | The set of colors and text effects an app draws with, chosen to suit the terminal's background. |
| **G18** Umbrella crate | The `avandar-tui-kit` package, which passes on the toolkit's separate libraries as optional features. |
| **G19** Variation selector | An invisible code point<sup> G3</sup> that asks for the plain-text or the emoji form of the character before it. |
| **G20** Widgets crate | The toolkit library `avandar-tui-widgets`, which holds the parts for drawing a terminal app. |
| **G21** Wrapped row | One of the rows a line of text is drawn as at a given width. It remembers which part of the original each of its cells<sup>G2</sup> came from. |
| **G22** Zero-width space | An invisible Unicode character that takes no cells<sup>G2</sup> but separates the characters on either side of it. |

</small>
