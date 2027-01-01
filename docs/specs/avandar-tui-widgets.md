# `avandar-tui-widgets` spec

The parts of a terminal app that need nothing heavier than ratatui: how text
is measured and colored, how a screen is divided, how keys become commands,
and the lists, trees, inputs and forms people work with.

It follows [`architecture.md`](architecture.md) for conventions and
[`roadmap.md`](roadmap.md) for the signatures crates share.
[`../terminals.md`](../terminals.md) is the source of every claim about what a
terminal draws or sends. All three apps use it: dif (`AvandarLabs/avandar`,
`apps/difit-wrapper`), huckleberry-cli (`jpsyx/huckleberry-cli`) and brain
(`jpsyx/brain`). Paths to an app below are relative to that repository, or to
that folder.

The spec has five parts, one for the crate and one for each milestone:

| Part | Milestone | Slices |
| --- | --- | --- |
| [The crate](#the-crate) | all | |
| [Style](#style) | M4 | `m4-style`, `m4-style-corrections` |
| [Layout and command](#layout-and-command) | M10 | `m10-layout`, `m10-keys`, `m10-command`, `m10-widget-lab` |
| [Pick and tree](#pick-and-tree) | M11 | `m11-pick`, `m11-fuzzy-tree` |
| [Input](#input) | M12 | `m12-fields`, `m12-form` |

## Goals

1. **One way to measure.** What the toolkit measures is what ratatui draws and
   what every first-class terminal shows.
2. **Readable on any background.** Color comes from roles, and every
   difference a color makes is also made by a marker, a modifier or a word.
3. **Keys the app can replace.** Every list takes the app's own key table, or
   the motions themselves.
4. **The same rows everywhere.** A menu, a listing or a question looks the
   same full screen, inside a panel, below a prompt and in a pipe.
5. **Answers in the app's terms.** A part returns the app's own values and
   positions in the app's own data, never a position in a filtered view.
6. **Pay for what is used.** With no feature on, the crate adds two small
   dependencies to ratatui.

## Non-goals

- The event loop, the app's state, focus between the app's panels, and moving
  any effect (a clipboard, a child, a file) out of the app's hands.
- ANSI codes, choosing a stream, reading standard input, clearing rows.
- Wording that belongs to an app: labels, titles, sentences, units, dates.
- Text documents, logs and multi-line editing beyond a short message. That is
  `avandar-tui-document`.
- Tables of numbers. That is `avandar-tui-charts`.
- A second fuzzy matcher, scrollbars (ratatui has one), and terminals as tabs'
  contents.
- Localized text. The few words the crate draws are listed in
  [Words the crate draws](#words-the-crate-draws) and can be replaced.

## What makes it different

| Alternative | What it covers | What is missing for this job |
| --- | --- | --- |
| `ratatui::widgets::List`, `Table`, `Tabs` | Drawing, a selected index, an offset | No keys, no filter, no groups, no refusal, nothing to print into a pipe |
| Input crates (`tui-input`, `tui-textarea`) | A text buffer with a cursor | Width follows characters or a second width table. No roles. A form still has to be built. |
| Prompt crates (`dialoguer`, `inquire`) | Questions printed below a shell prompt | They own the terminal, so they cannot run inside a panel |
| Widget frameworks | A whole app shape with focus and an event loop | The toolkit is parts an app calls |

An app that only fills a panel with a plain list should use ratatui's `List`
and this crate's `style` module.

---

# The crate

## Dependencies and features

| Dependency | When | Why |
| --- | --- | --- |
| `ratatui` 0.30, no default features | always | Lines, styles, buffers, widgets |
| `crossterm` 0.29 | always | `KeyEvent` |
| `unicode-segmentation` 1 | always | Grapheme clusters |
| `nucleo-matcher` 0.3, no default features, with `unicode-casefold` and `unicode-normalization` | `fuzzy` | Scoring in the fuzzy picker. Private. |
| `tui-tree-widget` 0.24 | `tree` | Drawing a tree and holding its open nodes. Private. |
| `walkdir` 2 | `tree-walk` | Reading directories. Private. |
| `clap` 4 with `std`, no default features | `clap` | Building menus from a command definition. Its types are public. |
| `jiff` 1 | `jiff` | The time dial. Its types are public. |
| `ratatui-mouse` | `mouse` | `HitAreas<T>`. Its types are public. |

| Feature | Turns on | Adds |
| --- | --- | --- |
| none | | Everything not named below |
| `fuzzy` | `nucleo-matcher` | `pick::fuzzy` |
| `tree` | `tui-tree-widget` | `tree` |
| `tree-walk` | `tree`, `walkdir` | `tree::walk` |
| `clap` | `clap` | `pick::clap_menu` |
| `jiff` | `jiff` | `input::time_dial` |
| `mouse` | `ratatui-mouse` | `register_hit_areas` on every part that has areas |

- There are no default features.
- `nucleo-matcher` is MPL-2.0. The crate's README says so, because an app that
  turns `fuzzy` on ships it.
- `unicode-normalization` is a development dependency only. A test compares
  the crate's own table with it (see [Portable text](#portable-text)).
- The crate can be published from `m4-style` on. That slice completes `style`,
  which charts, document and pty use alone, and gives the crate its umbrella
  feature. Each later slice adds parts that are whole and have passed their
  checks.

The umbrella re-exports the crate as `avandar_tui_kit::widgets`:

| Umbrella feature | Turns on | Added in |
| --- | --- | --- |
| `widgets` | the crate | `m4-style` |
| `mouse` with `widgets` | `avandar-tui-widgets/mouse` | `m10-widget-lab` |
| `clap` | `widgets`, `avandar-tui-widgets/clap` | `m11-pick` |
| `fuzzy`, `tree`, `tree-walk` | `widgets` and the feature of the same name | `m11-fuzzy-tree` |
| `jiff` | `widgets`, `avandar-tui-widgets/jiff` | `m12-fields` |
| `full` | every feature of the umbrella | `m12-form`, with a test that reads the umbrella's manifest and fails when `full` leaves one out |

## Modules

A family may import from families above it in this table and never from one
below it. `style` imports from none.

| Family | Files | Slice |
| --- | --- | --- |
| crate root | `lib.rs`, `error.rs`, `draw.rs`, `draw/areas.rs` (both private: put lines in a buffer, remember where things were drawn) | `m4-style`, then `m10-layout`, then `m10-widget-lab` for the areas |
| `style` | `mod.rs`, `theme.rs`, `palette.rs` (private values), `oklab.rs`, `width.rs`, `portable.rs` (private), `precompose.rs` (private table), `wrap.rs`, `fit.rs`, `elide.rs`, `glyph.rs` | `m4-style` |
| `layout` | `mod.rs`, `rect.rs`, `scroll.rs`, `split.rs`, `tabs.rs`, `tabs/strip.rs`, `modal.rs`, `frame.rs`, `status.rs`, `banner.rs` | `m10-layout`. `tabs/target.rs` with `m10-widget-lab`. |
| `input` (first file) | `mod.rs`, `line.rs`, `line/keys.rs`, `line/view.rs` | `m10-keys` |
| `command` (keys) | `mod.rs`, `motion.rs`, `motion/chord.rs`, `motion/tables.rs`, `motion/settings.rs`, `vim.rs`, `keys.rs`, `keys/option_glyph.rs`, `keys/layer.rs` | `m10-keys` |
| `command` (the rest) | `catalog.rs`, `palette.rs`, `palette/{layout,row,settings,view}.rs`, `shortcuts.rs`, `shortcuts/parity.rs`, `shortcuts/help.rs`, `shortcuts/help/entry.rs` | `m10-command`. `palette/target.rs` with `m10-widget-lab`. |
| `pick` | `mod.rs`, `core.rs`, `view.rs`, `menu.rs`, `menu/{set,view}.rs`, `clap_menu.rs`, `select.rs`, `select/view.rs`, `listing.rs`, `listing/{words,body,table,title,state,view}.rs`, `list.rs`, `filter.rs`, `quick.rs`, `checklist.rs` | `m11-pick` |
| `pick` (fuzzy) | `fuzzy.rs`, `fuzzy/body.rs`, `fuzzy/matcher.rs`, `fuzzy/state.rs`, `fuzzy/view.rs` | `m11-fuzzy-tree` |
| `tree` | `mod.rs`, `build.rs`, `settings.rs`, `state.rs`, `state/motion.rs`, `kind.rs`, `view.rs`, `walk.rs` | `m11-fuzzy-tree` |
| `input` (the rest) | `view.rs` (private), `text.rs`, `compose.rs`, `compose/rows.rs`, `confirm.rs`, `confirm/{buttons,view}.rs`, `choice.rs`, `choice/view.rs`, `question.rs`, `question/words.rs`, `dial.rs`, `dial/{wheel,view}.rs`, `amount_dial.rs`, `time_dial.rs`, `time_dial/{settings,clock,wheels}.rs` | `m12-fields` |
| `input::form` | `form.rs`, `form/control.rs`, `form/controls.rs`, `form/controls/{typed,picked,dials,time}.rs`, `form/settings.rs`, `form/state.rs`, `form/view.rs` (private), `form/prepared.rs`, `form/session.rs`, `form/hold.rs` | `m12-form` |

- No file passes 400 lines and no function 45. The palette table, the match
  tables and the precompose table are data, in files of their own.
- Tests sit beside each file as `{file}/tests.rs` when they would push it over
  the limit.
- Every family's `mod.rs` re-exports its public items, so `style::Theme` and
  `style::theme::Theme` are one type. The crate root re-exports `Theme`,
  `Role` and `Palette` only.
- `input::line` lands with the key modules, before the palette that types into
  it, so that every key is proven in the terminals by the slice that first
  reads it.

Two modules are not in the architecture spec's table: `layout::scroll`, the
one rule for keeping a row in view, and `pick::clap_menu`, so that a feature
gates a whole file.

## Rules for every part

| # | Rule |
| --- | --- |
| W1 | **Keys.** A handler acts on `Press` and `Repeat`. A `Release` is `Ignored`. A repeat moves and edits, but never confirms: `Enter`, a digit that applies and a button's letter answer `Consumed` when they repeat. A terminal that reports a held key as new presses cannot be told apart, and there it confirms. |
| W2 | **Text.** What a part draws in cells is made portable first, over a whole line at a time. What it stores, edits, returns and copies is the original text, with whole clusters. |
| W3 | **Positions.** Every row, item or button position a part takes or returns is a position in the data the app gave, from zero. Numbers people see and type start at one. |
| W4 | **Rows.** `to_lines(size, theme)` returns exactly `size.height` lines, none wider than `size.width`. `to_lines(WidthLimit::Cells(width), theme)` returns no line wider than `width`, and none at all when `width` is 0. `Natural` never truncates, wraps or rewrites: a pipe gets the app's text byte for byte. |
| W5 | **A selected row** has a marker, takes `Theme::selected_over`, and is padded to the full width so the band has no ragged end. |
| W6 | **What has a highlight or a cursor** scrolls by moving it, so it is always on screen: `scroll_by` moves the highlight without wrapping and returns the rows it moved. A body without one scrolls its first row. |
| W7 | **Spans.** Neighboring text with equal styles is one span, so an app that prints lines writes one code per run. |
| W8 | **Nothing panics**: empty data, zero sizes, positions past the end, any text. |
| W9 | **No clock.** A part that waits takes `now` and has `next_deadline` and `tick`. |
| W10 | **Typed text** never appears in `Debug`, `Display` or an error, whether or not it is secret. See [What `Debug` shows](#what-debug-shows). |

### Drawing

A theme cannot be passed to ratatui's `Widget::render`, so a part makes a
widget that already has it:

```rust
// A part drawing changes nothing in.
pub fn to_widget<'a>(&'a self, theme: &'a Theme) -> impl Widget + 'a;

// A part that remembers its last draw: areas, the visible row count, the
// first row shown.
pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a;

// The same record without a draw, for a host that only prints lines.
pub fn record_size(&mut self, size: Size);
```

```rust
frame.render_widget(menu.to_widget_mut(&theme), area);
```

- Drawing writes to nothing but the part's drawing record. It never changes a
  highlight, a query, a cursor, an open directory or an answer.
- The record is in the part, not in a second value the app keeps, because the
  part needs it: `page_rows()`, Page Down and `register_hit_areas(&self)` are
  methods of the part.
- Every part whose keys move by a page, or by rows that depend on the width,
  has `record_size`. The widget calls it with the size of its area before it draws, so
  an app with a frame never does. A host with no frame calls `record_size` when it
  learns its size and `to_lines` when it prints.
- Before the first draw or `record_size` a page is ten rows, no text is wrapped and no
  area is registered. Every part can be used, tested and moved through without
  drawing it. `record_size` registers no area, because lines have no place on a screen.
- The widget draws the lines of `to_lines` and no others. The
  [tree](#the-tree) is the one part without lines.

What `record_size`, and so a draw, does:

| Case | Page | First row shown |
| --- | --- | --- |
| The same size again, nothing else changed | The same | The same. Drawing twice gives the same cells. |
| Another size | The rows the new size has for the list | Moved as little as possible for the highlighted row, or the cursor, to be on screen, with no blank rows after the last one. A body without a highlight keeps the text it had at the top, also when its lines wrap differently. |
| A size without room for a row | 0, and Page Up and Page Down still move by one row | Kept for the next size |
| The data was replaced since | As above | As above. Where the highlight goes is settled by the call that replaced the data, never by the draw. |

`to_lines(&self, size, theme)` works out the same first row for the size it is
given and records nothing, so it gives the same lines whether or not `record_size` ran
for that size before it.

A page down never passes a line of a list that was on no screen. A row taller
than the list is shown from its start, so the page before one may be shorter
than the screen.

- A part that is typed into has
  `cursor_position(&self, area: Rect) -> Option<Position>`: the cell for the
  terminal's own cursor when the part is drawn in `area`. No part draws a
  cursor. The app passes the answer to `Frame::set_cursor_position`, which
  also puts an input method's window in the right place.

### Settings and words

A settings type or a table of words is `#[non_exhaustive]`, so that a field can
be added later. Another crate cannot write such a type as a literal, so each of
them has `Default` and a `with_*` method for every field. The fields are public
to read.

| Exception | Made by | Why it has no `Default` |
| --- | --- | --- |
| `ListSettings` | Each part's `default_settings()`, `PaletteSettings::default().list` for the palette, or `ListSettings::new(keys)` | Its defaults differ from part to part, and one that fits none would be used by mistake |
| `Question` | `Question::new(subject, label)` | There is no question without a subject |

`WidgetsError` and the outcome enums are made by the crate. The one an app
makes too is `ControlOutcome`, in a control of its own: on an enum,
`#[non_exhaustive]` asks for a last arm in a `match` and leaves the variants
free to use.

```rust
// command::motion
/// How a list looks and which keys move it. Each list part has its own
/// defaults.
#[non_exhaustive]
#[derive(Debug, Clone)]
pub struct ListSettings {
    /// The keys. An app's own table, or one of the built-in ones.
    pub keys: MotionTable<Motion>,
    /// Drawn before the highlighted row. Other rows get spaces.
    pub marker: &'static str,
    /// Whether rows are numbered from one.
    pub is_numbered: bool,
    /// Whether moving past an end goes to the other end.
    pub should_wrap: bool,
    /// The last row, muted. `None` leaves the row to the list.
    pub hint: Option<String>,
}
impl ListSettings {
    /// Marker `› `, no numbers, no wrapping, no hint.
    pub const fn new(keys: MotionTable<Motion>) -> Self;
    pub fn with_keys(self, keys: MotionTable<Motion>) -> Self;
    pub const fn with_marker(self, marker: &'static str) -> Self;
    pub const fn with_numbers(self, is_numbered: bool) -> Self;
    pub const fn with_wrapping(self, should_wrap: bool) -> Self;
    pub fn with_hint(self, hint: impl Into<String>) -> Self;
}
```

| Part | Keys | Marker | Numbered | Wraps |
| --- | --- | --- | --- | --- |
| Palette | `typing()` | `› ` | yes | yes |
| Menu | `one_handed()` | `▌ ` | yes | no |
| Selection prompt | `one_handed()` | `› ` | yes | no |
| Listing | `one_handed()` | `› ` | yes on screen, no as plain lines | no |
| Block list | `one_handed()` | none, a band | no | no |
| Fuzzy picker | `typing()` | `› ` | no | no |
| Quick-pick | `one_handed()` | `› ` | yes | no |
| Checklist | `one_handed()` | `› ` | no | no |
| Choice dialog | `one_handed()` | `› ` | no | yes |

### Taking motions instead of keys

Every list has `apply`, the function its `handle_key` is built on, with the
same outcome type. An app whose keys already become its own motions matches on
those and calls `apply`. It never has to turn a motion back into a key. The
signature is in [What every list part has](#what-every-list-part-has).

### Words the crate draws

| Words | Where | Replaced by |
| --- | --- | --- |
| `of` in `3 of 12`, `filter:` | Listing, fuzzy picker | `ListingWords`, `FuzzyWords` |
| `nothing matches` | Listing, fuzzy picker, palette | the same, `PaletteSettings::no_match` |
| `Yes`, `No` | `ConfirmState::yes_no` | `ConfirmState::new` with the app's buttons |
| `Skip`, `Keep current value`, `Enter text`, `Clear value` | `Question::to_select` | `QuestionWords` |
| `now`, `ago`, `h`, `m`, `am`, `pm` | Time dial | `TimeDialWords` |
| `all shortcuts` | Footer's pinned part | The app passes the whole pinned line |

Hints under a list are the app's text through `ListSettings::hint`, and are
empty by default.

### What `Debug` shows

These types can hold what someone typed. Each has a `Debug` written by hand,
which needs nothing of the app's types and writes counts, never text. An error
sentence may quote what was typed, so `Debug` says only that there is one.

| Type | What `Debug` writes |
| --- | --- |
| `LineEditor`, `LineView` | Clusters, and where the cursor is |
| `WrappedRow` | Its source range, where the next row starts, and its width in cells |
| `TextFieldState` | The label, clusters, whether it is masked, whether it shows an error |
| `ComposeState` | Lines, clusters, where the cursor is |
| `PaletteState`, `Listing`, `ListingState`, `FilterState`, `FuzzyState`, `ChecklistState` | Clusters of the query or the open field, rows, the highlighted position |
| `FuzzyMatcher` | Its name: its scratch memory holds the last query |
| `ChecklistOutcome` | The variant, and how many words or values it carries |
| `Question` | The subject, the flag, the number of choices, whether there is a default |
| `QuestionAnswer`, `QuestionReply` | The variant, and the clusters of its text |
| `ControlOutcome`, `FormOutcome` | The variant only |
| The controls, `FormState`, `PreparedForm`, `FormSession`, `WorkResult` | The name, and for a form its phase and the number of views asked |
| `ResultHold` | The number of lines, and whether it is a failure |

- No other type of the crate holds typed text. An app's own values, a palette's
  action or a listing's key, print as the app wrote their `Debug`.
- The lines a part returns are ratatui's and print their text, so an app does
  not log them.
- One test per type fills it with a marker string, formats it with `{:?}` and
  `{:#?}`, and finds no marker. Types with `Display` or an error are formatted
  that way as well. The cases are one list, in `tests/redacted_debug.rs`, and
  a type joins it in the slice that adds the type.

## Mouse areas

Under the `mouse` feature, each part of the table has this method, where
`Target` is the type in the same row:

```rust
/// Adds the areas of the last draw, bottom first.
pub fn register_hit_areas<T>(
    &self,
    hit_areas: &mut HitAreas<T>,
    to_target: impl FnMut(Target) -> T,
);
```

| Part | `Target` | What a click calls |
| --- | --- | --- |
| `TabsState<I>` | `TabsTarget<I>` | `select(&id)` |
| `PaletteState<A>` | `PaletteTarget` | `highlight_row(row)` |
| `MenuState<I, A>` | `MenuTarget` | `highlight_row(row)` |
| `SelectState<V>` | `SelectTarget` | `highlight_row(row)` |
| `ListingState<K>` | `ListingTarget` | `highlight_row(row)` |
| `BlockListState` | `BlockListTarget` | `highlight_row(item)` |
| `FuzzyState<T>` | `FuzzyTarget` | `highlight_row(item)` |
| `QuickPickState<V>` | `QuickPickTarget` | `highlight_row(row)` |
| `ChecklistState<V>` | `ChecklistTarget` | `highlight_row(row)` |
| `TreeState` | `TreeTarget` | `highlight_path(&path)` |
| `ConfirmState<A>` | `ConfirmTarget` | `focus_button(button)` |
| `ChoiceState<A>` | `ChoiceTarget` | `highlight_choice(choice)` |

```rust
// Each beside its part, `#[non_exhaustive]`, with
// `Debug, Clone, PartialEq, Eq`.
pub enum TabsTarget<I> { Tab(I) }
pub enum PaletteTarget { Row(usize) }
pub enum MenuTarget { Row(usize) }
pub enum SelectTarget { Row(usize) }
pub enum ListingTarget { Row(usize) }
pub enum BlockListTarget { Item(usize) }
pub enum FuzzyTarget { Item(usize) }
pub enum QuickPickTarget { Row(usize) }
pub enum ChecklistTarget { Row(usize) }
/// The path of the row. For the `../` row, the directory it leads to.
pub enum TreeTarget { Row(PathBuf) }
pub enum ConfirmTarget { Button(usize) }
pub enum ChoiceTarget { Choice(usize) }
```

- A part handles no mouse event. When the app wants a click to choose, it calls
  `apply(Motion::Open)` after the call of the table, and for a confirmation it
  takes `focused_answer()`. The wheel is `scroll_by`.
- Areas are those of the last draw. A part that was not drawn this frame must
  not be registered, which is the app's to know.
- `m10-widget-lab` adds the feature with the parts of `m10-layout` and
  `m10-command`. Later slices add theirs with each part.

## Errors

```rust
/// What can go wrong in this crate. Most of it cannot fail.
#[non_exhaustive]
#[derive(Debug)]
pub enum WidgetsError {
    /// Every tab id has been given out.
    TabIdsExhausted,
    /// The command definition has no subcommand at this path. The words are
    /// not repeated here, because someone may have typed them.
    CommandPathNotFound {
        /// How many words led to a command before one did not.
        num_words_found: usize,
    },
    /// A file or directory could not be read while walking.
    WalkFailed {
        /// What could not be read.
        path: PathBuf,
        source: std::io::Error,
    },
}
impl Display for WidgetsError; // one sentence each
impl std::error::Error for WidgetsError; // `source` for `WalkFailed`
```

The enum is the same with any set of features. Lookups that may find nothing
return `Option` or `bool`. A key, a paste or a draw never fails.

---

# Style

Milestone M4, slice `m4-style`. `avandar_tui_widgets::style` is shared by
charts, document and pty, which turn on no feature of this crate. It imports
nothing from the other families.

## Theme

```rust
// style::theme
/// What a piece of text is for. The theme decides how it looks.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    /// A section title.
    Heading,
    /// A key, a command name, a label, the focused border.
    Accent,
    /// Text that carries the answer.
    Value,
    /// The selected row, selected text.
    Selected,
    /// Secondary text, an unfocused border.
    Muted,
    /// Text meant to recede further than muted.
    Faint,
    Success,
    Warning,
    Error,
    Info,
    /// A question waiting on an answer.
    Prompt,
}

impl Role {
    /// Every role, in the order above.
    pub const ALL: &'static [Self];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Palette {
    Dark,
    Light,
    /// The terminal did not say what its background is.
    Unknown,
    /// Modifiers only.
    NoColor,
}

/// A style for every role.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme { /* the palette and one `Style` per role */ }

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

    /// This theme with one role drawn differently. Every theme starts without
    /// such changes, so an app makes them again with each theme it builds.
    #[must_use]
    pub fn with_role(self, role: Role, style: Style) -> Self;
}

/// Where a piece of a part gets its style: a role of the theme, or a style
/// the app made, for apps with roles of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paint {
    Role(Role),
    /// This style, whatever the theme is.
    Style(Style),
}
impl Paint {
    pub fn to_style(self, theme: &Theme) -> Style;
}
impl From<Role> for Paint;
impl From<Style> for Paint;
```

`Theme` is `Copy` and small. An app builds it at start, passes it to every
draw, and builds another when a late answer from the terminal arrives.

### An app's own look, kept when the theme is rebuilt

A late answer gives a new theme, not a change to the old one, so roles an app
changed would be lost if they were set once at start. An app that changes any
has one function that makes its theme, and calls it in both places:

```rust
/// The only place this app makes a theme.
fn create_theme(background: Option<Color>, is_color_disabled: bool) -> Theme {
    let theme = Theme::from_background(background, is_color_disabled);
    if theme.palette() != Palette::Dark {
        return theme;
    }
    let bold = Style::new().add_modifier(Modifier::BOLD);
    theme
        .with_role(Role::Selected, bold.fg(Color::White))
        .with_role(Role::Warning, bold.fg(Color::LightYellow))
}

// At start, with the answer that came in time or with `None`.
let mut theme = create_theme(background, is_color_disabled);
// When the terminal answers later.
theme = create_theme(Some(late_background), is_color_disabled);
```

- The changes apply to the palette they were chosen for. With no color, an
  unknown background or a light one, the shared looks stay, so `NO_COLOR` is
  never overridden by accident.
- `with_role` itself does what it is told in any palette.
- **Tests.** `m4-style` runs this function as a fixture. It starts from no
  answer, rebuilds with a dark, a light and a disabled one, and checks
  `style`, `selected_over` and a `Paint` of every role in all four palettes, as
  the styles of a line and as the cells of a buffer the line is drawn in. The
  test every part shares compares the part's widget with its lines in all four
  palettes, with the plain themes and with the ones this function makes.

### The palettes

The sixteen colors are named by index, so the user's color scheme is
inherited. ratatui's own names differ from the usual ones, so both are given.

| Role | Dark | Light | Unknown | No color |
| --- | --- | --- | --- | --- |
| `Heading` | bright magenta, bold | magenta, bold | magenta, bold | bold |
| `Accent` | bright cyan | blue | cyan | plain |
| `Value` | bright white | default, bold | default, bold | bold |
| `Selected` | a band, or reversed | a band, or reversed | reversed | reversed |
| `Muted` | bright black | bright black | dim | dim |
| `Faint` | bright black, dim | bright black, dim | dim | dim |
| `Success` | bright green | green | green | plain |
| `Warning` | bright yellow | yellow | yellow | bold |
| `Error` | bright red | red | red | bold |
| `Info` | bright blue | cyan | cyan | plain |
| `Prompt` | bright cyan, bold | blue, bold | cyan, bold | bold |

| Usual name | ratatui | Usual name | ratatui |
| --- | --- | --- | --- |
| bright black | `Color::DarkGray` | bright magenta | `Color::LightMagenta` |
| bright white | `Color::White` | bright cyan | `Color::LightCyan` |
| bright red | `Color::LightRed` | bright blue | `Color::LightBlue` |
| bright green | `Color::LightGreen` | red, green, yellow, blue, magenta, cyan | the same names |
| bright yellow | `Color::LightYellow` | default | no foreground set |

- **Choosing.** A `Color::Rgb` background whose WCAG relative luminance is
  below 0.179 is dark, otherwise light. A test in the umbrella compares the
  choice with the terminal crate's over a grid of colors.
- **The band.** With a known background, the style of `Selected` is only a
  background. Keep the terminal color's Oklab hue and chroma. For lightness
  `L` use `max(0.25, L + 0.125)` on dark and `L - 0.125` on light, clamped
  to 0 through 1. After conversion back to RGB, the contrast ratio to black
  must reach 1.30 on black. Against all 343 backgrounds with each RGB channel
  from 0 through 6 require at least 1.25. This is the dark floor in ATK-35.
- **`selected_over(base)`** is `base` patched with the style of `Selected`. A
  band keeps the text's color. Reversed video adds the modifier and nothing
  else.
- **`with_role`** is how an app keeps a look of its own while its parts ask
  for the shared roles. An app that wants its selected rows bold and bright
  white replaces `Selected`, and `selected_over` follows. A selected row keeps
  its marker whatever the style is.
- **An app's own roles** stay in the app, in a map beside the theme with a
  value per `theme.palette()`. It hands them to parts as `Paint::Style`.
- **One theme per stream.** An app that colors standard output and standard
  error by different rules makes two themes.

How each pairing reads is judged by a person on the release checklist. The
values above are what the tests assert until that judgment changes them.

### Oklab

```rust
// style::oklab
/// A color by how light it looks, and two axes for its hue.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Oklab {
    /// 0.0 is black, 1.0 is white.
    pub lightness: f64,
    pub green_red: f64,
    pub blue_yellow: f64,
}

impl Oklab {
    /// `None` when `color` is not `Color::Rgb`, since the terminal decides
    /// what a named color looks like.
    pub fn from_color(color: Color) -> Option<Self>;
    /// The nearest `Color::Rgb`, each channel clamped.
    pub fn to_color(self) -> Color;
}

/// `color` moved by `amount` of lightness: positive is lighter. Any color but
/// `Color::Rgb` is returned unchanged.
pub fn shift_lightness(color: Color, amount: f64) -> Color;
```

The shift is an amount and not a factor, because a factor does nothing to a
black background, which is the commonest one.

## Width

```rust
// style::width
/// The cells `text` takes, grapheme cluster by grapheme cluster, as ratatui
/// places them.
pub fn cell_width(text: &str) -> usize;

/// `text` with the clusters terminals disagree on rewritten. Borrows when
/// there is nothing to rewrite.
pub fn text_to_portable(text: &str) -> Cow<'_, str>;

/// `line` made portable as one text. A cluster split between spans is one
/// cluster, in the style of the span that holds its first character. Spans
/// left without text are dropped.
pub fn line_to_portable(line: &Line<'_>) -> Line<'static>;

/// How wide a part may lay its rows out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidthLimit {
    /// As wide as the content needs, for output that is not a screen. The
    /// app's text is written as it was given.
    Natural,
    /// At most this many cells, with the text made portable.
    Cells(u16),
}
```

`Natural` is for a pipe or a file, where no terminal places the cells: nothing
is cut, wrapped or rewritten, control characters included. A part still aligns
its columns there, by the `cell_width` of the text as it is.

`cell_width` measures and does not rewrite. ratatui leaves out a cluster that
holds a control character, so it counts as 0 cells and is never handed to
ratatui's `CellWidth`, which asserts on one in debug builds.

### Portable text

Portable text is for drawing only. What an app or a part stores, edits,
returns and copies is the original, with whole clusters. Text drawn by these
rules cannot be turned back into the original, so a selection that is read off
the drawn rows copies the rewritten text. Copying goes through
[`WrappedRow`](#wrapping), which knows the source of every cell.

After rewriting, segment the resulting text across all spans. Apply the
same rules to newly formed clusters until stable. Each grapheme **as drawn**
has one contiguous source range. Its ends are UTF-8 character boundaries
and may be inside an original grapheme. Use the style of its first visible
contributor. Every byte belongs once and in order, counting skipped breaks
and rows with no visible content. Splitting spans cannot change symbols,
breaks or cuts. Both truncators use the same drawn boundaries. Rewriting,
wrapping and truncation must each take work proportional to input length,
including long runs that join after removal of intervening characters.

Rules, in this order, for each grapheme cluster of the whole line, whichever
spans it lies in. A string of printable ASCII is returned at once.

| # | Cluster | Becomes | Measured |
| --- | --- | --- | --- |
| P1 | Holds a control character (a tab, a line break, an escape) | One space | Not drawn by ratatui at all without this |
| P2 | An emoji joined to others by a zero-width joiner | Its first character, which in a family is the first person | A family is 2 cells in iTerm2, Orca and tmux, 6 in standalone xterm.js and 8 through ConPTY. A rainbow flag is 1, 2, 3 or 5. |
| P3 | Has a variation selector, U+FE0E or U+FE0F | Without it | A heart is 1 or 2 cells with it, 1 without it |
| P4 | An emoji with a skin tone | Without the tone | 2 or 4 cells with it, 2 without it |
| P5 | Takes no cells after the rules above | Removed | A zero-width space is 1 cell in some terminals, 0 in others |
| P6 | A letter and a combining mark with a one-character form | That character | `e` with U+0301 is 2 cells through ConPTY, and é is 1 everywhere |

- **A family is drawn as its first person.** It is 2 cells wide in most
  terminals, but not in standalone xterm.js or through the Windows console. Its
  first person alone is a plain emoji. That it takes 2 cells in every
  configuration is checked with a sample of its own, in the run below.
- **P2 applies to emoji only**: the cluster's first character is U+00A9,
  U+00AE, in U+2190 to U+2BFF, U+3030, U+303D, U+3297, U+3299, or in U+1F000
  to U+1FAFF. Indic scripts use the same joiner to shape letters, and cutting
  there would lose text. A joiner that joins nothing is dropped: a cluster that
  is still one cluster without its joiners is not cut to its first character.
- **P6's table** (`precompose.rs`) holds the pairs for Latin, Greek, Cyrillic
  and kana, whose decomposed forms turn up in file names that came from a Mac.
  A test derives the same pairs from `unicode-normalization` and compares. A
  mark without a one-character form stays as it is.
- **Left alone and not claimed**: flags made of two regional indicators are 2
  cells everywhere but 4 through ConPTY, and conjoining Hangul and keycaps have
  no sample. See [Open questions](#open-questions).
- A tab is one space, since a string does not know its column. A part that
  shows source text expands tabs first, as the document crate does.

## Wrapping

```rust
// style::wrap
/// One drawn row and where its cells come from. Offsets are bytes into the
/// line's spans joined together.
#[derive(Clone, PartialEq, Eq)]
pub struct WrappedRow { /* private */ }

impl WrappedRow {
    pub fn line(&self) -> &Line<'static>;
    pub fn into_line(self) -> Line<'static>;
    /// The source this row draws. Clusters that draw nothing belong to the
    /// cluster before them, or to the first one of the row.
    pub fn source_range(&self) -> Range<usize>;
    /// Where the next row starts. What lies between is whitespace the wrap
    /// dropped.
    pub fn next_start(&self) -> usize;
    /// The whole cluster drawn at `column`. Past the last cell: the empty range
    /// at the end of the row.
    pub fn source_at(&self, column: u16) -> Range<usize>;
    /// The column where the cluster holding `offset` starts. An offset before
    /// the row gives 0, and one after it the column after its last cell.
    pub fn column_of(&self, offset: usize) -> u16;
}

/// `line` as rows no wider than `width`, in portable text, each with the way
/// back to the original.
pub fn wrap_line_to_rows(line: &Line<'_>, width: u16) -> Vec<WrappedRow>;

/// The lines of [`wrap_line_to_rows`], keeping styles and alignment.
pub fn wrap_line(line: &Line<'_>, width: u16) -> Vec<Line<'static>>;

/// `line` wrapped with `indent` spaces before every row but the first. The
/// rows, indent included, are no wider than `width`.
pub fn wrap_line_with_indent(
    line: &Line<'_>,
    width: u16,
    indent: u16,
) -> Vec<Line<'static>>;

/// The source ranges of [`wrap_line_to_rows`] for `text` as one span.
pub fn wrap_ranges(text: &str, width: u16) -> Vec<Range<usize>>;

/// How many rows `lines` take.
pub fn wrapped_height(lines: &[Line<'_>], width: u16) -> usize;
```

- A row breaks at whitespace, and the whitespace at the break belongs to
  neither row. Whitespace at the start of the line stays. Whitespace at the
  end that does not fit is dropped and makes no row.
- A word longer than the width starts on its own row and is split at a
  drawn grapheme boundary.
- No row is wider than the width. A cluster wider than the whole width, a wide
  character in one column, draws nothing. One that stands next to whitespace a
  break drops is dropped with it.
- An empty line is one empty row, and so is a line with nothing in it that can
  be drawn, which then owns its whole source. A width of 0 gives no rows.
- **Copying.** What lies between two cells is one slice of the source: from the
  start of `source_at` for the first to the end of `source_at` for the last,
  on whatever rows they are. Whitespace a break dropped, clusters that draw
  nothing, clusters split between spans and joined emoji all come back exactly
  as they were given. This raw mapping stays exact. A document copy widens
  the combined selection once, at the two outer ends, to whole original
  graphemes. Editing always follows the original graphemes.
- The ranges of the rows are in order and never overlap, and with the dropped
  whitespace between them they cover the whole line.
- Everything else here is defined through `wrap_line_to_rows`, so there is one
  set of breaks.
- A line break inside the text is a control character like any other, drawn as
  a space. Callers split lines first. ratatui's own `Line::raw` drops line
  breaks, so offsets are counted in the spans of the line and not in the text
  it was made from.
- `wrap_line_with_indent` with an indent of `width` or more uses `width - 1`.

## Fitting

```rust
// style::fit
/// `text` cut to `width` cells, ending in `…` when anything was cut.
pub fn truncate_to_width(text: &str, width: usize) -> Cow<'_, str>;

/// `line` cut the same way. Every span keeps its style, and the `…` takes the
/// style of the text it follows. With no text before it, it takes the style of
/// the first cluster that is drawn.
pub fn truncate_line(line: &Line<'_>, width: usize) -> Line<'static>;

/// `left` and `right` on one row, `right` against the edge. `left` is cut
/// first. When there is no room for both and a space, `right` is left out.
pub fn join_to_width(left: &Line<'_>, right: &Line<'_>, width: u16) -> Line<'static>;

/// Widths for columns whose content needs `natural_widths`.
pub fn allocate_column_widths(natural_widths: &[u16], available_width: u16) -> Vec<u16>;

// style::elide
/// A file name cut in the middle, keeping its start and its whole extension:
/// `quarterly-re….pdf`.
pub fn elide_file_name(name: &str, width: usize) -> String;

/// A directory path cut in the middle, keeping its first part and as much of
/// its end as fits: `notes/…/2026/june`. Separators are `/`.
pub fn elide_directory(path: &str, width: usize) -> String;
```

- Every function returns portable text, worked out over the whole text or
  line, and is for `Cells` and widgets only: no part calls one for `Natural`.
  `truncate_to_width` borrows when nothing was rewritten or cut.
- At width 0 the result is empty. At width 1 a longer text is `…`.
- **Columns.** The narrowest column is served first. Each gets the smaller of
  its natural width and an equal share of what is left, at least 1, and what
  it does not use goes to the wider ones. The sum never passes
  `available_width`, except that each column keeps 1 cell while there are more
  columns than cells. Gaps between columns are the caller's to subtract.
- **`elide_file_name`** keeps the extension when at least one character of the
  name fits beside it. Otherwise it is `truncate_to_width`.
- **`elide_directory`** falls back to `truncate_to_width` when the first part
  and one character of the last do not fit.

## Glyphs

```rust
// style::glyph
/// The first character of `text` that no terminal measurement covers.
pub fn find_unmeasured_glyph(text: &str) -> Option<char>;
```

Every drawing crate runs it over its own constants in a test. Printable ASCII
is always covered. Everything else is a character of a checked-in list with a
one-cell sample in all 13 configurations of `rig/expected`.

| Glyphs | Drawn by | Sample today |
| --- | --- | --- |
| `…` `·` `›` `▸` | markers, truncation, trees | yes |
| `─` `│` `┌` `├` `└` | borders, separators, bullets of a tree | yes |
| `▏` `▍` `▌` `▊` `█` | the menu marker, bars | yes |
| U+2801, U+28FF, U+E0B0 | nothing yet | yes |

### Width measurements from `m4-style`

All 25 additional glyphs below measured one cell in each of the 13
configurations. See `rig/expected` and the width table in `docs/terminals.md`.
Keep the fallback column as the design contingency for a future change.

| Glyph | Drawn by | Measured glyph to draw if it is not one cell everywhere |
| --- | --- | --- |
| U+258E, U+258B, U+2589 | charts: horizontal eighths | The nearest measured eighth: `▏`, `▌`, `▊` |
| U+2581 to U+2587 | charts: vertical eighths | `█` at whole rows |
| U+252C, U+2510, U+253C, U+2524, U+2534, U+2518 | charts, document: the rest of the box | `─` or `│` where the piece would be |
| U+2014 | charts: a missing value | `-` |
| U+2022 | document: a list bullet | `·` |
| U+25BE `▾` | widgets: an open tree node | `-` for open and `+` for closed |
| U+2501 `━`, U+2503 `┃`, U+250F `┏`, U+2513 `┓`, U+2517 `┗`, U+251B `┛` | widgets: the focused panel's border | The plain border, in `Accent` and bold, with `›` before the title |

The same run measured one more sample, `family_first_person`: U+1F468, the
first person of the `family_zwj` sample. Its check has two halves. Its text is
what `text_to_portable` makes of `family_zwj`, and it takes 2 cells in all 13
configurations. Rule P2 for families rests on it.

- Check each new glyph in all configurations before adding it. A failing
  glyph needs a measured replacement and a corresponding spec update. A
  change to the width of the first person requires revisiting P2.
- Derive the number of samples from the list.
- `rig/width-samples.json` holds the name, category and code points of every
  sample. A test beside the probe's table compares the two, and moves with the
  table when the probe does.
- `tests/measured_glyphs.rs`, left out of the published package, reads that file
  and every file of `rig/expected`. It checks every `char`: a character is
  covered exactly when it is printable ASCII or has a one-cell sample in all 13
  files. A glyph cannot be listed by hand.
- Toolkit text uses words where a symbol has no sample: `Up/Down` and not
  arrows, `[x]` and `[ ]` for checks.

## The isolation test

`rig/style-alone`, an unpublished workspace member, mounts
`src/style/mod.rs` by `#[path]` as its `style` module and depends on `ratatui`
and `unicode-segmentation` alone. A style file, its unit tests included, that
names anything else of this crate or another crate does not compile there, and
the error gives the file and the line. So the directory can move out whole.

`scripts/ci/check-features.sh` gains one line: `cargo tree` for the crate with
no features lists `ratatui`, `crossterm` and `unicode-segmentation` as its only
direct dependencies.

## Slice `m4-style`

Needs `m3-lab-files`. The probe measurements use its lab descriptor and
the report normalizer after the tests have moved to `rig/checks`.
This slice creates the crate with the whole `style` family,
`WidgetsError` with no family using it yet, the probe's new samples with their
run, the widths in `docs/terminals.md`, the umbrella's `widgets` feature,
`docs/widgets.md`, the crate README and the `clippy.toml` entries for the crates
that draw. `docs/widgets.md` is the crate's one page of prose, and every later
slice adds its own chapter to it.

The style family has landed in the umbrella. The recorded measurements
cover layers 3 to 7. Keep the layer 1 and 2 checks for later changes.

The umbrella test that compares the light and dark rule with the terminal
crate's comes with `m3-term-labs`, which needs this slice.

## Slice `m4-style-corrections`

After `m4-style`, verify the dark floor and the drawn-cluster contract in
layers 1 and 2, including the isolated style build. For ATK-37 split
U+1F1FA U+200B U+1F1F8 U+1F1E8 x at byte 7. At width 4 the first two
cells share bytes 0..11. Cutting to three cells gives the US flag and
an ellipsis. Compare both span layouts and a fixed-seed corpus, and
record scaling evidence separately from correctness tests. The public
signatures stay fixed. The first two app adoptions, document viewing and
the picker wait for both fixes.

---

# Layout and command

Milestone M10. `m10-layout` adds the `layout` family. `m10-keys` adds what reads
keys, `command::{motion, vim, keys}` and `input::line`, and proves it in every
terminal. `m10-command` adds the catalog, the palette, shortcuts and help.
`m10-widget-lab` adds the `mouse` feature.

## Rectangles and scrolling

```rust
// layout::rect
/// A rectangle of `size` in the middle of `area`, no larger than `area`. An
/// odd cell left over goes to the right and the bottom.
pub fn centered_rect(area: Rect, size: Size) -> Rect;

/// `area` without `horizontal` cells at each side and `vertical` rows at each
/// end. Empty, at the middle of `area`, when nothing is left.
pub fn inset_rect(area: Rect, horizontal: u16, vertical: u16) -> Rect;

// layout::scroll
/// The first row to show so that `row` is on screen, moving as little as
/// possible from `first_row` and leaving no blank rows after the last one.
pub fn first_row_to_show(
    first_row: usize,
    row: usize,
    visible_rows: usize,
    num_rows: usize,
) -> usize;

/// `offset` moved by `rows` and kept between 0 and the last full page. The
/// second value is how far it moved.
pub fn scroll_offset_by(
    offset: usize,
    rows: i32,
    visible_rows: usize,
    num_rows: usize,
) -> (usize, i32);
```

These two rules are used by every list and every scrollable body in the crate,
so a help window can no longer scroll past its wrapped text.

## Splits

```rust
// layout::split
/// The two panes of a split, whichever side each is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SplitPane { Primary, Secondary }

/// A side of the screen: left or top, right or bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SplitSide { Start, End }

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitSettings {
    /// Whether the panes are side by side or stacked. Default: side by side.
    pub direction: Direction,
    /// The primary pane's share, 1 to 99. Default: 50.
    pub primary_percent: u16,
    /// Cells between the panes. Default: 0.
    pub gutter: u16,
    /// The side the primary pane starts on. Default: `Start`.
    pub primary_side: SplitSide,
}
impl Default for SplitSettings;
impl SplitSettings {
    pub const fn with_direction(self, direction: Direction) -> Self;
    /// Kept between 1 and 99.
    pub const fn with_primary_percent(self, primary_percent: u16) -> Self;
    pub const fn with_gutter(self, gutter: u16) -> Self;
    pub const fn with_primary_side(self, primary_side: SplitSide) -> Self;
}

/// Two panes, which one has the focus, and which side each is on.
#[derive(Debug, Clone)]
pub struct SplitState { /* private */ }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplitAreas {
    pub primary: Rect,
    pub secondary: Rect,
}

impl SplitState {
    /// The primary pane has the focus.
    pub fn new(settings: SplitSettings) -> Self;
    pub fn areas(&self, area: Rect) -> SplitAreas;
    pub fn focused_pane(&self) -> SplitPane;
    pub fn pane_on(&self, side: SplitSide) -> SplitPane;
    /// Whether the focus moved.
    pub fn focus(&mut self, pane: SplitPane) -> bool;
    /// Focus the pane on that side of the screen, after any swap. Returns
    /// whether the focus moved, so an app can hand the key on when it did not.
    pub fn focus_side(&mut self, side: SplitSide) -> bool;
    /// Exchange the sides. The focus stays with its pane.
    pub fn swap_sides(&mut self);
}
```

The state reads no key: the apps use different ones, and one of them sends the
same chord to the focused pane when the focus did not move. It registers no
areas either, because the app already holds both rectangles. In a very small
area the gutter gives way first, and each pane keeps one cell while there are
two.

## Tabs

```rust
// layout::tabs
/// An id for a tab, given out once and never again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TabId(/* private */);

/// Gives out tab ids.
#[derive(Debug, Default)]
pub struct TabIds { /* private */ }
impl TabIds {
    pub fn new() -> Self;
    /// # Errors
    /// `TabIdsExhausted` after the last one. No id is ever used twice.
    pub fn issue(&mut self) -> Result<TabId, WidgetsError>;
}

/// One tab. `I` is the app's id: [`TabId`], an enum of views, or a string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tab<I> {
    pub id: I,
    pub label: String,
    /// A permanent tab cannot be closed.
    pub is_permanent: bool,
}
impl<I> Tab<I> {
    pub fn new(id: I, label: impl Into<String>) -> Self;
    pub fn permanent(id: I, label: impl Into<String>) -> Self;
}

/// Tabs in the order they were added, one of them active.
#[derive(Debug, Clone)]
pub struct TabsState<I> { /* private */ }

impl<I: Clone + Eq> TabsState<I> {
    /// The first tab is active. There is always at least one tab.
    pub fn new(first_tab: Tab<I>) -> Self;
    pub fn with_settings(self, settings: TabStripSettings) -> Self;

    pub fn tabs(&self) -> &[Tab<I>];
    pub fn active_id(&self) -> &I;
    pub fn active_index(&self) -> usize;

    /// Add a tab at the end without selecting it. `false`, and nothing
    /// changes, when the id is already there.
    pub fn insert(&mut self, tab: Tab<I>) -> bool;
    /// Close a tab. The one before it becomes active when it was the active
    /// one. `None` for an unknown id, a permanent tab, or the only tab.
    pub fn close(&mut self, id: &I) -> Option<Tab<I>>;
    pub fn rename(&mut self, id: &I, label: impl Into<String>) -> bool;
    /// Show another set, for tabs that depend on what is open. The active tab
    /// stays active when its id is still there, otherwise the first one is.
    /// `false`, and nothing changes, when `tabs` is empty or repeats an id.
    pub fn replace_tabs(&mut self, tabs: Vec<Tab<I>>) -> bool;

    /// Whether the active tab changed.
    pub fn select(&mut self, id: &I) -> bool;
    /// Select the tab with this number, from 1.
    pub fn select_number(&mut self, number: usize) -> bool;
    /// Move by this many tabs, wrapping. Whether the active tab changed.
    pub fn cycle(&mut self, steps: i32) -> bool;

    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a;
}

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabStripSettings {
    /// Whether labels are numbered from 1. Default: yes.
    pub is_numbered: bool,
    /// Between tabs. Default: two spaces.
    pub separator: String,
    /// Before the first tab, muted. Default: none.
    pub prefix: Option<String>,
}
impl Default for TabStripSettings;
impl TabStripSettings {
    pub const fn with_numbers(self, is_numbered: bool) -> Self;
    pub fn with_separator(self, separator: impl Into<String>) -> Self;
    pub fn with_prefix(self, prefix: impl Into<String>) -> Self;
}
```

- The strip is one row: ` 1 Main  2 notes `, with a space at each end when
  there is no prefix. The label of the active tab is `Accent` and bold, so it
  stands out without color too. Numbers and the other labels are `Muted`.
- With `prefix: "view"`, no numbers and ` · ` as separator, the same strip is a
  row of sub-views: `view · list · board`.
- A strip wider than its row keeps the active tab whole and shows `…` at each
  cut end. `to_widget_mut` remembers the first cell of such a strip, so moving
  between visible tabs does not shift it. An active tab that does not fit is
  shown from its start.
- Closing the first tab while it is active selects the one after it.
- Opening a tab in the background never takes the focus: `insert` does not
  select, and an app that wants to calls `select`.
- Ids never repeat, so a late event for a closed tab finds nothing. An app
  that restarts something inside one tab keeps its own counter beside the id.
- The app decides whether to show a strip with one tab, and what a change of
  tab resets.

## Modals

```rust
// layout::modal
/// At most one modal, owned by one field of the app.
#[derive(Debug, Clone)]
pub struct ModalHost<M> { /* private */ }

impl<M> ModalHost<M> {
    pub const fn new() -> Self;
    pub const fn is_open(&self) -> bool;
    pub const fn modal(&self) -> Option<&M>;
    pub const fn modal_mut(&mut self) -> Option<&mut M>;
    /// Open `modal` when nothing is open.
    ///
    /// # Errors
    /// Gives `modal` back when another one is open.
    pub fn open(&mut self, modal: M) -> Result<(), M>;
    /// Open `modal` whatever is open, and return what was.
    pub const fn replace(&mut self, modal: M) -> Option<M>;
    /// Close and return what was open. The app may act on it with its whole
    /// state in hand and `replace` it afterwards.
    pub const fn close(&mut self) -> Option<M>;
}
impl<M> Default for ModalHost<M>;
```

`M` is the app's enum of modals. Which layer a key goes to is
[`command::keys`](#which-layer-a-key-belongs-to).

## Frame

```rust
// layout::frame
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameAreas { pub header: Rect, pub body: Rect, pub footer: Rect }

/// Header, body and footer from top to bottom. When the area is too short,
/// the footer gives up its rows first, then the header, so the body keeps
/// `min_body_rows` for as long as it can.
pub fn split_frame(
    area: Rect,
    header_rows: u16,
    footer_rows: u16,
    min_body_rows: u16,
) -> FrameAreas;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrawerAreas { pub main: Rect, pub drawer: Rect }

/// A drawer at the bottom, as tall as its content wants, that never leaves
/// `main` fewer than `min_main_rows` while there are rows to give.
pub fn split_drawer(area: Rect, wanted_rows: u16, min_main_rows: u16) -> DrawerAreas;

/// Two equal columns with a gutter, which an odd cell widens, or the whole
/// area and `None` when it is narrower than `min_width`.
pub fn split_columns(area: Rect, min_width: u16, gutter: u16) -> (Rect, Option<Rect>);

/// A panel's border: heavy and `Accent` with the focus, light and `Muted`
/// without, so the difference does not depend on color. The title is
/// `Heading` and the hint `Muted`, each between two spaces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Panel { /* private */ }
impl Panel {
    pub fn new(title: impl Into<String>) -> Self;
    /// Shown at the bottom of the border.
    pub fn with_hint(self, hint: impl Into<String>) -> Self;
    pub const fn with_focus(self, is_focused: bool) -> Self;
    /// The block, for `Block::inner` and for drawing. Title and hint are cut
    /// to `width`.
    pub fn to_block(&self, width: u16, theme: &Theme) -> Block<'static>;
}
```

A header with a name at the left and a breadcrumb at the right is
`style::fit::join_to_width`.

## Status

```rust
// layout::status
/// Which message a status line shows, strongest first.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StatusTier {
    /// An answer to something the person just did.
    Flash,
    /// Something running.
    Background,
    /// Something wrong that stays wrong.
    Warning,
    /// What keys do.
    Hint,
}

/// How long a flash stays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlashEnd {
    /// Until the next key press.
    NextKey,
    /// Until this moment, whatever is pressed.
    At(Instant),
}

#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusOutcome {
    /// Nothing changed.
    Ignored,
    /// A flash ended. Draw again.
    Expired,
}

/// One row that shows the strongest of up to four messages.
#[derive(Debug, Clone, Default)]
pub struct StatusLine { /* private */ }

impl StatusLine {
    pub fn new() -> Self;
    pub fn flash(&mut self, message: Line<'static>, end: FlashEnd);
    pub fn set_background(&mut self, message: Option<Line<'static>>);
    pub fn set_warning(&mut self, message: Option<Line<'static>>);
    pub fn set_hint(&mut self, message: Option<Line<'static>>);
    /// Shown at the right end beside any message, for the one thing that must
    /// always be visible.
    pub fn set_pinned(&mut self, message: Option<Line<'static>>);
    pub fn visible_tier(&self) -> Option<StatusTier>;

    /// Call on every key press, before the key is handled.
    pub fn clear_on_key(&mut self) -> StatusOutcome;
    pub fn next_deadline(&self) -> Option<Instant>;
    pub fn tick(&mut self, now: Instant) -> StatusOutcome;

    /// One row.
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget<'a>(&'a self, theme: &'a Theme) -> impl Widget + 'a;
}

// layout::banner
/// A message that stays until the app removes it, wrapped to as many rows as
/// it needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Banner { /* private */ }
impl Banner {
    /// `label` names the kind in a word, `error` for one, so color is not
    /// needed to tell. It is drawn in `role`.
    pub fn new(role: Role, label: impl Into<String>, message: impl Into<String>) -> Self;
    /// For an app that sizes its layout from the text.
    pub fn num_rows(&self, width: u16) -> u16;
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget<'a>(&'a self, theme: &'a Theme) -> impl Widget + 'a;
}
```

A line without a style of its own takes its tier's: `Value` for a flash,
`Info`, `Warning` and `Muted` for the others, and a `pinned` line is `Muted`. A
new flash replaces the old one. In a row too narrow for a message and the pinned
text, the pinned text is shown alone. The message of a `Banner` is `Value`, only
its label is in the role, and a line break in the message starts a row.

## The line editor

```rust
// input::line
/// One line of text and a cursor.
#[derive(Clone, Default)]
pub struct LineEditor { /* private */ }

#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineOutcome {
    /// Not an editing key, or nothing for it to act on.
    Ignored,
    /// The cursor moved, or could not move further. The text is the same.
    Consumed,
    /// The text changed.
    Edited,
}

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineSettings {
    /// Whether keys move the cursor. Without it the cursor stays at the end
    /// and Left, Right, Home, End and their chords are `Ignored`, so an app
    /// can use Left to go back. Default: yes.
    pub is_cursor_movable: bool,
    /// The most grapheme clusters the line holds. Typing and pasting stop
    /// there. Default: no limit.
    pub max_clusters: Option<usize>,
}
impl Default for LineSettings;
impl LineSettings {
    pub const fn with_cursor_movable(self, is_cursor_movable: bool) -> Self;
    pub const fn with_max_clusters(self, max_clusters: usize) -> Self;
}

impl LineEditor {
    pub fn new() -> Self;
    /// The cursor starts at the end. Line breaks and control characters are
    /// treated as in a paste.
    pub fn from_text(text: impl Into<String>) -> Self;
    pub fn with_settings(self, settings: LineSettings) -> Self;

    pub fn text(&self) -> &str;
    /// The cursor as a byte offset on a grapheme boundary.
    pub fn cursor(&self) -> usize;

    pub fn handle_key(&mut self, key: &KeyEvent) -> LineOutcome;
    pub fn handle_paste(&mut self, text: &str) -> LineOutcome;
    /// Replace the text and put the cursor at its end.
    pub fn set_text(&mut self, text: impl Into<String>);
    pub fn clear(&mut self);

    /// What to draw in `width` cells, and where the cursor is in it.
    pub fn view(&self, width: u16, mask: Option<char>) -> LineView;
}

/// The visible part of a line editor.
#[derive(Clone, PartialEq, Eq)]
pub struct LineView {
    /// Portable text, no wider than the width.
    pub text: String,
    /// Cells from the left, always inside the width.
    pub cursor_column: u16,
}
```

| Key | Does |
| --- | --- |
| A character, with Shift or not | Inserts it |
| A character with Ctrl and Alt together, not an ASCII letter or digit | Inserts it: Windows reports AltGr this way |
| Backspace, Delete | Deletes one cluster |
| Ctrl+W, Alt+Backspace, Ctrl+Backspace | Deletes the word before the cursor |
| Ctrl+U, Ctrl+K | Deletes to the start, to the end |
| Left, Right, Ctrl+B, Ctrl+F | One cluster |
| Ctrl+Left, Ctrl+Right, Alt+Left, Alt+Right, Alt+B, Alt+F | One word |
| Home, End, Ctrl+A, Ctrl+E | The start, the end |
| Anything else | `Ignored` |

- Deleting in an empty line is `Ignored`. A filter that closes on Backspace
  needs no other rule.
- `handle_paste` turns each line break into one space and drops other control
  characters. A paste of nothing usable is `Consumed`.
- `view` shows the whole line when it and the cursor fit. Otherwise it shows
  the end of what is before the cursor, then as much after it as fits. It
  depends on nothing but its arguments and the text.
- `view` is portable text. `text` is what was typed, with whole clusters, and
  Backspace removes a joined emoji as one.
- With a mask, each cluster is one mask character, so the width says how many
  were typed and nothing else.
- `Debug` for `LineEditor` and `LineView` writes the number of clusters.

## Motions

```rust
// command::motion
/// A movement, or the two answers every list knows. The number is how many
/// times. 0 moves nothing.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Motion {
    /// By rows.
    Up(u16),
    Down(u16),
    /// By characters, or by columns.
    Left(u16),
    Right(u16),
    /// To the start of a later word.
    WordForward(u16),
    /// To the last character of this word or a later one.
    WordEnd(u16),
    /// To the start of an earlier word.
    WordBack(u16),
    /// To the first cell of the row.
    RowStart,
    /// To the first character of the row that is not a space.
    RowTextStart,
    /// To the last character of the row.
    RowEnd,
    HalfPageUp(u16),
    HalfPageDown(u16),
    PageUp(u16),
    PageDown(u16),
    /// To the first row.
    Start,
    /// To the last row.
    End,
    /// To the row or line with this number, from 1.
    Numbered(u16),
    /// Take the highlighted row.
    Open,
    /// Leave the way one came.
    Back,
}

impl Motion {
    /// The same motion with its number multiplied. `Start` and `End` become
    /// `Numbered(count)`. A motion without a number is unchanged.
    #[must_use]
    pub const fn with_count(self, count: u16) -> Self;
}

/// A key with its modifiers, as an app writes it in a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyChord { /* private */ }

impl KeyChord {
    pub const fn new(code: KeyCode, modifiers: KeyModifiers) -> Self;
    /// A key without modifiers.
    pub const fn plain(code: KeyCode) -> Self;
    /// A character as typed: `G` and `g` are different.
    pub const fn character(character: char) -> Self;
    pub const fn ctrl(character: char) -> Self;
    pub const fn alt(character: char) -> Self;
    /// Whether `key` is this chord, whatever its kind.
    pub fn matches(&self, key: &KeyEvent) -> bool;
}
/// `Ctrl+R`, `Alt+Enter`, `Page Down`, `j`.
impl Display for KeyChord;

/// Keys to the app's own motion type. An app may use the toolkit's `Motion`
/// or its own enum.
#[derive(Debug, Clone)]
pub struct MotionTable<M> { /* private */ }

impl<M: Clone> MotionTable<M> {
    pub fn new(bindings: impl IntoIterator<Item = (KeyChord, M)>) -> Self;
    /// Adds bindings. One for a chord already in the table replaces it.
    pub fn with_bindings(self, bindings: impl IntoIterator<Item = (KeyChord, M)>) -> Self;
    pub fn without(self, chords: &[KeyChord]) -> Self;
    /// Motions for which a held key counts once: `motion_for` answers `None`
    /// to a repeat of them.
    pub fn with_press_only(self, is_press_only: impl Fn(&M) -> bool) -> Self;
    /// Lets every `Alt` binding also answer to the character macOS types for
    /// Option and that key. For tables used where no text is typed.
    pub fn with_option_glyphs(self) -> Self;

    /// `None` for a release and for a key that is not in the table.
    pub fn motion_for(&self, key: &KeyEvent) -> Option<&M>;
    /// Whether `key` repeats a press-only motion. Such a key does nothing at
    /// all: it is neither the motion nor a key for something else.
    pub fn is_repeat_to_drop(&self, key: &KeyEvent) -> bool;
    /// The chords bound to `motion`, for help text.
    pub fn chords_for<'a>(&'a self, motion: &'a M) -> impl Iterator<Item = KeyChord> + 'a
    where
        M: PartialEq;
}

impl MotionTable<Motion> {
    /// For a list below a field being typed into.
    pub fn typing() -> Self;
    /// For a list where letters are free, reachable with either hand.
    pub fn one_handed() -> Self;
    /// For text, as in vim, without operators.
    pub fn vim() -> Self;
}
```

How a chord matches, so tables hold in every terminal:

| Situation | Rule |
| --- | --- |
| A character without Ctrl or Alt | The character decides. The Shift bit is not looked at, because terminals differ in setting it. |
| Ctrl and a letter | Either case: a terminal sends the same byte for both. A chord made with Shift as well needs the Shift bit, which only the kitty flags give. |
| Ctrl+J from a Windows console | It arrives as Enter with Ctrl, and a chord for Ctrl+J answers it. |
| Alt and a letter | The case counts. Alt and Meta are the same. |
| `BackTab` | Equal to Shift+Tab |
| Lock and keypad states | Not looked at |

The built-in tables:

| Motion | `typing()` | `one_handed()` | `vim()` |
| --- | --- | --- | --- |
| `Up(1)`, `Down(1)` | Up, Ctrl+P, Ctrl+K; Down, Ctrl+N, Ctrl+J | Up, k, w, Ctrl+P; Down, j, s, Ctrl+N | Up, k; Down, j |
| `Left(1)`, `Right(1)` | | | Left, h; Right, l |
| `WordForward`, `WordEnd`, `WordBack` | | | w, e, b |
| `RowStart`, `RowTextStart`, `RowEnd` | | | 0 and Home, ^, $ and End |
| `HalfPageUp`, `HalfPageDown` | | | Ctrl+U, Ctrl+D |
| `PageUp`, `PageDown` | the keys of that name | the same | the same |
| `Start`, `End` | Ctrl+Home, Ctrl+End | Home, g; End, G | G for `End`. `gg` is the grammar's. |
| `Numbered(1..=9)` | | 1 to 9 | |
| `Open` | Enter | Enter, Space, Right, l, d | |
| `Back` | | Left, h, a, Backspace | |

Every letter in `one_handed()` but `g` is bound in both cases. `Open` and
`Numbered` are press-only in all three. Esc is in none: what it leaves is the
part's or the app's to say.

## Vim counts and `gg`

```rust
// command::vim
/// Reads vim's counts and `gg` in front of a motion table.
#[derive(Debug, Clone)]
pub struct VimGrammar { /* private */ }

#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VimOutcome {
    /// Not a motion. Anything pending is dropped.
    Ignored,
    /// Part of a motion: a digit, or the first `g`.
    Pending,
    /// A whole motion, its count applied.
    Moved(Motion),
}

impl Default for VimGrammar;
impl VimGrammar {
    /// `MotionTable::vim()`.
    pub fn new() -> Self;
    pub fn with_table(table: MotionTable<Motion>) -> Self;
    pub fn handle_key(&mut self, key: &KeyEvent) -> VimOutcome;

    /// The count typed so far, for a status line.
    pub fn pending_count(&self) -> Option<u16>;
    /// Whether one `g` was typed.
    pub fn is_start_pending(&self) -> bool;
    /// Takes the count, for an operator the caller handles itself: `3x`, or
    /// the 3 of `3dd`.
    pub fn take_count(&mut self) -> Option<u16>;
    /// Drops everything pending.
    pub fn clear(&mut self);
}
```

- A count is at most 9999, and more digits leave it there. A first `0` is not
  a count, so it reaches the table.
- `gg` is `Start` and `5gg` is `Numbered(5)`, as `5G` is.
- An editor adds operators on top without changing the grammar. It looks at
  each key first: on an operator it calls `take_count` and remembers both, and
  the next `Moved(motion)` gives it the range. When the grammar answers
  `Ignored`, the editor drops its operator too.
- A pager whose `d` and `u` move by half a page adds those two bindings to
  `MotionTable::vim()`.

## Keys

```rust
// command::keys
/// Whether a key was pressed for the first time, not repeated or released.
pub const fn is_press(key: &KeyEvent) -> bool;

/// A key held with Alt, however the terminal reported it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AltKey {
    /// The key, without the modifier.
    pub character: char,
    /// Whether the terminal reported Alt. Otherwise it sent the character
    /// macOS types for Option and that key, and an app with no use for the
    /// key should treat it as text.
    pub is_from_chord: bool,
}

/// `key` as an Alt key. `None` when it is neither an Alt chord with a
/// character nor one of the characters of [`option_glyph_to_key`].
pub fn decode_alt_key(key: &KeyEvent) -> Option<AltKey>;

/// The key that types `glyph` with Option on the US layout of macOS.
pub const fn option_glyph_to_key(glyph: char) -> Option<char>;
```

iTerm2 sends, by default, the character the layout has for Option and a key.
The table:

| Keys | Characters |
| --- | --- |
| 1 to 9, 0 | U+00A1, U+2122, U+00A3, U+00A2, U+221E, U+00A7, U+00B6, U+2022, U+00AA, U+00BA |
| a b c d f g h | U+00E5, U+222B, U+00E7, U+2202, U+0192, U+00A9, U+02D9 |
| j k l m o p q | U+2206, U+02DA, U+00AC, U+00B5, U+00F8, U+03C0, U+0153 |
| r s t v w x y z | U+00AE, U+00DF, U+2020, U+221A, U+2211, U+2248, U+00A5, U+03A9 |
| `[` `]` `-` `=` `;` `,` `.` `/` `\` | U+201C, U+2018, U+2013, U+2260, U+2026, U+2264, U+2265, U+00F7, U+00AB |
| u, a dead key | U+00A8 or U+0308 |
| e, a dead key | U+00B4 or U+0301 |

- A dead key waits for the next one, and what a terminal sends for it alone is
  not the same everywhere. `u` is known from an app's use. **Pending proof, in
  `m10-keys`:** the lab presses Option+U and Option+E in iTerm2 with its default
  setting. The table is corrected to what arrives and the press is proved
  again before the slice lands. If a terminal sends nothing until the next key,
  no table can decode it: that row is then held for a change to this spec,
  which says what its commands use instead. The other dead keys (i, n and the
  backtick) stay out until a part needs one.
- Other layouts type other characters. An app documents its Alt keys together
  with iTerm2's setting that makes Option send Escape, which works for all.
- xterm.js on macOS, Orca included, sends nothing for Option and a letter
  unless its own setting is changed. On Linux and Windows it reports Alt. So
  no command may be reachable by Alt alone: the palette lists every one.

### Which layer a key belongs to

```rust
// command::keys
/// One layer of an app's keyboard.
pub struct KeyLayer<'a, L> {
    /// The app's name for it.
    pub id: L,
    pub claim: KeyClaim<'a>,
}

/// Which keys a layer takes.
pub enum KeyClaim<'a> {
    /// The layer is not there right now.
    Closed,
    /// Every key. Layers below see none.
    AllKeys,
    /// The keys the function answers `true` to.
    Keys(&'a dyn Fn(&KeyEvent) -> bool),
}

impl KeyClaim<'_> {
    /// Every key while `is_open`, none otherwise: a modal.
    pub const fn when_open(is_open: bool) -> Self;
}

/// The first layer that takes `key`, from the top down.
pub fn find_key_layer<L: Copy>(
    key: &KeyEvent,
    layers: &[KeyLayer<'_, L>],
) -> Option<L>;
```

An app writes its precedence once, as a list, and tests it as a table:

```rust
let layer = find_key_layer(&key, &[
    KeyLayer { id: Layer::Quit, claim: KeyClaim::Keys(&|key| QUIT.matches(key)) },
    KeyLayer { id: Layer::Modal, claim: KeyClaim::when_open(modal.is_open()) },
    KeyLayer { id: Layer::Global, claim: KeyClaim::Keys(&|key| global.motion_for(key).is_some()) },
    KeyLayer { id: Layer::Pane, claim: KeyClaim::AllKeys },
]);
```

A chord that must always work goes above the modal. A modal takes every key,
used or not, so nothing leaks to the pane below it.

## The command catalog

```rust
// command::catalog
/// One command an app offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CatalogEntry<C, R = ()> {
    /// The app's command, usually a variant of an enum it matches in full.
    pub command: C,
    /// What it is called when nothing is known about its target.
    pub label: &'static str,
    /// What must exist before it can run. `None` for nothing.
    pub requirement: Option<R>,
}

/// Every command an app has, in the order a palette lists them.
#[derive(Debug, Clone, Copy)]
pub struct Catalog<C: 'static, R: 'static = ()> { /* private */ }

impl<C: Clone + PartialEq, R> Catalog<C, R> {
    pub const fn new(entries: &'static [CatalogEntry<C, R>]) -> Self;
    pub const fn entries(&self) -> &'static [CatalogEntry<C, R>];
    pub fn entry_for(&self, command: &C) -> Option<&'static CatalogEntry<C, R>>;
    /// Rows for a palette. `to_label` words each row for the moment the
    /// palette opens, and leaves a command out with `None`.
    pub fn to_palette_rows(
        &self,
        shortcuts: &ShortcutTable<C>,
        to_label: impl FnMut(&CatalogEntry<C, R>) -> Option<String>,
    ) -> Vec<PaletteRow<C>>;
}
```

A requirement is the app's own type: "a task", "a file". When a chosen command
has one that is not met, the app opens a picker for it first. The toolkit
carries the value and does not act on it.

## The command palette

```rust
// command::palette
/// One command to choose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteRow<A> {
    pub action: A,
    pub label: String,
    /// The keys that run it without the palette.
    pub shortcut: Option<String>,
}
impl<A> PaletteRow<A> {
    pub fn new(action: A, label: impl Into<String>) -> Self;
    pub fn with_shortcut(self, shortcut: impl Into<String>) -> Self;
}

#[non_exhaustive]
#[derive(Debug, Clone)]
pub struct PaletteSettings {
    /// What the commands act on, under the title. Default: none.
    pub subtitle: Option<String>,
    /// Shown when the filter leaves nothing. Default: `nothing matches`.
    pub no_match: String,
    /// Default: the palette's row of the table of list settings.
    pub list: ListSettings,
}
impl Default for PaletteSettings;
impl PaletteSettings {
    pub fn with_subtitle(self, subtitle: impl Into<String>) -> Self;
    pub fn with_no_match(self, no_match: impl Into<String>) -> Self;
    pub fn with_list(self, list: ListSettings) -> Self;
}

/// A filter field above numbered commands. Also the shape of every short
/// "choose one of these" list an app filters by typing.
#[derive(Clone)]
pub struct PaletteState<A> { /* private */ }

#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaletteOutcome<A> {
    Ignored,
    Consumed,
    /// Enter on a row.
    Chosen(A),
    /// Esc or Ctrl+C.
    Cancelled,
}

impl<A: Clone> PaletteState<A> {
    pub fn new(title: impl Into<String>, rows: Vec<PaletteRow<A>>) -> Self;
    pub fn with_settings(self, settings: PaletteSettings) -> Self;

    pub fn title(&self) -> &str;
    pub fn query(&self) -> &str;
    pub fn rows(&self) -> &[PaletteRow<A>];
    /// The rows the filter keeps.
    pub fn visible_rows(&self) -> impl Iterator<Item = usize> + '_;
    /// `None` when the filter keeps no row.
    pub fn highlighted_row(&self) -> Option<usize>;
    pub fn highlight_row(&mut self, row: usize) -> bool;

    pub fn handle_key(&mut self, key: &KeyEvent) -> PaletteOutcome<A>;
    pub fn handle_paste(&mut self, text: &str) -> PaletteOutcome<A>;
    pub fn apply(&mut self, motion: Motion) -> PaletteOutcome<A>;
    pub fn scroll_by(&mut self, rows: i32) -> i32;
    pub fn scroll_to_start(&mut self);
    pub fn scroll_to_end(&mut self);
    pub fn page_rows(&self) -> u16;
    pub fn record_size(&mut self, size: Size);

    /// The size that shows everything, no larger than fits in `available`.
    pub fn wanted_size(&self, available: Size) -> Size;
    pub fn cursor_position(&self, area: Rect) -> Option<Position>;
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a;
}

/// Whether `text` holds every word of `query`, in any order and any case.
pub fn has_every_word(text: &str, query: &str) -> bool;
```

- **Order of keys.** The motion table first, then the line editor, then Esc
  and Ctrl+C. So Ctrl+K moves up here and does not delete, and Ctrl+U and
  Ctrl+W edit.
- **Filter by words.** `has_every_word` over `"{number}. {label}"`: `pane new`
  finds `New agent pane`, and typing `12` finds row 12. A row keeps the number
  it had when the palette opened.
- A change of the query highlights the first row that is left. The number of
  commands does not change while a palette is open: an app opens a new one.
- **Enter with no row left is `Consumed`.** The palette stays open with its
  query, so a mistyped letter can be taken back.
- **Rows** are marker, number right-aligned, label, and the shortcut against
  the right edge. The label is cut before the shortcut is.
- **`wanted_size`**: as wide as the widest row plus a gutter of 3, at least 55.
  As tall as all rows, the field, a blank row and the border, at most three
  fifths of the height but at least 12 rows when there are that many. When the
  rows do not fit, the last row says `{position}/{count}`.
- The border and the background are the app's: it draws `Clear` and a
  [`Panel`](#frame), and gives the inside to the palette.

## Shortcuts

```rust
// command::shortcuts
/// How a row names its keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutKeys {
    /// The chords themselves, joined with `/`. The parity check can press
    /// them.
    Chords(&'static [KeyChord]),
    /// Words, for a range (`1-9`) or a grammar (`[count]j`).
    Text(&'static str),
}

/// What a row runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutCommands<C: 'static> {
    /// These commands, by what is focused.
    Runs(&'static [C]),
    /// No command of the catalog, and why.
    None(&'static str),
}

/// One row of an app's keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut<C: 'static> {
    pub keys: ShortcutKeys,
    /// One or two words, for the footer.
    pub label: &'static str,
    /// A sentence, for the help window.
    pub description: &'static str,
    /// The heading it is listed under.
    pub group: &'static str,
    pub is_in_footer: bool,
    pub commands: ShortcutCommands<C>,
}

/// Every shortcut of an app, once.
#[derive(Debug, Clone, Copy)]
pub struct ShortcutTable<C: 'static> { /* private */ }

impl<C: Clone + PartialEq> ShortcutTable<C> {
    pub const fn new(rows: &'static [Shortcut<C>]) -> Self;
    pub const fn rows(&self) -> &'static [Shortcut<C>];
    /// The first keys that run `command`, as text.
    pub fn keys_for(&self, command: &C) -> Option<String>;
    /// Rows by group, groups in the order they first appear.
    pub fn groups(&self) -> Vec<(&'static str, Vec<&'static Shortcut<C>>)>;
    /// One row of keys and labels. `pinned` keeps its place at the right end,
    /// and shortcuts that do not fit whole are left out.
    pub fn footer_line(&self, width: u16, pinned: &Line<'_>, theme: &Theme) -> Line<'static>;
    /// The rows of the help window.
    pub fn help_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
}

/// A window over long content: a help table, or any lines.
#[derive(Debug, Clone)]
pub struct HelpState { /* private */ }

#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelpOutcome {
    Ignored,
    Consumed,
    /// Esc, Ctrl+C or one of the app's own closing chords.
    Closed,
}

impl HelpState {
    pub fn from_shortcuts<C: Clone + PartialEq>(table: &ShortcutTable<C>) -> Self;
    /// Any lines. They are wrapped to the window.
    pub fn from_lines(lines: Vec<Line<'static>>) -> Self;
    /// Chords that close it besides Esc and Ctrl+C, the one that opened it
    /// for instance.
    pub fn with_closing_chords(self, chords: Vec<KeyChord>) -> Self;
    pub fn handle_key(&mut self, key: &KeyEvent) -> HelpOutcome;
    pub fn apply(&mut self, motion: Motion) -> HelpOutcome;
    pub fn scroll_by(&mut self, rows: i32) -> i32;
    pub fn scroll_to_start(&mut self);
    pub fn scroll_to_end(&mut self);
    pub fn page_rows(&self) -> u16;
    pub fn record_size(&mut self, size: Size);
    pub fn wanted_size(&self, available: Size) -> Size;
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a;
}
```

The help window lists keys in `Accent`, right-aligned in their own column, and
descriptions wrapped beside them. Its scroll ends at the wrapped height.

### Parity checks

```rust
// command::shortcuts::parity
/// Something the catalog and the shortcuts disagree on.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParityProblem<C> {
    /// A shortcut runs a command no palette lists.
    NotInCatalog { keys: String, command: C },
    /// The catalog lists a command twice.
    RepeatedCommand(C),
    /// Two commands have this label.
    RepeatedLabel(&'static str),
    /// A label is empty, starts with a small letter or ends with a period.
    MalformedLabel(&'static str),
    /// Two rows name the same chord for the same group.
    RepeatedChord(KeyChord),
    /// Pressing the chord does not run what the row says.
    WrongKeys { chord: KeyChord, listed: Vec<C>, runs: Option<C> },
}
impl<C: Debug> Display for ParityProblem<C>;

/// Everything wrong, or nothing. `command_for` is the app's own dispatch: the
/// command a chord runs.
pub fn find_parity_problems<C: Clone + PartialEq, R>(
    catalog: &Catalog<C, R>,
    shortcuts: &ShortcutTable<C>,
    command_for: impl Fn(&KeyEvent) -> Option<C>,
) -> Vec<ParityProblem<C>>;
```

An app asserts the list is empty in one test. `WrongKeys` is what catches a
footer that names a key the app no longer binds. Rows with `ShortcutKeys::Text`
are not pressed.

## Slices of M10

| Slice | Needs | Adds | Testing layers |
| --- | --- | --- | --- |
| `m10-layout` | `m4-style` | The `layout` family and `draw.rs` | 1 and 2: it reads no key and writes only cells |
| `m10-keys` | `m10-layout`, `m7-pty-render` | `command::{motion, vim, keys}`, `input::line`, and a minimal `examples/widget_lab.rs` with the key fixtures | 1 and 2, and 3 to 7 for every key and paste it decodes |
| `m10-command` | `m10-keys` | `command::{catalog, palette, shortcuts}` and the help window | 1 and 2: its keys are the ones `m10-keys` proved |
| `m10-widget-lab` | `m10-command`, `m8-agent-control`, `m9a-document-open` | The `mouse` feature, areas for tabs and the palette, their scenes in `widget_lab`, the umbrella's `mouse` glue | The full matrix, 1 to 7 |

`m10-keys` waits for `m7-pty-render`, and `m10-widget-lab` for
`m8-agent-control` and `m9a-document-open`, because they share the terminal
docs and the umbrella's `mouse` glue. The parts of this crate use nothing of
theirs.

### `widget_lab`

It follows the rules for example programs: `--log <path>`, one JSON object per
line, `<path>.ready` once the modes are written, `Ctrl+Q` to leave and
`Ctrl+X` to panic. The terminal is set up and given back by the guard of
`avandar-tui-term`, a development dependency.

In `m10-keys` it shows a line editor and a plain list of motions, one of them
focused. `m10-widget-lab` adds a tab strip and a palette. It logs for each
event:

```json
{"event":"key","code":"Char('˙')","modifiers":"","kind":"Press"}
{"decoded":"alt","character":"h","is_from_chord":false}
{"motion":"Down(1)","table":"one_handed"}
{"part":"tabs","did_change":true,"active":2}
```

| Asserted in each of the 13 configurations | How | Slice |
| --- | --- | --- |
| Each chord of the three built-in tables gives its motion | The harness presses the real key | `m10-keys` |
| Option and a letter gives the same `AltKey.character` as Alt and that letter | iTerm2 with its default and with Escape. xterm.js on Linux and Windows. On macOS xterm.js and Orca, the lab asserts that nothing arrives by default. | `m10-keys` |
| Ctrl+J is `Down(1)` in the `typing()` table and Enter is `Open` | They are different keys: on Unix two bytes, on Windows Enter with and without Ctrl | `m10-keys` |
| Backspace and Ctrl+H | The line editor deletes on the first. Where a terminal sends one byte for both, the lab asserts what `docs/terminals.md` measured there. | `m10-keys` |
| Alt+Enter and Ctrl+J | The key that arrives for each, as `docs/terminals.md` has it per configuration, for [compose](#compose) | `m10-keys` |
| A two-line paste | One edit where bracketed paste reaches the program, and the measured key presses where it does not | `m10-keys` |
| A click on a tab and on a palette row reports that target | Through `HitAreas` | `m10-widget-lab` |

`m10-keys` adds one descriptor file for the lab, which `m3-lab-files` made the
only thing a new lab needs, and scenario files of its own. No list shared with
another lab changes.

---

# Pick and tree

Milestone M11. `m11-pick` adds everything but the last two sections.
`m11-fuzzy-tree` adds the fuzzy picker and the tree.

## What every list part has

The parts below differ in what a row is and what choosing means. The **list
set** is one set of methods with one substitution: `Outcome` is the type in the
part's row of the table. The blocks that follow show what is a part's own, and
its `impl` has these as well:

```rust
// The list set.
pub fn default_settings() -> ListSettings;
pub fn with_settings(self, settings: ListSettings) -> Self;

/// `None` when there is no row to highlight.
pub fn highlighted_row(&self) -> Option<usize>;
/// `false` when there is no such row or it cannot be highlighted.
pub fn highlight_row(&mut self, row: usize) -> bool;

pub fn handle_key(&mut self, key: &KeyEvent) -> Outcome;
pub fn apply(&mut self, motion: Motion) -> Outcome;
pub fn scroll_by(&mut self, rows: i32) -> i32;
pub fn scroll_to_start(&mut self);
pub fn scroll_to_end(&mut self);
pub fn page_rows(&self) -> u16;

pub fn record_size(&mut self, size: Size);
pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a;
```

```rust
// The typing set, for a part with a field in it.
pub fn handle_paste(&mut self, text: &str) -> Outcome;
/// `None` while the field is not being typed in.
pub fn cursor_position(&self, area: Rect) -> Option<Position>;
```

| Part | `Outcome` | Sets | A row, in `highlighted_row` and `highlight_row` |
| --- | --- | --- | --- |
| `MenuState<I, A>` | `MenuOutcome<I, A>` | list | A row of the open menu |
| `SelectState<V>` | `SelectOutcome<V>` | list | An answer |
| `ListingState<K>` | `ListingOutcome<K>` | list, typing | A row of the listing, filter or not |
| `BlockListState` | `BlockListOutcome` | list | An item, however many lines it has |
| `QuickPickState<V>` | `QuickPickOutcome<V>` | list | A choice |
| `ChecklistState<V>` | `ChecklistOutcome<V>` | list, typing | A row, checked or not |
| `FuzzyState<T>` | `FuzzyOutcome` | list, typing | An item, in the order the app gave them |

`PaletteState`, `HelpState`, `ChoiceState`, `ComposeState`, `ResultHold` and
`TreeState` show all their methods where they are described.

- Every outcome enum is `#[must_use]`, `#[non_exhaustive]`, derives `Debug`,
  `Clone`, `PartialEq` and `Eq`, and has `Ignored` and `Consumed`. Those named
  in [What `Debug` shows](#what-debug-shows) have that `Debug` instead.
- `Numbered(n)` highlights row `n` and does not choose it, except in the
  quick-pick. A number past the end is `Consumed` and changes nothing.
- A motion a list has no use for (`Left`, the word motions) is `Ignored`.
- Esc and Ctrl+C are read by every part that can be left, menus excepted.
- Resizing and drawing again follow the table in [Drawing](#drawing): neither
  moves the highlight or changes a filter.
- The last row is `ListSettings::hint`, when the size leaves room for one row
  of the list as well. In a low window a list keeps one row, then the title or
  the field gets one, then the hint, then the column headers and the blank row. A
  refusal takes the last row even without a hint.

## Menus

```rust
// pick::menu
/// Where a menu row leads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuDestination<I, A> {
    /// Another menu.
    Submenu(I),
    /// Something for the app to do.
    Action(A),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuRow<I, A> {
    pub label: String,
    pub destination: MenuDestination<I, A>,
    /// Muted, after the label.
    pub note: Option<String>,
}
impl<I, A> MenuRow<I, A> {
    pub fn submenu(label: impl Into<String>, id: I) -> Self;
    pub fn action(label: impl Into<String>, action: A) -> Self;
    pub fn with_note(self, note: impl Into<String>) -> Self;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Menu<I, A> {
    pub id: I,
    /// Its name in the breadcrumb.
    pub name: String,
    pub rows: Vec<MenuRow<I, A>>,
}

/// Every menu of an app, one of them home.
#[derive(Debug, Clone)]
pub struct MenuSet<I, A> { /* private */ }
impl<I: Clone + Eq, A: Clone> MenuSet<I, A> {
    pub fn new(home: Menu<I, A>) -> Self;
    /// Adds a menu, or replaces the one with the same id.
    pub fn with_menu(self, menu: Menu<I, A>) -> Self;
    pub fn menu(&self, id: &I) -> Option<&Menu<I, A>>;
    /// Ids a row leads to and no menu has. Empty in a correct app, which
    /// says so in a test.
    pub fn missing_submenus(&self) -> Vec<I>;
}

/// The open menus, home first, each with its highlighted row.
#[derive(Debug, Clone)]
pub struct MenuState<I, A> { /* private */ }

pub enum MenuOutcome<I, A> {
    /// Also `Back` at home, so the app decides what leaving means.
    Ignored,
    Consumed,
    /// A submenu opened.
    Opened(I),
    /// The menu with this id closed and the one above it shows.
    Closed(I),
    Chosen(A),
}

impl<I: Clone + Eq, A: Clone> MenuState<I, A> {
    pub fn new(menus: MenuSet<I, A>) -> Self;
    /// Other rows for the same menus. Open menus stay open, and highlighted
    /// rows stay where they were, as far as the new rows reach. A menu that
    /// is gone closes.
    pub fn replace_menus(&mut self, menus: MenuSet<I, A>);
    pub fn open_menu(&self) -> &Menu<I, A>;
    /// The names from home to the open menu.
    pub fn breadcrumb(&self) -> Vec<&str>;
    /// The ids from home to the open menu.
    pub fn path(&self) -> Vec<&I>;
    pub fn open(&mut self, id: &I) -> bool;
    /// Whether a menu closed.
    pub fn close(&mut self) -> bool;
    pub fn go_home(&mut self);
}
```

- **Remembered levels.** The set remembers the highlighted row of each menu by
  id. Opening it again, from anywhere, comes back to that row. Opening a menu
  that is open already goes back to it.
- **Rows** are the marker, a right-aligned number and a period, the label, the
  note, and a `›` at the right edge of a row that leads to a submenu. Two
  cells are always kept for the `›`, so labels are cut at the same column.
- A menu without rows draws nothing and answers `Consumed` to `Open`.
- Esc is not read here. Apps give it to "go home" or to "go back" and call
  `go_home` or `close`.

### Menus from a command definition

```rust
// pick::clap_menu, behind `clap`
/// One subcommand of a `clap` definition.
#[derive(Debug, Clone)]
pub struct ClapSubcommand<'a> {
    /// The words from the program to here, the program's name left out.
    pub path: Vec<String>,
    pub command: &'a clap::Command,
    /// Whether it has visible subcommands of its own.
    pub has_subcommands: bool,
}

/// The visible subcommands below `path`, in the order they were defined.
/// `help` and hidden ones are left out. Words of `path` may be aliases.
///
/// # Errors
/// `CommandPathNotFound` when there is no such command.
pub fn clap_subcommands<'a>(
    command: &'a clap::Command,
    path: &[&str],
) -> Result<Vec<ClapSubcommand<'a>>, WidgetsError>;

/// Every visible command without visible subcommands, for a test that a menu or
/// a form covers each.
pub fn clap_leaf_paths(command: &clap::Command) -> Vec<Vec<String>>;
```

The app maps each `ClapSubcommand` to a `MenuRow` with a label of its own, or
to none, and builds a `Menu` from the rows. The path is what it hands to its
own runner, so a menu and a typed command cannot drift apart.

## The selection prompt

```rust
// pick::select
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectRow<V> {
    pub value: V,
    pub label: String,
    /// After the label and a colon.
    pub detail: Option<String>,
}
impl<V> SelectRow<V> {
    pub fn new(value: V, label: impl Into<String>) -> Self;
    pub fn with_detail(self, detail: impl Into<String>) -> Self;
}

/// A question and its numbered answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Select<V> {
    pub header: String,
    pub rows: Vec<SelectRow<V>>,
}
impl<V> Select<V> {
    pub fn new(header: impl Into<String>, rows: Vec<SelectRow<V>>) -> Self;
    /// The question and every row, with no marker: for output nobody can
    /// answer in place.
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
}

#[derive(Debug, Clone)]
pub struct SelectState<V> { /* private */ }

pub enum SelectOutcome<V> {
    Ignored,
    Consumed,
    Chosen { row: usize, value: V },
    /// `Back`, Esc, Ctrl+C or Ctrl+D.
    Cancelled,
}

impl<V: Clone> SelectState<V> {
    pub fn new(select: Select<V>) -> Self;
    pub fn select(&self) -> &Select<V>;
    /// Rows the whole prompt takes at this width, for a host that makes room
    /// below a shell prompt.
    pub fn num_lines(&self, width: u16) -> usize;
}
```

- A row is `{marker}{number}. {label}: {detail}`, wrapped with later lines
  indented to the label.
- The header is in `Prompt` and stays on screen. A row is shown whole or not
  at all, unless it alone is taller than the space, in which case its start
  shows.

## The listing

A list to look through: columns, groups, a search, and a reason on each row
that cannot be chosen. The data and the browsing are two types, so the same
listing goes to a pipe.

```rust
// pick::listing
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListingColumn {
    pub header: String,
    /// How its cells look, unless the row says otherwise.
    pub paint: Paint,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListingGroup {
    /// The heading as shown. Rows with equal labels are one group.
    pub label: String,
    pub paint: Paint,
}

/// What Enter does on a row.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListingAnswer {
    /// Returns its key.
    Chosen,
    /// Shows this reason and stays.
    Refused(String),
    /// Nothing: there is no more to see.
    Nothing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListingRow<K> {
    /// What the app knows the row by. Not shown, not searched.
    pub key: K,
    /// One text per column. Missing cells are empty, extra ones are ignored.
    pub cells: Vec<String>,
    pub group: Option<ListingGroup>,
    /// On a line of its own below the cells. Searched.
    pub note: Option<String>,
    /// For the whole row, instead of each column's.
    pub paint: Option<Paint>,
    pub answer: ListingAnswer,
}
impl<K> ListingRow<K> {
    /// No group, note or paint, and Enter chooses it.
    pub fn new(key: K, cells: Vec<String>) -> Self;
}

/// The words a listing draws.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListingWords {
    /// What one row is called in the count, `entry` for one. Default: `row`.
    pub one: String,
    /// What several are called, `entries`. Default: `rows`.
    pub many: String,
    /// Between the two counts of a filter. Default: `of`.
    pub of: String,
    /// Before the query of a filter that is kept. Default: `filter:`.
    pub filter: String,
    /// Before the query when nothing matches. Default: `nothing matches`.
    pub no_match: String,
    /// Shown instead of rows when there are none at all. Default: `nothing
    /// here`.
    pub empty: String,
}
impl Default for ListingWords;
impl ListingWords {
    pub fn with_one(self, one: impl Into<String>) -> Self;
    pub fn with_many(self, many: impl Into<String>) -> Self;
    pub fn with_of(self, of: impl Into<String>) -> Self;
    pub fn with_filter(self, filter: impl Into<String>) -> Self;
    pub fn with_no_match(self, no_match: impl Into<String>) -> Self;
    pub fn with_empty(self, empty: impl Into<String>) -> Self;
}

#[derive(Clone, PartialEq, Eq)]
pub struct Listing<K> {
    pub title: String,
    pub columns: Vec<ListingColumn>,
    pub rows: Vec<ListingRow<K>>,
    /// A filter to start with. Empty shows every row.
    pub query: String,
    pub words: ListingWords,
}
impl<K> Listing<K> {
    pub fn new(
        title: impl Into<String>,
        columns: Vec<ListingColumn>,
        rows: Vec<ListingRow<K>>,
    ) -> Self;
    /// Positions of the rows that hold every word of the query.
    pub fn matching_rows(&self) -> Vec<usize>;
    /// Title and count, a blank row, the column headers, and the rows under
    /// their groups. No marker and no numbers.
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
}

#[derive(Clone)]
pub struct ListingState<K> { /* private */ }

pub enum ListingOutcome<K> {
    Ignored,
    Consumed,
    /// Enter on a row whose answer is `Chosen`.
    Chosen(K),
    /// `Back`, `q`, Esc with no filter, or Ctrl+C.
    Cancelled,
}

impl<K: Clone + PartialEq> ListingState<K> {
    /// Starts with the listing's query as a kept filter.
    pub fn new(listing: Listing<K>) -> Self;
    pub fn listing(&self) -> &Listing<K>;
    pub fn query(&self) -> &str;
    /// Whether keys go to the search field.
    pub fn is_searching(&self) -> bool;
    pub fn highlighted_key(&self) -> Option<&K>;
    /// Other rows. The highlight stays on the same key, or on the nearest
    /// position when that row is gone. The filter stays.
    pub fn replace_rows(&mut self, rows: Vec<ListingRow<K>>);
    /// Show a reason the app found, until the next key.
    pub fn refuse(&mut self, reason: impl Into<String>);
}
```

| Keys | While moving | While searching |
| --- | --- | --- |
| `/` | Start searching | Text |
| Letters, digits, Space | The key table, and `u` for a page up | Text |
| Up, Down, Page Up, Page Down | Move | Move |
| Enter | The row's answer | Keep the filter, and leave the search |
| Esc | Drop the filter if there is one, otherwise `Cancelled` | Drop the filter, and leave the search |
| Backspace | The key table (`Back`) | Delete, or leave the search when empty |
| `q` | `Cancelled` | Text |

- **Search.** `has_every_word` over the group's label, the cells and the note.
  A change highlights the first row that is left.
- **Status**, after the title: `12 entries`, `1 entry`,
  `filter: tea   3 of 12` for a kept filter, and `/tea   3 of 12` while
  searching, with the terminal's cursor after the query. Title and status are
  one space apart. While searching in a narrow row the counts go first, then the
  title.
- **Columns** get `allocate_column_widths` over the rows that are shown, two
  spaces before the first and between columns. The last column is never
  padded. A row whose last cell is empty ends in the gap before it.
- **Groups** come in the order their first row has, with a blank row between
  two. Rows without a group are one group. A heading cannot be
  highlighted. When the highlighted row is the first of its group, the heading
  is shown with it.
- A refused row can be highlighted, like any other. Its reason takes the place
  of the hint, in `Warning`, until the next key.
- `Natural` gives the same rows at full width, every cell with the app's text
  byte for byte: a family stays a family, and a tab stays a tab. An app that
  turns them into text without color has its piped output. A listing without rows
  is the words for that and nothing else.

## Rows of different heights

```rust
// pick::list
/// One item: rows of text that belong together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockItem {
    /// Already wrapped by the app, with `wrap_line` for one. Rows wider than
    /// the list are cut.
    pub lines: Vec<Line<'static>>,
    /// A heading or a separator cannot be highlighted.
    pub is_selectable: bool,
}

/// Items of any height, one of them highlighted.
#[derive(Debug, Clone, Default)]
pub struct BlockListState { /* private */ }

pub enum BlockListOutcome {
    Ignored,
    Consumed,
    /// `Open` on an item.
    Chosen(usize),
}

impl BlockListState {
    pub fn new(items: Vec<BlockItem>) -> Self;
    /// Other items. The highlight keeps its position as far as they reach.
    pub fn replace_items(&mut self, items: Vec<BlockItem>);
    /// Every row of every item, for a scrollbar.
    pub fn num_rows(&self) -> usize;
    /// The first row shown at the last draw.
    pub fn first_row(&self) -> usize;
}
```

The highlighted item has the selection band under all its rows, across the
whole width, and each span keeps its own color. An item taller than the list
shows its start, and moving on scrolls through the rest of it before the next
item is highlighted. An app that wants a scrollbar splits off a column and
gives ratatui's `Scrollbar` the two numbers.

Items that cannot be highlighted are shown with the item below them, and the
last ones with the item above. A jump shows the start of an item, and `End` the
end of the last one.

`highlighted_row`, `highlight_row` and `Chosen` count items here, not rows.

## The inline filter

```rust
// pick::filter
/// A filter field for a list the app draws itself.
#[derive(Clone, Default)]
pub struct FilterState { /* private */ }

#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterOutcome {
    /// Not typing, or a chord for the app.
    Ignored,
    Consumed,
    /// The query changed.
    Edited,
    /// A key that moves in the list while the query stays open.
    Moved(Motion),
    /// Enter: the query stays, typing ends.
    Kept,
    /// Esc, Ctrl+C, or Backspace in an empty field: no query, typing ends.
    Dropped,
}

impl FilterState {
    pub fn new() -> Self;
    /// Begin typing, with the query as it is.
    pub fn start(&mut self);
    /// No query, not typing.
    pub fn clear(&mut self);
    pub fn is_typing(&self) -> bool;
    pub fn query(&self) -> &str;
    pub fn handle_key(&mut self, key: &KeyEvent) -> FilterOutcome;
    pub fn handle_paste(&mut self, text: &str) -> FilterOutcome;
    /// `prefix` and the query on one row.
    pub fn to_line(&self, prefix: &str, width: u16, theme: &Theme) -> Line<'static>;
    pub fn cursor_position(&self, prefix: &str, area: Rect) -> Option<Position>;
}
```

It reads keys only while typing. Home and End move in the list, because the
list is what is being looked at. A Ctrl chord that neither edits nor moves is
`Ignored`, so the app's own chords keep working while someone types. Matching
is the app's, with `has_every_word` or its own rule.

## Quick-pick and checklist

```rust
// pick::quick
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickPickRow<V> {
    pub value: V,
    pub label: String,
    /// Why it cannot be chosen now. The row stays visible.
    pub refusal: Option<String>,
}

/// A short numbered list where a digit chooses at once.
#[derive(Debug, Clone)]
pub struct QuickPickState<V> { /* private */ }

pub enum QuickPickOutcome<V> {
    Ignored,
    Consumed,
    /// A digit, or Enter.
    Chosen { row: usize, value: V },
    /// `Back`, Esc or Ctrl+C.
    Cancelled,
}

impl<V: Clone> QuickPickState<V> {
    pub fn new(title: impl Into<String>, rows: Vec<QuickPickRow<V>>) -> Self;
}

// pick::checklist
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChecklistRow<V> {
    pub value: V,
    pub label: String,
    pub is_checked: bool,
}

#[derive(Clone)]
pub struct ChecklistState<V> { /* private */ }

pub enum ChecklistOutcome<V> {
    Ignored,
    Consumed,
    /// Words typed into the field for new rows. The app turns each into a row
    /// and calls `add_row`.
    Added(Vec<String>),
    /// Enter: the checked values, in order.
    Confirmed(Vec<V>),
    /// Esc, `q` or Ctrl+C.
    Cancelled,
}

impl<V: Clone + PartialEq> ChecklistState<V> {
    pub fn new(title: impl Into<String>, rows: Vec<ChecklistRow<V>>) -> Self;
    /// Lets `a` open a field for new rows, after this prompt.
    pub fn with_adding(self, prompt: impl Into<String>) -> Self;
    /// Adds a checked row at the end. `false` when its value is there
    /// already, which is then checked.
    pub fn add_row(&mut self, row: ChecklistRow<V>) -> bool;
    pub fn rows(&self) -> &[ChecklistRow<V>];
}
```

- A quick-pick row with a refusal can be highlighted, shows its reason in
  `Muted` after the label, and answers a digit or Enter with `Consumed` and the
  reason in place of the hint.
- With more than nine rows, a digit still chooses rows 1 to 9 at once.
- The checklist draws `[x]` and `[ ]`. Space toggles the highlighted row and
  does not choose. Typed words are split at commas, semicolons and whitespace.
- `a`, `q` and `u` are read in both cases. With `with_adding` the `a` of the
  one-handed table opens the field.

## The fuzzy picker

```rust
// pick::fuzzy, behind `fuzzy`
/// One thing to find. `T` is the app's and comes back untouched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FuzzyItem<T> {
    pub data: T,
    /// Shown and searched.
    pub text: String,
    /// The heading it is listed under. Groups keep the order of their first
    /// item.
    pub group: Option<String>,
    pub paint: Option<Paint>,
}

/// Where a query was found in a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FuzzyMatch {
    /// Higher is better. Comparable within one query only.
    pub score: u32,
    /// Byte ranges of the text to highlight, in order, on cluster boundaries.
    pub ranges: Vec<Range<usize>>,
}

/// Scores texts against a query. Keeps its scratch memory between calls, which
/// `Debug` leaves out.
#[derive(Clone)]
pub struct FuzzyMatcher { /* private */ }
impl Default for FuzzyMatcher;
impl FuzzyMatcher {
    pub fn new() -> Self;
    /// `None` when a word of `query` is not in `text`. An empty query matches
    /// everything with a score of 0.
    pub fn find(&mut self, text: &str, query: &str) -> Option<FuzzyMatch>;
}

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FuzzyWords {
    /// Before the query. Default: ` › `.
    pub prompt: String,
    /// Between the matches and all items. Default: `of`.
    pub of: String,
    /// Shown when there are no items. Default: `nothing here`.
    pub no_items: String,
    /// Shown when no item matches. Default: `nothing matches`.
    pub no_match: String,
}
impl Default for FuzzyWords;
impl FuzzyWords {
    pub fn with_prompt(self, prompt: impl Into<String>) -> Self;
    pub fn with_of(self, of: impl Into<String>) -> Self;
    pub fn with_no_items(self, no_items: impl Into<String>) -> Self;
    pub fn with_no_match(self, no_match: impl Into<String>) -> Self;
}

#[derive(Clone)]
pub struct FuzzyState<T> { /* private */ }

pub enum FuzzyOutcome {
    Ignored,
    Consumed,
    /// Enter on this item.
    Chosen(usize),
    /// Esc or Ctrl+C.
    Cancelled,
}

impl<T> FuzzyState<T> {
    pub fn new(title: impl Into<String>, items: Vec<FuzzyItem<T>>) -> Self;
    pub fn with_query(self, query: impl Into<String>) -> Self;
    pub fn with_words(self, words: FuzzyWords) -> Self;
    /// Other items for a new search: the query is cleared.
    pub fn replace_items(&mut self, items: Vec<FuzzyItem<T>>);
    /// The same search over fresh items: the query stays, and so does the
    /// highlight when an item with the same text and group is still there.
    pub fn reload_items(&mut self, items: Vec<FuzzyItem<T>>);
    pub fn items(&self) -> &[FuzzyItem<T>];
    pub fn highlighted_item(&self) -> Option<&FuzzyItem<T>>;
    pub fn query(&self) -> &str;
    pub fn num_matches(&self) -> usize;
}
```

- **Matching.** Each word of the query must appear as one run, in any order.
  Case counts once the query has a capital, and accents once it has one. `-`,
  `_` and `.` are dropped from text and query first, so `roadmapspec` finds
  `roadmap-spec.md`. A word of separators alone is dropped.
- **Positions.** The crate finds the words itself, in one character per grapheme
  cluster with the byte offset of each beside it, and maps the answer back
  through the offsets. nucleo only scores each run it found. Its own search is
  not used: version 0.3.1 misses a run at the end of a text outside ASCII and a
  word that starts with two digits, and in a text outside ASCII it takes the
  first run, not the best. Its conversion counts bytes instead of clusters for
  some decomposed text. The ranges leave out the separators between them. A word
  of more than 1,024 clusters is not found, because a score is 16 bits wide.
- **Order**: group, then score from high to low, then the order of the items.
  An empty query keeps the order of the items.
- The screen is the title with `{matched} of {total}`, the query, a rule, then
  headings with their counts and the items. Matched text is `Accent` and bold.
  A heading cannot be highlighted, and stays visible above the first item.
  Without items the screen says `nothing here`, muted, and without matches
  `nothing matches`, as a warning. A low window keeps an item longest, then the
  field, the title, the hint and the rule.
- Moving does not wrap. A query change highlights the best match.
- Matching runs inside `handle_key`, only when the query or items change. A
  list too long for that belongs in a task, with `FuzzyMatcher` in it.

## The tree

A tree of files from a flat list of paths. The app reads the disk, or the
walker does, and the tree never does.

```rust
// tree, behind `tree`
/// One path, as the app or the walker found it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeEntry {
    /// Absolute.
    pub path: PathBuf,
    pub is_directory: bool,
    /// Whether a part of the path below its root starts with a dot.
    pub is_hidden: bool,
    /// Instead of the style of its [`FileKind`], for kinds only the app
    /// knows.
    pub paint: Option<Paint>,
}
impl TreeEntry {
    /// Not hidden, in the style of its kind.
    pub fn new(path: PathBuf, is_directory: bool) -> Self;
}

/// What a file name says a file is.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FileKind { Directory, Program, Document, Data, Media, Archive, Other }

/// The kind for a name. No disk is read.
pub fn file_kind(path: &Path, is_directory: bool) -> FileKind;
/// Whether a part of `path` below `root` starts with a dot.
pub fn is_hidden_below(path: &Path, root: &Path) -> bool;
/// The directory above `root`, unless that is above `ceiling`.
pub fn parent_within(root: &Path, ceiling: &Path) -> Option<PathBuf>;

#[non_exhaustive]
#[derive(Debug, Clone)]
pub struct TreeSettings {
    pub keys: MotionTable<TreeMotion>,
    /// The highest directory the tree may show. With one, a `../` row leads
    /// up until it is reached. Default: none, no `../` row.
    pub ceiling: Option<PathBuf>,
    /// Whether hidden entries show. Default: no.
    pub is_showing_hidden: bool,
}
/// The keys of the table below, no ceiling, hidden entries left out.
impl Default for TreeSettings;
impl TreeSettings {
    pub fn with_keys(self, keys: MotionTable<TreeMotion>) -> Self;
    pub fn with_ceiling(self, ceiling: impl Into<PathBuf>) -> Self;
    pub const fn with_showing_hidden(self, is_showing_hidden: bool) -> Self;
}

#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TreeMotion {
    Up(u16), Down(u16), PageUp, PageDown, Start, End,
    /// Close a directory, or go to its parent.
    Collapse,
    /// Open a directory, or go to its first child.
    Expand,
    Toggle,
    FirstSibling, LastSibling,
    /// Take the row.
    Open,
}

#[derive(Debug)]
pub struct TreeState { /* private */ }

#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeOutcome {
    Ignored,
    Consumed,
    /// `Open` on a file.
    Chosen(PathBuf),
    /// `Open` on `../`. The app calls `set_root` with this directory.
    ParentChosen(PathBuf),
}

impl TreeState {
    /// Highlights the first entry, not the `../` row.
    pub fn new(root: PathBuf, entries: Vec<TreeEntry>, settings: TreeSettings) -> Self;
    pub fn root(&self) -> &Path;
    /// Show the tree from another directory. The old root is highlighted when
    /// it is below the new one, as soon as there is an entry for it. A move
    /// before that cancels it.
    pub fn set_root(&mut self, root: PathBuf);
    /// Fresh entries. Open directories and the highlight stay when they are
    /// still there. Otherwise the highlight goes to the next row that is still
    /// there, else to the one before.
    pub fn replace_entries(&mut self, entries: Vec<TreeEntry>);
    pub fn set_showing_hidden(&mut self, is_showing_hidden: bool);
    /// Open every directory above `path` and highlight it. `false` when it is
    /// not in the tree.
    pub fn reveal(&mut self, path: &Path) -> bool;
    pub fn collapse_all(&mut self);
    /// `None` on the `../` row.
    pub fn highlighted_path(&self) -> Option<&Path>;
    pub fn highlight_path(&mut self, path: &Path) -> bool;

    pub fn handle_key(&mut self, key: &KeyEvent) -> TreeOutcome;
    pub fn apply(&mut self, motion: TreeMotion) -> TreeOutcome;
    pub fn scroll_by(&mut self, rows: i32) -> i32;
    pub fn scroll_to_start(&mut self);
    pub fn scroll_to_end(&mut self);
    pub fn page_rows(&self) -> u16;
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a;
}
```

| Motion | Keys |
| --- | --- |
| `Up(1)`, `Down(1)` | Up, k; Down, j |
| `Collapse`, `Expand` | Left, h; Right, l |
| `FirstSibling`, `LastSibling` | H; L |
| `Toggle` | Space |
| `PageUp`, `PageDown`, `Start`, `End` | the keys of that name, Home, End |
| `Open` | Enter: takes a file, toggles a directory |

- **Building.** Directories no entry names are added when something is below
  them. Directories come first, then names without regard to case. Entries
  outside the root and repeated paths are left out. Directory labels end in a
  slash.
- **Moving works before the first draw.** The widget's own movement reads the
  rows of its last draw, so it does nothing until then. The toolkit computes
  the visible rows from the open directories itself and only sets the
  selection.
- A move never leaves the tree without a highlighted row, unless it is empty.
- Closed nodes show `▸`, open ones `▾`, which the crate sets itself: the
  widget's defaults are characters terminals draw at two widths. An empty
  directory has neither. An empty tree draws nothing. A name that is too long
  ends in `…`.
- **Colors by kind.** A directory is `Accent`, a program `Value`, data and media
  `Info`, archives and other files `Muted`, and a document has the terminal's
  own. A hidden entry is `Faint`, and an entry's `paint` wins.
- Styled rows are kept until the entries, the open directories, the theme or the
  width change.
- It has no `to_lines` and so no `record_size`: it is drawn by the widget it wraps, and
  no app prints one. Drawing again and resizing follow the table in
  [Drawing](#drawing): the open directories and the highlighted path stay.
- Toggling hidden files and re-reading the disk are the app's keys.

### The walker

```rust
// tree::walk, behind `tree-walk`
#[non_exhaustive]
#[derive(Debug, Clone, Default)]
pub struct WalkSettings {
    /// Default: no.
    pub should_include_hidden: bool,
    /// Directory names neither listed nor entered, `target` for one.
    pub skipped_directories: Vec<String>,
    /// Default: no limit. 1 is what is directly in a root.
    pub max_depth: Option<usize>,
}
impl WalkSettings {
    pub const fn with_hidden(self, should_include_hidden: bool) -> Self;
    pub fn with_skipped_directories(self, skipped_directories: Vec<String>) -> Self;
    pub const fn with_max_depth(self, max_depth: usize) -> Self;
}

/// What a walk found, and what it could not read.
#[derive(Debug, Default)]
pub struct WalkReport {
    /// For each root in turn, in the order of the names.
    pub entries: Vec<TreeEntry>,
    /// One `WalkFailed` per path that could not be read.
    pub errors: Vec<WidgetsError>,
}

/// Everything below `roots`. The roots themselves are not listed, a root that
/// does not exist is skipped, and links below them are listed and not followed.
/// A root may be a link.
pub fn walk(roots: &[PathBuf], settings: &WalkSettings) -> WalkReport;
```

One directory without permission does not hide the rest of the tree: it is listed
and is in `errors`. The walk blocks, so an app with a large tree runs it in a task.

## Slices of M11

| Slice | Needs | Adds |
| --- | --- | --- |
| `m11-pick` | `m10-widget-lab`, `m4-style-corrections` | `menu`, `clap_menu`, `select`, `listing`, `list`, `filter`, `quick`, `checklist`, the `clap` feature here and in the umbrella |
| `m11-fuzzy-tree` | `m11-pick` | `fuzzy`, `tree`, `tree::walk`, their features here and in the umbrella |

Both run layers 1 and 2. They read no key that `m10-keys` did not prove, draw no
glyph that `m4-style` did not measure, and their clicks go through the areas
that `m10-widget-lab` proved. They are in the completing run of `m12-form`.

---

# Input

Milestone M12. `m12-fields` adds the parts that ask one thing. `m12-form` adds
the engine that asks several.

## Text field

```rust
// input::text
/// A labelled line of text with an error below it.
#[derive(Clone)]
pub struct TextFieldState { /* private */ }

#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextFieldOutcome {
    Ignored,
    Consumed,
    /// The text changed. Any error was cleared.
    Edited,
    /// Enter, and the validator, if any, found nothing wrong.
    Submitted,
    /// Esc, Ctrl+C or Ctrl+D.
    Cancelled,
}

impl TextFieldState {
    pub fn new(label: impl Into<String>) -> Self;
    pub fn with_text(self, text: impl Into<String>) -> Self;
    /// Below the label, muted.
    pub fn with_help(self, help: impl Into<String>) -> Self;
    /// Shown while the field is empty. Never part of the text.
    pub fn with_placeholder(self, placeholder: impl Into<String>) -> Self;
    /// Shows this character for each one typed.
    pub fn with_mask(self, mask: char) -> Self;
    pub fn with_line_settings(self, settings: LineSettings) -> Self;
    /// Asked on Enter. An `Err` is shown, and the field stays.
    pub fn with_validator(self, validator: fn(&str) -> Result<(), String>) -> Self;

    pub fn text(&self) -> &str;
    pub fn into_text(self) -> String;
    /// For a check that needs the app: the field shows it until the next edit.
    pub fn set_error(&mut self, error: impl Into<String>);
    pub fn error(&self) -> Option<&str>;
    pub fn handle_key(&mut self, key: &KeyEvent) -> TextFieldOutcome;
    pub fn handle_paste(&mut self, text: &str) -> TextFieldOutcome;
    pub fn cursor_position(&self, area: Rect) -> Option<Position>;
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget<'a>(&'a self, theme: &'a Theme) -> impl Widget + 'a;
}
```

- `Submitted` closes nothing. The app checks the text, and either takes it or
  calls `set_error`, so a dialog closes on success only.
- A text wider than the field scrolls by cells and keeps the cursor in view.
  In an area with too few rows the label and the help give way before the field.
- A masked field draws only mask characters. No field, masked or not, writes
  its text in `Debug`. A field does not wipe its memory, and the docs say so.

## Compose

```rust
// input::compose
/// A short message of several lines.
#[derive(Clone, Default)]
pub struct ComposeState { /* private */ }

#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComposeOutcome {
    Ignored,
    /// The cursor moved, or could not move further.
    Consumed,
    /// The text changed.
    Edited,
    /// Enter. The message stays until the app takes it.
    Submitted,
    /// Esc, Ctrl+C or Ctrl+D.
    Cancelled,
}

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposeSettings {
    /// Rows it grows to before it scrolls. Default: 12.
    pub max_rows: u16,
}
impl Default for ComposeSettings;
impl ComposeSettings {
    pub const fn with_max_rows(self, max_rows: u16) -> Self;
}

impl ComposeState {
    pub fn new() -> Self;
    pub fn from_text(text: impl Into<String>) -> Self;
    pub fn with_settings(self, settings: ComposeSettings) -> Self;
    pub fn text(&self) -> &str;
    pub fn into_text(self) -> String;
    /// Replace the text and put the cursor at its end.
    pub fn set_text(&mut self, text: impl Into<String>);
    /// The cursor as a byte offset on a grapheme boundary.
    pub fn cursor(&self) -> usize;

    pub fn handle_key(&mut self, key: &KeyEvent) -> ComposeOutcome;
    pub fn handle_paste(&mut self, text: &str) -> ComposeOutcome;
    /// Moves the cursor by drawn rows, and returns how many it moved.
    pub fn scroll_by(&mut self, rows: i32) -> i32;
    pub fn scroll_to_start(&mut self);
    pub fn scroll_to_end(&mut self);
    pub fn page_rows(&self) -> u16;

    /// Rows to give it at this width, 1 to `max_rows`.
    pub fn wanted_rows(&self, width: u16) -> u16;
    /// Also records the width that Up and Down move in.
    pub fn record_size(&mut self, size: Size);
    pub fn cursor_position(&self, area: Rect) -> Option<Position>;
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a;
}
```

- **Enter submits. Alt+Enter and Ctrl+J add a line.** Without the kitty flags
  iTerm2 sends a plain Enter for Alt+Enter by default, and Ctrl+J can be told
  from Enter everywhere, so there is always a key for a new line.
- Up and Down move by drawn rows and keep the column. The other editing keys
  are the line editor's. A step by a character or a word goes on in the next or
  the previous line at the edge of one.
- A paste keeps its line breaks, made into `\n`, and drops other control
  characters but tabs.
- Rows are those of `wrap_line_to_rows` at one cell less than the width, so a
  cursor after a full row has a cell to stand in. `column_of` places the
  cursor, and `source_at` finds the character above or below it. The message
  itself is never rewritten.

## Confirm and choice

```rust
// input::confirm
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmButton<A> {
    pub label: String,
    pub answer: A,
    /// Answers at once, in either case.
    pub key: Option<char>,
}
impl<A> ConfirmButton<A> {
    pub fn new(label: impl Into<String>, answer: A) -> Self;
    pub fn with_key(self, key: char) -> Self;
}

/// A question with its answers side by side.
#[derive(Debug, Clone)]
pub struct ConfirmState<A> { /* private */ }

#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfirmOutcome<A> {
    Ignored,
    Consumed,
    Answered(A),
    /// Esc or Ctrl+C. Not the same as answering no.
    Cancelled,
}

impl ConfirmState<bool> {
    /// `Yes` on `y` and `No` on `n`. The safe answer has the focus: `No` when
    /// `is_destructive`, otherwise `Yes`.
    pub fn yes_no(question: impl Into<String>, is_destructive: bool) -> Self;
}

impl<A: Clone> ConfirmState<A> {
    /// The first button has the focus.
    pub fn new(question: impl Into<String>, first_button: ConfirmButton<A>) -> Self;
    pub fn with_button(self, button: ConfirmButton<A>) -> Self;
    pub fn with_focus(self, button: usize) -> Self;
    /// Lines under the question.
    pub fn with_body(self, body: Vec<Line<'static>>) -> Self;
    /// What the answer applies to, on a line of its own, cut in the middle.
    pub fn with_target(self, target: impl Into<String>) -> Self;
    pub fn focused_button(&self) -> usize;
    /// The answer of the focused button, for a click that answers.
    pub fn focused_answer(&self) -> &A;
    /// `false` when there is no such button.
    pub fn focus_button(&mut self, button: usize) -> bool;
    pub fn handle_key(&mut self, key: &KeyEvent) -> ConfirmOutcome<A>;
    pub fn wanted_size(&self, available: Size) -> Size;
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a;
}

// input::choice
/// A body that scrolls above a list of choices.
#[derive(Debug, Clone)]
pub struct ChoiceState<A> { /* private */ }

#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChoiceOutcome<A> {
    Ignored,
    Consumed,
    /// Enter on a choice.
    Answered(A),
    /// Esc or Ctrl+C.
    Cancelled,
}

impl<A: Clone> ChoiceState<A> {
    pub fn new(title: impl Into<String>, choices: Vec<(String, A)>) -> Self;
    pub fn default_settings() -> ListSettings;
    pub fn with_settings(self, settings: ListSettings) -> Self;
    /// Another body, shown from its start.
    pub fn replace_body(&mut self, body: Vec<Line<'static>>);
    /// Other choices, for a dialog that moves on while it is open. The first
    /// one is highlighted.
    pub fn replace_choices(&mut self, choices: Vec<(String, A)>);
    /// `None` when there is no choice.
    pub fn highlighted_choice(&self) -> Option<usize>;
    /// `false` when there is no such choice.
    pub fn highlight_choice(&mut self, choice: usize) -> bool;

    pub fn handle_key(&mut self, key: &KeyEvent) -> ChoiceOutcome<A>;
    /// Moves between the choices, or takes one.
    pub fn apply(&mut self, motion: Motion) -> ChoiceOutcome<A>;
    /// Scrolls the body. The highlighted choice stays.
    pub fn scroll_by(&mut self, rows: i32) -> i32;
    pub fn scroll_to_start(&mut self);
    pub fn scroll_to_end(&mut self);
    /// Rows of the body at the last draw.
    pub fn page_rows(&self) -> u16;

    pub fn wanted_size(&self, available: Size) -> Size;
    pub fn record_size(&mut self, size: Size);
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a;
}
```

- **Confirm keys**, in this order: a button's own key, then Left, `h`,
  BackTab and Right, `l`, Tab, then Enter. The focused button is in brackets
  and in `Selected`.
- **The arrows match the buttons as drawn.** Right always goes to the next
  button to the right and Left to the next one to the left, whatever order the
  answers have in the app. Past the last one the focus wraps. Buttons that do
  not fit beside each other go on in further rows.
- The target is text taken when the dialog opens, so an answer cannot apply to
  something that was selected later.
- **Choice keys**: Up, Down, Left, Right, Tab and BackTab move between choices
  and wrap. Page Up and Page Down move the body by five rows. The other keys
  are those of its table.
- Neither dialog knows of any work. Closing one cancels nothing.

## Questions

```rust
// input::question
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestionChoice {
    pub value: String,
    /// What the value means. Shown first, with the value in parentheses.
    pub hint: Option<String>,
}

/// Something a program needs to know, however it can ask.
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq)]
pub struct Question {
    /// What is missing, in a sentence: `volume`.
    pub subject: String,
    /// What to show when asking: `How much?`
    pub label: String,
    pub help: Option<String>,
    /// The flag that answers it without asking.
    pub flag: Option<String>,
    pub choices: Vec<QuestionChoice>,
    pub default: Option<String>,
    pub is_skippable: bool,
}

#[non_exhaustive]
#[derive(Clone, PartialEq, Eq)]
pub enum QuestionAnswer {
    Value(String),
    /// Ask for text next, since no row holds the answer.
    TextWanted,
    Skipped,
    Cleared,
}

/// What typed text means as an answer.
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq)]
pub enum QuestionReply {
    Accepted(String),
    /// Nothing was typed, and there is no default.
    Blank,
    /// Not one of the choices.
    Unknown,
}

impl Question {
    /// No help, no flag, no choices and no default, and it must be answered.
    pub fn new(subject: impl Into<String>, label: impl Into<String>) -> Self;
    pub fn with_help(self, help: impl Into<String>) -> Self;
    pub fn with_flag(self, flag: impl Into<String>) -> Self;
    pub fn with_choices(self, choices: Vec<QuestionChoice>) -> Self;
    pub fn with_default(self, default: impl Into<String>) -> Self;
    pub const fn with_skipping(self, is_skippable: bool) -> Self;

    /// The numbered prompt for it, the default highlighted.
    pub fn to_select(&self, words: &QuestionWords) -> Select<QuestionAnswer>;
    /// The row of `to_select` to highlight first.
    pub fn default_row(&self) -> usize;
    /// The text field for it.
    pub fn to_text_field(&self) -> TextFieldState;
    /// Reads a typed line: a choice's value or number, any text when there
    /// are no choices, the default when it is blank.
    pub fn read_reply(&self, typed: &str) -> QuestionReply;
    /// Label, help and numbered choices, for a prompt read line by line.
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
    /// For a program that cannot ask. With a flag: `no volume: pass --volume
    /// (stdin is not a terminal, so I cannot ask)`.
    pub fn no_terminal_message(&self) -> String;
}

/// The rows [`Question::to_select`] adds around the choices.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestionWords {
    /// Default: `Skip`.
    pub skip: String,
    /// Default: `Keep current value`.
    pub keep: String,
    /// Default: `Enter text`.
    pub enter_text: String,
    /// Default: `Clear value`.
    pub clear: String,
}
impl Default for QuestionWords;
impl QuestionWords {
    pub fn with_skip(self, skip: impl Into<String>) -> Self;
    pub fn with_keep(self, keep: impl Into<String>) -> Self;
    pub fn with_enter_text(self, enter_text: impl Into<String>) -> Self;
    pub fn with_clear(self, clear: impl Into<String>) -> Self;
}
```

`to_select` lists: skip (skippable, no default), keep the current value (a
default that is not a choice), the choices, enter text (no choices), clear
(skippable with a default). The text field shows the default as its
placeholder. A reply that is one choice's value and also another's number means
the value. Reading a stream and deciding whether there is a terminal are the
app's.

## Dials

A dial is a row of wheels, each showing the values around the one it stands
on. It is quick for amounts and times, where typing is slower than turning.

```rust
// input::dial
/// One wheel: labels in order and the one it stands on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wheel { /* private */ }

impl Wheel {
    /// Stands on the first label, wraps, and leaps by 1.
    pub fn new(labels: Vec<String>) -> Self;
    /// Steps of one leap, at least 1.
    pub fn with_leap(self, leap: usize) -> Self;
    /// Stops at both ends instead of wrapping.
    pub fn with_ends(self) -> Self;
    /// Cells after this wheel. Default: 2.
    pub fn with_gap(self, gap: u16) -> Self;
    pub fn position(&self) -> usize;
    pub fn label(&self) -> &str;
    /// The label this many steps away, as it is drawn: `None` past an end,
    /// and never the same label twice on one wheel.
    pub fn label_at(&self, offset: i32) -> Option<&str>;
    /// Whether the wheel moved.
    pub fn turn(&mut self, steps: i32) -> bool;
    pub fn stand_on(&mut self, position: usize) -> bool;
    pub fn stand_on_label(&mut self, label: &str) -> bool;
}

/// A place to jump to with `n`: a position for every wheel, and its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialLandmark { pub label: String, pub positions: Vec<usize> }

#[derive(Debug, Clone)]
pub struct DialState { /* private */ }

#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialOutcome {
    Ignored,
    Consumed,
    /// This wheel turned. The app may now settle the others.
    Turned { column: usize },
    /// Every wheel went to the landmark.
    Jumped,
    /// Tab or BackTab on a dial with two forms. The app builds the other one.
    Switched,
    /// Enter.
    Submitted,
    /// Esc, Ctrl+C or Ctrl+D.
    Cancelled,
}

impl DialState {
    pub fn new(label: impl Into<String>, wheels: Vec<Wheel>) -> Self;
    /// The column that has the focus first. Default: 0.
    pub fn with_column(self, column: usize) -> Self;
    pub fn with_landmark(self, landmark: DialLandmark) -> Self;
    /// A word after the last wheel.
    pub fn with_trailing(self, word: impl Into<String>) -> Self;
    /// Lets Tab switch forms.
    pub fn with_switch(self) -> Self;
    /// Rows under the wheels, muted.
    pub fn with_hints(self, hints: Vec<String>) -> Self;
    pub fn wheels(&self) -> &[Wheel];
    pub fn wheels_mut(&mut self) -> &mut [Wheel];
    /// Another wheel in the same place, for a column whose values depend on
    /// another column. Stands where the new wheel stands.
    pub fn replace_wheel(&mut self, column: usize, wheel: Wheel) -> Option<Wheel>;
    pub fn column(&self) -> usize;
    pub fn handle_key(&mut self, key: &KeyEvent) -> DialOutcome;
    /// The label, the five rows of the wheels, the rule and the hints.
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget<'a>(&'a self, theme: &'a Theme) -> impl Widget + 'a;
}
```

| Key | Does |
| --- | --- |
| Down, j, s; Up, k, w | One step |
| The same with Shift, or as capitals; Page Down, Page Up | One leap |
| Left, h, a; Right, l, d | Another column. `Ignored` at the first and last, so a form can go back. |
| `n` | To the landmark, if there is one |

- **Settling is the app's.** `Turned` names the column, and the app turns or
  replaces the other wheels before the next draw: a month changes how many
  days there are.
- Five rows show: the value and two at each side. In a smaller area the label
  gives way first, then the rows above the values. The value is in `Value` and
  bold, neighbors in `Muted` and `Faint`. A `─` rule under the column marks
  the focus without color. Labels are right-aligned to the widest of a wheel.
- A dial turns at once. There is no animation, and the crate has no loop that
  draws one.

```rust
// input::amount_dial
/// One position of an amount dial: its text, and the amount it stands for in
/// a measure all units share.
#[derive(Debug, Clone, PartialEq)]
pub struct AmountNotch { pub label: String, pub amount: f64 }

#[derive(Debug, Clone, PartialEq)]
pub struct AmountUnit {
    pub name: String,
    /// From low to high. Leave out what cannot be chosen, zero for one.
    pub notches: Vec<AmountNotch>,
    pub leap: usize,
}

/// One wheel of amounts, and Tab to change the unit.
#[derive(Debug, Clone)]
pub struct AmountDialState { /* private */ }

#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AmountDialOutcome {
    Ignored,
    Consumed,
    /// The amount or the unit is another one.
    Changed,
    /// Enter.
    Submitted,
    /// Esc, Ctrl+C or Ctrl+D.
    Cancelled,
}

impl AmountDialState {
    /// Starts in `units[unit]`, on the notch nearest to `amount`.
    pub fn new(label: impl Into<String>, units: Vec<AmountUnit>, unit: usize, amount: f64) -> Self;
    /// The amount in the shared measure.
    pub fn amount(&self) -> f64;
    /// Positions of the unit and the notch, for an app that stores what the
    /// person saw.
    pub fn unit(&self) -> usize;
    pub fn notch(&self) -> usize;
    pub fn handle_key(&mut self, key: &KeyEvent) -> AmountDialOutcome;
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget<'a>(&'a self, theme: &'a Theme) -> impl Widget + 'a;
}
```

Changing the unit keeps the amount itself and moves the wheel to the nearest
notch. Only turning the wheel replaces the amount, so going to another unit
and back never drifts. The crate names no unit. A dial without notches shows
its label and answers `Consumed` to Enter.

```rust
// input::time_dial, behind `jiff`
/// How the dial asks: how long ago, or at what time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TimeDialMode { Ago, Clock }

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeDialSettings {
    /// Default: `Ago`.
    pub mode: TimeDialMode,
    /// The earliest time that can be chosen. Default: none.
    pub not_before: Option<Timestamp>,
    /// Whether the clock has 12 hours. Default: yes.
    pub is_twelve_hour: bool,
    /// The most hours `Ago` goes back. Default: 23.
    pub max_hours_ago: u8,
    pub words: TimeDialWords,
}
impl Default for TimeDialSettings;
impl TimeDialSettings {
    pub const fn with_mode(self, mode: TimeDialMode) -> Self;
    pub const fn with_not_before(self, not_before: Timestamp) -> Self;
    pub const fn with_twelve_hours(self, is_twelve_hour: bool) -> Self;
    pub const fn with_max_hours_ago(self, max_hours_ago: u8) -> Self;
    pub fn with_words(self, words: TimeDialWords) -> Self;
}

/// The words of a time dial. Defaults: `now`, `ago`, `h`, `m`, `am`, `pm`.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeDialWords {
    pub now: String,
    pub ago: String,
    pub hours: String,
    pub minutes: String,
    pub morning: String,
    pub afternoon: String,
}
impl Default for TimeDialWords;
impl TimeDialWords {
    pub fn with_now(self, now: impl Into<String>) -> Self;
    pub fn with_ago(self, ago: impl Into<String>) -> Self;
    pub fn with_hours(self, hours: impl Into<String>) -> Self;
    pub fn with_minutes(self, minutes: impl Into<String>) -> Self;
    pub fn with_morning(self, morning: impl Into<String>) -> Self;
    pub fn with_afternoon(self, afternoon: impl Into<String>) -> Self;
}

#[derive(Debug, Clone)]
pub struct TimeDialState { /* private */ }

#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeDialOutcome {
    Ignored,
    Consumed,
    /// Another time, or the other way of asking.
    Changed,
    /// Enter.
    Submitted,
    /// Esc, Ctrl+C or Ctrl+D.
    Cancelled,
}

impl TimeDialState {
    /// Stands on `now`.
    pub fn new(label: impl Into<String>, now: ZonedDateTime, settings: TimeDialSettings) -> Self;
    /// Stands on an earlier time.
    pub fn with_time(self, time: Timestamp) -> Self;
    /// The app's clock. While the dial stands on now, the chosen time follows.
    pub fn set_now(&mut self, now: ZonedDateTime);
    /// Never later than the last `now`, never before `not_before`.
    pub fn time(&self) -> ZonedDateTime;
    /// Whether it stands on now and moves with it.
    pub fn is_now(&self) -> bool;
    pub fn handle_key(&mut self, key: &KeyEvent) -> TimeDialOutcome;
    pub fn to_lines(&self, width: WidthLimit, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget<'a>(&'a self, theme: &'a Theme) -> impl Widget + 'a;
}
```

- The time zone is that of `now`. A clock time is the latest one that is not
  after now, so 11 pm chosen in the morning is yesterday's. With `not_before`
  it is the first one after that moment. A time outside those limits goes to
  the nearer one.
- The dial stands on now when the two times agree to the minute. With a clock of
  12 hours, turning the hours past noon or midnight turns am and pm with them.
- A clock time skipped by a change to summer time becomes the time an hour
  later. One that happens twice is the later of the two that is not after now.
- Minutes leap by 5 in both modes.

## Forms

A form asks one view at a time. The app writes a model: which views there are
given the answers so far, what each view asks with, and what the answers make.

```rust
// input::form
/// What a form asks, in the app's terms.
pub trait FormModel {
    /// Names a view. An enum, or a field with the item it belongs to.
    type View: Clone + Ord;
    /// What a view answers with.
    type Value;
    /// What the app passes through to its views: a clock, a catalog, limits.
    type Context;
    /// What the finished form makes.
    type Output;

    /// The views in order, given the answers so far. Read again after every
    /// answer.
    fn route(&self) -> Vec<Self::View>;
    /// The control that asks for `view`, filled in with what is known.
    fn create_control(
        &self,
        view: &Self::View,
        context: &Self::Context,
    ) -> Box<dyn Control<Self::Context, Self::Value>>;
    /// Takes an answer.
    ///
    /// # Errors
    /// The sentence to show. The view stays.
    fn accept(
        &mut self,
        view: &Self::View,
        value: Self::Value,
        context: &Self::Context,
    ) -> Result<(), String>;
    /// The view after `view`, or `None` when the form is done asking. By
    /// default the next one of the route, and `None` for a view that left it.
    fn view_after(&self, view: &Self::View) -> Option<Self::View> {
        let mut later_views = self.route().into_iter().skip_while(|asked| asked != view);
        later_views.next()?;
        later_views.next()
    }
    /// Called when no view is left.
    ///
    /// # Errors
    /// The sentence to show on the last view.
    fn output(&self, context: &Self::Context) -> Result<Self::Output, String>;
}

/// Something that asks for one value. The toolkit's parts have one each, and
/// an app writes its own.
pub trait Control<C, V> {
    fn handle_key(&mut self, key: &KeyEvent, context: &C) -> ControlOutcome<V>;
    fn handle_paste(&mut self, _text: &str, _context: &C) -> ControlOutcome<V> {
        ControlOutcome::Ignored
    }
    /// Whether the control needs a key the form would take to leave: a letter
    /// while text is typed, Left while a cursor or a column can move.
    fn wants_key(&self, _key: &KeyEvent) -> bool { false }
    /// Takes what the control shows from the context as it is now. Called
    /// when the view shows again, before every key, and by
    /// [`FormState::refresh`]. Keeps an unfinished answer.
    fn refresh(&mut self, _context: &C) {}
    /// Records what a draw in `size` shows. Called by
    /// [`FormState::record_size`] and by the form's widget.
    fn record_size(&mut self, _size: Size) {}
    /// Called after the model took the value, to keep it as the answer the
    /// view goes back to.
    fn answer_accepted(&mut self) {}
    fn next_deadline(&self) -> Option<Instant> { None }
    fn tick(&mut self, _now: Instant, _context: &C) -> ControlOutcome<V> {
        ControlOutcome::Ignored
    }
    fn cursor_position(&self, _area: Rect) -> Option<Position> { None }
    fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
}

#[must_use]
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq)]
pub enum ControlOutcome<V> {
    /// Not used. The form looks at its own keys next.
    Ignored,
    Consumed,
    Submitted(V),
    /// Go to the view before.
    Back,
    /// Go to the view before and show this there: a step that worked in the
    /// background and failed.
    Failed(String),
    /// Leave the form.
    Cancelled,
}

/// A form being filled in.
pub struct FormState<M: FormModel> { /* private */ }

#[must_use]
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq)]
pub enum FormOutcome<O> {
    Ignored,
    Consumed,
    /// Another view shows.
    Moved,
    /// Back on the first view. The answers are kept: the same form can be
    /// shown again.
    Suspended,
    /// The key for leaving to the app's first screen.
    WentHome,
    Cancelled,
    Completed(O),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FormMotion { Back, Home, Cancel }

#[non_exhaustive]
#[derive(Debug, Clone)]
pub struct FormSettings {
    /// Default: Left and BackTab go back, Esc goes home, Ctrl+C and Ctrl+D
    /// cancel. A held key does each of them once.
    pub keys: MotionTable<FormMotion>,
    /// The last row, muted. Default: none.
    pub hint: Option<String>,
}
impl Default for FormSettings;
impl FormSettings {
    pub fn with_keys(self, keys: MotionTable<FormMotion>) -> Self;
    pub fn with_hint(self, hint: impl Into<String>) -> Self;
}

impl<M: FormModel> FormState<M> {
    pub fn new(model: M, context: &M::Context) -> Self;
    pub fn with_settings(self, settings: FormSettings) -> Self;
    pub fn model(&self) -> &M;
    /// `None` when the route is empty: there is nothing to ask.
    pub fn view(&self) -> Option<&M::View>;
    pub fn error(&self) -> Option<&str>;
    /// The output, for a form with nothing to ask.
    pub fn complete(&mut self, context: &M::Context) -> FormOutcome<M::Output>;

    pub fn handle_key(&mut self, key: &KeyEvent, context: &M::Context) -> FormOutcome<M::Output>;
    pub fn handle_paste(&mut self, text: &str, context: &M::Context) -> FormOutcome<M::Output>;
    pub fn next_deadline(&self) -> Option<Instant>;
    pub fn tick(&mut self, now: Instant, context: &M::Context) -> FormOutcome<M::Output>;

    /// Brings the shown view up to date with the app's context: a clock that
    /// moved on, a list that finished loading. Call it before drawing, since
    /// drawing sees no context. It changes no answer, no error and no view.
    pub fn refresh(&mut self, context: &M::Context);
    /// Records what a draw in `size` shows. The widget calls it.
    pub fn record_size(&mut self, size: Size);
    pub fn cursor_position(&self, area: Rect) -> Option<Position>;
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a;
}
```

```rust
// With a frame.
form.refresh(&context);
frame.render_widget(form.to_widget_mut(&theme), area);

// With lines only: `record_size` when the size is known or changes.
form.refresh(&context);
form.record_size(size);
let lines = form.to_lines(size, &theme);
```

How a key travels: the form's table is asked first. When it has a motion for
the key and `wants_key` is false, the form acts. Otherwise the control gets
the key, and a key the control answers `Ignored` to is `Ignored` by the form.

- **Answers are kept.** Each view's control stays in the form with what was
  typed or turned. Going back, or suspending and coming back, shows it as it
  was. When an answer changes the route, views that left it keep their
  controls and are not asked.
- **Going back** follows the views that were shown, not the route, so it
  always returns where one came from.
- **Going on to a view that is on the way there**, as a hub does after each of
  its fields, ends the way at that view. Its control is made again, so it shows
  the answers given since, and Back leaves the hub.
- **A step that answers `Failed`** loses its control, so it starts over when the
  form comes to it again. The first view has none before it, so the reason shows
  there.
- **An error** shows under the control, in `Error`, until the next key or paste
  the form uses.
- **The context** is the app's: it is passed on every call and never kept, and
  no clock is read here. Every handler refreshes the view first. An app whose
  context changes without a key calls `refresh` before it draws, and drawing
  stays a function of the form and the theme.
- The handlers take one argument more than other parts do, for the context.

### Controls

Each control wraps one part. `to_value` turns the part's answer into the
form's, and `part` and `part_mut` reach what the wrapper does not cover.

```rust
// input::form::controls
pub struct TextControl<V> { /* private */ }
impl<V> TextControl<V> {
    pub fn new(field: TextFieldState, to_value: impl Fn(&str) -> V + 'static) -> Self;
    pub const fn part(&self) -> &TextFieldState;
    pub const fn part_mut(&mut self) -> &mut TextFieldState;
}
impl<C, V> Control<C, V> for TextControl<V>;

pub struct ComposeControl<V> { /* private */ }
impl<V> ComposeControl<V> {
    pub fn new(compose: ComposeState, to_value: impl Fn(&str) -> V + 'static) -> Self;
    pub const fn part(&self) -> &ComposeState;
    pub const fn part_mut(&mut self) -> &mut ComposeState;
}
impl<C, V> Control<C, V> for ComposeControl<V>;

pub struct SelectControl<S, V> { /* private */ }
impl<S: Clone, V> SelectControl<S, V> {
    pub fn new(select: SelectState<S>, to_value: impl Fn(&S) -> V + 'static) -> Self;
    pub const fn part(&self) -> &SelectState<S>;
    pub const fn part_mut(&mut self) -> &mut SelectState<S>;
}
impl<C, S: Clone, V> Control<C, V> for SelectControl<S, V>;

pub struct ListingControl<K, V> { /* private */ }
impl<K: Clone + PartialEq, V> ListingControl<K, V> {
    pub fn new(listing: ListingState<K>, to_value: impl Fn(&K) -> V + 'static) -> Self;
    pub const fn part(&self) -> &ListingState<K>;
    pub const fn part_mut(&mut self) -> &mut ListingState<K>;
}
impl<C, K: Clone + PartialEq, V> Control<C, V> for ListingControl<K, V>;

pub struct ConfirmControl<A, V> { /* private */ }
impl<A: Clone, V> ConfirmControl<A, V> {
    pub fn new(confirm: ConfirmState<A>, to_value: impl Fn(&A) -> V + 'static) -> Self;
    pub const fn part(&self) -> &ConfirmState<A>;
    pub const fn part_mut(&mut self) -> &mut ConfirmState<A>;
}
impl<C, A: Clone, V> Control<C, V> for ConfirmControl<A, V>;

pub struct DialControl<V> { /* private */ }
impl<V> DialControl<V> {
    pub fn new(dial: DialState, to_value: impl Fn(&[Wheel]) -> V + 'static) -> Self;
    pub const fn part(&self) -> &DialState;
    pub const fn part_mut(&mut self) -> &mut DialState;
}
impl<C, V> Control<C, V> for DialControl<V>;

pub struct AmountControl<V> { /* private */ }
impl<V> AmountControl<V> {
    pub fn new(
        dial: AmountDialState,
        to_value: impl Fn(&AmountDialState) -> V + 'static,
    ) -> Self;
    pub const fn part(&self) -> &AmountDialState;
    pub const fn part_mut(&mut self) -> &mut AmountDialState;
}
impl<C, V> Control<C, V> for AmountControl<V>;

/// Behind `jiff`. `to_now` reads the app's clock from the context, on every
/// refresh.
pub struct TimeControl<C, V> { /* private */ }
impl<C, V> TimeControl<C, V> {
    pub fn new(
        dial: TimeDialState,
        to_now: impl Fn(&C) -> ZonedDateTime + 'static,
        to_value: impl Fn(&ZonedDateTime) -> V + 'static,
    ) -> Self;
    pub const fn part(&self) -> &TimeDialState;
    pub const fn part_mut(&mut self) -> &mut TimeDialState;
}
impl<C, V> Control<C, V> for TimeControl<C, V>;
```

| The part answers | The control answers |
| --- | --- |
| `Submitted`, `Chosen`, `Answered` | `Submitted`, with `to_value` of the answer |
| `Cancelled`, for a key that is `Back` in the list's table | `Back` |
| `Cancelled`, for any other key | `Cancelled` |
| `Ignored` | `Ignored` |
| Anything else | `Consumed` |

| Control | Keys it wants before the form's own |
| --- | --- |
| Text, compose | Every key the editor uses, Left and Right only while the cursor is movable |
| Listing | Every key but Esc while its search is open, none otherwise |
| Select | None |
| Confirm, dials | Left, while it is not on its first button or column |

A dial whose columns depend on each other, or that has two forms, needs the app
between `Turned` or `Switched` and the next draw. That is a control of the
app's own around `DialState`.

### A form with its work

```rust
// input::form::prepared
/// A form and what to do with its output, whatever the model's type.
pub struct PreparedForm<C, W> { /* private */ }

impl<C, W> PreparedForm<C, W> {
    /// `work` runs once, when `take_work` is called on a finished form.
    pub fn new<M>(form: FormState<M>, work: impl FnOnce(M::Output) -> W + 'static) -> Self
    where
        M: FormModel<Context = C> + 'static;
}

// input::form::session
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SessionPhase {
    /// A view is asking.
    Collecting,
    /// Left with Back. `resume` shows it again.
    Suspended,
    /// The answers are complete and the work was not taken yet.
    Ready,
    /// The app is doing the work.
    Working,
    /// Nothing is left. The session can be dropped.
    Finished,
}

/// What came of the work.
pub enum WorkResult<C, W> {
    Done { should_go_home: bool },
    /// Another form follows, for a command that asks in two rounds.
    AskAgain(PreparedForm<C, W>),
}

/// One command being filled in and run. `K` is what the app knows it by.
pub struct FormSession<K, C, W> { /* private */ }

#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionOutcome {
    Ignored,
    Consumed,
    /// Another view shows.
    Moved,
    /// Back on the first view. The phase is `Suspended`.
    Suspended,
    /// The key for leaving to the app's first screen. The phase is `Finished`,
    /// or still `Working` when the work was taken.
    WentHome,
    /// The phase is `Finished`.
    Cancelled,
    /// The answers are complete. The phase is `Ready`, and `take_work` has the
    /// work.
    Ready,
}

impl<K: PartialEq, C, W> FormSession<K, C, W> {
    /// A form with nothing to ask is `Ready` at once. When its output cannot
    /// be made either, the session is `Finished` and `error` says why.
    pub fn new(key: K, form: PreparedForm<C, W>, context: &C) -> Self;
    pub fn key(&self) -> &K;
    pub fn phase(&self) -> SessionPhase;
    /// Shows a suspended form again when `key` is its own. Otherwise the
    /// session is finished and `false` is returned.
    pub fn resume(&mut self, key: &K) -> bool;
    /// The work, once. `None` in every phase but `Ready`.
    pub fn take_work(&mut self) -> Option<W>;
    /// Ends `Working`.
    pub fn finish(&mut self, result: WorkResult<C, W>, context: &C);
    /// Whether the app should go to its first screen: Home was asked for, or
    /// the work asked for it.
    pub fn should_go_home(&self) -> bool;
    pub fn error(&self) -> Option<&str>;

    pub fn handle_key(&mut self, key: &KeyEvent, context: &C) -> SessionOutcome;
    pub fn handle_paste(&mut self, text: &str, context: &C) -> SessionOutcome;
    pub fn next_deadline(&self) -> Option<Instant>;
    pub fn tick(&mut self, now: Instant, context: &C) -> SessionOutcome;

    /// As [`FormState::refresh`], for the form that is being asked.
    pub fn refresh(&mut self, context: &C);
    pub fn record_size(&mut self, size: Size);
    /// `None` in every phase but `Collecting`.
    pub fn cursor_position(&self, area: Rect) -> Option<Position>;
    /// The last view while `Collecting`, `Ready` and `Working`. Blank rows in
    /// the other phases.
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a;
}
```

- `W` is whatever the app runs: a future, a task, a closure. The crate calls
  `work` and hands the result over. It runs nothing.
- While `Working`, keys are `Consumed`. The Home key answers `WentHome` and is
  remembered for `should_go_home`. The work is not cancelled, because it may be
  writing.
- **Work is taken once.** After `take_work` the answers are gone, so nothing
  in the crate can run a write twice.
- In `Ready` the Home key finishes the session, and other keys are `Consumed`.
- `finish` does nothing outside `Working`, and `AskAgain` after Home finishes the
  session. So does `resume` in any phase but `Suspended`.

### Holding a result

```rust
// input::form::hold
/// Whether the work may be offered again after a failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Retry {
    /// It only reads.
    Offered,
    /// It may have written something. The person starts over on purpose.
    Never,
}

/// A result on screen until it has been read.
#[derive(Clone)]
pub struct ResultHold { /* private */ }

#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldOutcome {
    Ignored,
    Consumed,
    /// Enter, Left or Backspace.
    Dismissed,
    /// Esc.
    WentHome,
    /// `r`, on a failure with `Retry::Offered`.
    RetryRequested,
}

impl ResultHold {
    pub fn success(lines: Vec<Line<'static>>) -> Self;
    pub fn failure(lines: Vec<Line<'static>>, retry: Retry) -> Self;
    pub fn with_hint(self, hint: impl Into<String>) -> Self;
    pub const fn is_failure(&self) -> bool;

    pub fn handle_key(&mut self, key: &KeyEvent) -> HoldOutcome;
    /// Scrolls the lines, which are wrapped to the width.
    pub fn scroll_by(&mut self, rows: i32) -> i32;
    pub fn scroll_to_start(&mut self);
    pub fn scroll_to_end(&mut self);
    pub fn page_rows(&self) -> u16;
    pub fn record_size(&mut self, size: Size);
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
    pub fn to_widget_mut<'a>(&'a mut self, theme: &'a Theme) -> impl Widget + 'a;
}
```

The keys of `one_handed()` that move by rows, by pages or to an end scroll it.
Its other keys are the ones named in the outcomes, and anything else is
`Ignored`.

### Patterns, documented and not built

`docs/forms.md` in the crate's own directory, compiled as tests, shows:

- **A hub**: a form whose first view is a list of fields with their current
  values. `view_after` of a field is the hub again, and one row finishes.
- **A gate**: something that must exist first. It is a session of its own
  whose work ends in `AskAgain` with the form that was wanted.
- **A step that works**: a control whose `tick` reads the result from the
  context and answers `Submitted` or `Failed`. Dropping it stops the worker.

## Slices of M12

| Slice | Needs | Adds | Testing layers |
| --- | --- | --- | --- |
| `m12-fields` | `m11-fuzzy-tree` | `text`, `compose`, `confirm`, `choice`, `question`, `dial`, `amount_dial`, `time_dial`, the `jiff` feature here and in the umbrella | 1 and 2 |
| `m12-form` | `m12-fields`, `m5-charts-tables`, `m6-tasks-process`, `m9a-document-open` | `form` and its files, the crate's `docs/forms.md`, the umbrella's `full` feature, the check below, and a form with a listing and a fuzzy picker in `widget_lab` | The full matrix, 1 to 7, for the whole crate |

`m12-form` completes the crate. This spec moves to `docs/archive/` with the
others, in `roadmap-acceptance`.
It waits for the last charts, tasks and document slices because `full` names
their features. `m9b-document-editing` comes after it, and brings key fixtures of its
own.

### What must happen in order

Slices that write to the same place land one after the other. The needs above
already give these orders, and no slice outside the lists writes there.

| Shared place | Order |
| --- | --- |
| The crate's `Cargo.toml` and `lib.rs` | `m4-style` creates them, `m10-layout` (`lib.rs` only), `m10-keys` (the terminal crate as a development dependency, for the lab), `m10-command` (`lib.rs` only), `m10-widget-lab` (`mouse`), `m11-pick` (`clap`), `m11-fuzzy-tree` (`fuzzy`, `tree`, `tree-walk`), `m12-fields` (`jiff`), `m12-form` (the features the finished lab needs) |
| `widget_lab` and its scenario files | `m10-keys` creates them, `m10-widget-lab`, `m12-form` |
| The probe's samples and `rig/expected` | `m4-style`, then `m3-term-labs`, which moves the probe |
| `docs/terminals.md` | `m4-style`, `m3-term-guard`, `m3-term-input`, `m3-term-labs`, `m7-pty-pane`, `m7-pty-render`, `m10-keys`, `m8-agent-control`, `m10-widget-lab`, `m9b-document-editing` |
| The umbrella's `mouse` feature | `m3-term-labs`, `m7-pty-render`, `m10-widget-lab` |
| The umbrella's `full` feature | `m12-form` adds it, then `m9b-document-editing` if it brings a feature |

### The ninth-crate check

Three crates depend on this one for `style` alone. `m12-form` decides, with
numbers, whether `style` becomes `avandar-tui-style`:

1. `cargo tree -p avandar-tui-widgets --edges normal` with no features lists
   only `ratatui`, `crossterm` and `unicode-segmentation` as direct
   dependencies.
2. A scratch app outside the workspace, with `avandar-tui-charts` as its only
   dependency, is built clean three times in release and in debug. The same is
   done with a copy of the workspace where the other families are removed from
   this crate. Its dependencies stay, because every app that draws on a terminal
   builds `crossterm` anyway. The machine, on which nothing else runs, both
   medians and the difference are recorded.
3. No crate outside charts, document and pty needs a role or a width.

It splits when 1 or 3 fails, or when the difference in 2 is more than two
seconds or a tenth of the build. The numbers go into `docs/widgets.md` and the
answer into `docs/decisions.md`. A split is a slice of its own after that:
`style` moves to its own crate, and this one re-exports it at the same path, so
no app changes.

---

# Use and proof

## How an app calls it

```rust
let theme = create_theme(background, is_color_disabled);

// Keys: the first layer that takes the key gets it.
let _ = status.clear_on_key();
match modal.modal_mut() {
    Some(Modal::Palette(palette)) => match palette.handle_key(&key) {
        PaletteOutcome::Chosen(command) => {
            modal.close();
            app.run(command);
        }
        PaletteOutcome::Cancelled => {
            modal.close();
        }
        _ => {}
    },
    None => app.handle_panel_key(&key),
}

// Drawing.
let frame_areas = split_frame(frame.area(), 1, 1, 3);
frame.render_widget(menu.to_widget_mut(&theme), frame_areas.body);
frame.render_widget(status.to_widget(&theme), frame_areas.footer);
if let Some(Modal::Palette(palette)) = modal.modal_mut() {
    let area = centered_rect(frame.area(), palette.wanted_size(frame.area().as_size()));
    frame.render_widget(Clear, area);
    frame.render_widget(palette.to_widget_mut(&theme), area);
    if let Some(cursor) = palette.cursor_position(area) {
        frame.set_cursor_position(cursor);
    }
}

// The same listing, into a pipe.
for line in listing.to_lines(WidthLimit::Natural, &Theme::from_palette(Palette::NoColor)) {
    println!("{line}");
}
```

## Adoptions

One table per slice of the roadmap. A slice deletes what it replaces, together
with tests the crate now has. Tests of wording, order and precedence stay in
the app.

### dif

| Slice | Replaces | With |
| --- | --- | --- |
| `m4-dif-theme` | Color constants and `Color::` in `src/tui/draw.rs`, `draw_palette.rs`, `draw_help.rs`, `start_review/draw.rs` and `markdown/`. Character counts in `draw_palette.rs` and `markdown/`. | `Theme::from_background`, roles, `cell_width`, `truncate_to_width` |
| `m10-dif-commands` | `src/tui/palette.rs`, `draw_palette.rs`, `draw_help.rs`, `vim.rs`, and the order of layers in `event_loop.rs`, which moves to a new `keys.rs`. `shortcuts.rs` stays as dif's own rows. | `Catalog`, `PaletteState`, `ShortcutTable`, `HelpState`, `VimGrammar` with `d` and `u` added, `find_key_layer`. `find_parity_problems` in one test. |
| `m10-dif-layout` | `src/tui/modal_layout.rs`, the split, tab strip and status line in `draw.rs`, the notice in `app/mod.rs` | `centered_rect`, `SplitState`, `TabsState` over the view enum, `StatusLine` with the pinned hint, `HitAreas` for tabs |
| `m12-dif-confirm` | `src/tui/start_review/modal.rs`, `keys.rs` and `draw.rs`. `control.rs` stays. | `ConfirmState` with three buttons on `p`, `c` and `n`, the first focused |

- dif's Markdown keeps its own wrapping, measured in cells, until
  `m9a-dif-documents`. `wrap_line` splits an address that is wider than the
  pane, and dif's key that opens it would then open a part of it. A joined
  emoji there is also drawn in its portable form from that slice on, because
  until then a copy reads the drawn rows.
- The layers from the top: start-review dialog, help, palette, Ctrl chords, Alt
  chords, the focused pane. The list is a table in the app and in its test.
- `with_option_glyphs` stays off. dif does not read Option glyphs today, and
  with it on, a character someone types in the focused agent pane could run a
  command instead. Turning it on is a change for dif to choose later.
- **Changes on purpose** are the rows of M10 and M12 for dif in the
  [roadmap](roadmap.md#behavior-that-changes-on-purpose), each with a test in
  the app that names it. What must not change: a click on a tab, the order of
  the dialog's buttons and every documented key.
- `find_parity_problems` presses every key of dif's shortcut rows. It skips the
  rows written as free text, such as `gg/G` and the mouse gestures, so those
  have tests of their own through the app's key handling.
- The palette's two commands without a shortcut stay without one.

### huckleberry-cli

| Slice | Replaces | With |
| --- | --- | --- |
| `m4-huckleberry-width` | `src/listing/layout.rs` (`widths`), and character counts and clipping in `src/listing/`, `src/prompt/select/draw.rs`, `src/prompt/text.rs`, `src/prompt/dial/`, `src/render/` and `src/tui/draw/` | `cell_width`, `allocate_column_widths`, `truncate_to_width`, `wrap_line_with_indent` |
| `m4-huckleberry-theme` | The generic half of `src/theme.rs` | One function that makes the theme, as in [An app's own look](#an-apps-own-look-kept-when-the-theme-is-rebuilt), with a dark background passed in until detection is on. The other eleven roles become a map with a value per `Palette`, handed over as `Paint::Style`. |
| `m4-huckleberry-background` | The dark background passed in | In views and questions, the terminal's answer, at start and again when it comes late. For what is only printed, no background, which gives the unknown palette. |
| `m10-huckleberry-keys` | `src/tui/keys.rs`, and the precedence in `src/tui/input.rs` | A `MotionTable` over the app's own motion enum, `with_press_only`, `find_key_layer` |
| `m10-huckleberry-frame` | Frame, drawer, modal rectangles and borders in `src/tui/draw/mod.rs`, `draw/version.rs` and `src/dashboard/draw/`. Dashboard tabs. | `split_frame`, also for the Now drawer, which is on top. `SplitState` for the two panels, which share two to three. `split_drawer` for a table over a chart. `Panel`, `centered_rect`, `inset_rect`, `TabsState::replace_tabs`. The two columns of `h now` stay, because they are printed too. |
| `m11-huckleberry-menus` | The menu stack in `src/tui/state.rs`, `src/tui/draw/menu.rs`, the walk in `src/interactive/catalog.rs` | `MenuState`, `clap_subcommands`, `clap_leaf_paths` in the coverage test |
| `m11-huckleberry-select` | `src/prompt/select/` but `terminal.rs` and `question.rs` | `Select`, `SelectState` |
| `m11-huckleberry-listing` | `src/listing/model.rs`, `state.rs`, `layout.rs` and the drawing half of `mod.rs` | `Listing`, `ListingState` |
| `m12-huckleberry-fields` | `src/prompt/text.rs`, `secret.rs`, `question.rs`, `select/question.rs` | `TextFieldState`, `with_mask('*')`, `Question` |
| `m12-huckleberry-dials` | `src/prompt/dial/wheel.rs`, `model.rs`, `draw.rs`, `volume.rs`. `time.rs` stays, on `DialState`. | `Wheel`, `DialState`, `AmountDialState`. The column of the units goes. |
| `m12-huckleberry-forms` | `src/prompt/flow/model.rs`, `view.rs`, `fields.rs`, `listing.rs`, `volume.rs` | `FormModel`, `FormState`, the controls. `flow/time.rs` becomes the app's own `Control`. |
| `m12-huckleberry-prepared` | `src/tui/forms.rs`, the prepared command, the hold in `src/interactive/operation.rs` | `PreparedForm`, `FormSession`, `ResultHold` |

- **A dark terminal looks the same.** The app keeps a bold bright white
  selection and bold bright yellow warnings in the dark palette, through
  `with_role` in the function that makes its theme, so they survive a late
  answer. Every list keeps its marker. Its tests check full-screen views and
  printed lines in all four palettes, `NO_COLOR` included. From
  `m4-huckleberry-background` on that holds where the terminal said it is
  dark. Output that is only printed never asks, because no reader is left for
  the keys that arrive with the answer, so it has the unknown palette.
- **The one-handed map** is `MotionTable::one_handed()` inside lists, and the
  app's own table around them. Ctrl+Q is a layer above every modal.
- **The Back row** of a submenu stays a row of the app's, with its own action.
- **Text without a cursor.** Its fields use `is_cursor_movable: false`, so Left
  keeps going back.
- **Modified Left and Esc** do nothing in its forms. The app takes them before
  the control sees them, because a dial reads Shift+Left as a step to the
  column before.
- **A form stays on one thread.** `FormState` is not `Send`, so the shell opens
  it on the thread that draws, and what needs the network runs as an
  `AsyncTask`. A control cannot see the model, so three questions that depend
  on an answer of the same screen read it from a small cell of the app's.
- **A filter that stays.** After an Enter that chooses nothing, the app ends
  the typing and keeps the filter. Esc then clears it before it leaves.
- **Three hosts, one part.** Full screen and hosted use `to_lines(size)` or
  the widget. Inline prompts print `to_lines` and place the cursor from
  `cursor_position`, after `record_size` with the size they have. A pipe gets
  `Listing::to_lines` with `Natural`, compared byte for byte in the app's tests
  with the output after `m4-huckleberry-width`, with joined emoji among the
  entries. That slice is the one that changes the spaces between columns, and
  its tests show that every text in them keeps its bytes.
- **Numbers on screen, none in a pipe**, and a last column without padding, are
  the crate's defaults.
- **The message without a terminal** and exit codes stay as they are.
- The amounts: 1 ml steps to 710 with a leap of 5, quarter ounces to 96
  notches with a leap of 4, 60 ml first, and no zero notch where zero is not
  allowed. The list of notches is the app's.

### brain

| Slice | Replaces | With |
| --- | --- | --- |
| `m13-brain-style` | `src/render/oklab.rs`, colors in `src/render/mod.rs` and `src/theme.rs` that a role covers, character counts in `src/tui/` and `src/tasks/render/`, elision in `src/tui/palette/command/labels.rs`, `wrap_input` in `src/tui/draw_modals.rs` | `Theme`, `shift_lightness`, `style::width`, `elide_file_name`, `elide_directory`, `wrap_ranges` |
| `m13-brain-layout` | `src/tui/draw/layout.rs` and `error.rs`, the host in `src/tui/overlay/mod.rs`, the tab bookkeeping, `status_override_line` | `layout::*`. The app keeps one `ModalHost` field. |
| `m13-brain-commands` | `src/tui/palette/model.rs`, `src/tui/draw_palette.rs`, `src/tasks/shortcuts.rs`, `src/tui/draw_help.rs`, the footer in `src/tasks/render/chrome.rs`, chord decoding in `src/tui/keymap.rs` | `PaletteState`, `Catalog`, `ShortcutTable`, `HelpState`, `VimGrammar`, `decode_alt_key`, `find_key_layer` |
| `m13-brain-pickers` | `src/picker/`, the filter keys in `src/tui/handlers/tasks_view.rs`, the link, assignee, session and log pickers under `src/tui/draw_modals/`, `src/personalization/checklist/`, the row measuring for tasks | `FuzzyState`, `FilterState`, `QuickPickState`, `ChecklistState`, `BlockListState` |
| `m13-brain-tree` | `src/tree/`, and `collect` in `src/entry.rs` | `TreeState`, `walk` |
| `m13-brain-inputs` | `src/confirm.rs`, the confirm, input, rename and compose states in `src/tui/modal_state.rs` and `modals.rs`, `src/tui/task_removal/render.rs` and `input.rs`, `src/tui/share/` | `ConfirmState`, `TextFieldState`, `ComposeState`, `ChoiceState`, `FormState` |

- Its priority, due and status colors stay its own, as `Paint::Style`. So do
  the file kinds only it knows, through `TreeEntry::paint`.
- A session tab's launch counter stays in the app, beside a `TabId`.
- `m13-brain-commands` lists its command enum in a `Catalog` and words rows
  through `to_label`. Its requirement type is `R`.
- Fixed on the way: the help window's scroll limit, footer hints that name
  keys nothing binds (`WrongKeys`), characters counted as cells.
- The task filter's second matcher stays in the app.
- **Printed output** keeps the bright colors that brain's own docs ask for, and
  never asks the terminal. An agent that asks brain's pane is told white on
  black, as today.
- **Its keys stay stricter than the shared ones.** In the task list `g` alone
  goes to the first task. In short lists only Enter and brain's own digits
  answer, so Space, Right, `l` and `d` are left out, and so are the shared keys
  for going back. In the tree brain takes Enter on a directory before the part
  does, and opens Finder.
- **One walk** feeds the search and the tree, with what could not be read
  beside what could.
- **Ctrl+D does nothing** in its text dialogs, its message editor and its note
  wizard, as today. brain takes the key before the part sees it, because the
  shared parts leave on it.
- **The deletion dialog** goes back to its first safe choice when its choices
  change. A choice that is cut has its whole meaning in the wrapped preview.

## Test plan

The first slice that reads or writes the terminal in a new way proves it in
every configuration before it lands. A slice of pure code stops at layer 2.

| Layer | What runs | Slices |
| --- | --- | --- |
| 1 | Everything below, in `cargo test`, red first | all |
| 2 | The cross-target lint. No file of this crate has a `#[cfg(target_os)]`. | all |
| 3 to 7 | The glyph and first-person run, with the capability probe | `m4-style` |
| 3 to 7 | Keys and pastes in `widget_lab`: xterm.js on the three platforms, tmux stock and configured, Orca, the iTerm2 virtual machine | `m10-keys` |
| 3 to 7 | Clicks, tabs and the palette in `widget_lab`, and the key scenarios again | `m10-widget-lab` |
| 3 to 7 | Every scenario of `widget_lab` with the finished form, for the whole crate | `m12-form` |

A scenario that fails is fixed and run again, or its requirement is held for a
change to this spec. A note about the failure is not a pass.

| Family | Layer 1 cases |
| --- | --- |
| Drawn positions | Check a red U+0644 U+0627 followed by a blue X in a three-cell buffer. Require both red characters and X blue at column 2. Repeat with the red characters in separate spans. |
| Every part | Widget and lines draw the same cells in all four palettes, with plain themes and with an app's own roles. Every size from 0 by 0 to 40 by 12. No rows, one row, thousands. Wide, combining and joined text in every app string, and the original back from every method that returns text. `Natural` holds the app's text byte for byte, joined emoji and zero-width characters included. A release is `Ignored`. A repeated Enter chooses nothing. Every public method before the first draw. |
| Drawing record | Two draws at one size give the same cells and the same `page_rows`. Larger, smaller, to 0 and back: the highlight, the query and the answers are the same before and after, and the highlight is on screen. `record_size` and `to_lines` give what the widget draws. |
| `Debug` | Each type of [What `Debug` shows](#what-debug-shows), filled with a marker string through typing, pasting and its constructors, shows no marker |
| Settings | Each settings type and word table is built from outside the crate, in an integration test, with `Default` and every `with_*` method |
| Lists | The highlighted row is on screen after every motion at every height. Positions are the app's with a filter on. Numbers past the end. Wrapping where it is on, and nowhere else. |
| Theme | Every role in every palette, against the table. An app's own roles after a rebuild from no answer to each palette, as lines and as drawn cells. No color anywhere when color is disabled. The unknown palette uses no black, white, bright color or blue. The no-color palette sets no color. The band's direction, black and white backgrounds, 0.179 from both sides. `with_role` and `selected_over`. |
| Width | `cell_width` equals the cells of a buffer over a corpus of clusters. Each rule of [Portable text](#portable-text), a family as its first person, the joiner in Devanagari untouched, borrowing for plain text, applying it twice changes nothing. A family, a flag and a letter with its mark split over two and three spans: one cluster, the first span's style. The precompose table against `unicode-normalization`. |
| Wrap | At widths 0 to 30, over every way to split the corpus into two spans: no row over the width, no rows at 0, ranges in order that cover the line with the dropped whitespace, and `wrap_line`, `wrap_ranges` and `wrapped_height` in agreement. |
| Cells and source | For every pair of cells, on one row and across rows, the slice of the source is exact: dropped whitespace, zero-width clusters at the start, middle and end of a row, rewritten and split clusters. `source_at` then `column_of` comes back to the first column of the cluster. Columns past the end. |
| Fit | Styles across a cut. Column widths: sums, one wide column, more columns than cells. |
| Isolation, glyphs | `rig/style-alone` and `tests/measured_glyphs.rs`, named in [Style](#style) |
| Layout | Frame, drawer and columns at every size from 0. Focus by side after a swap. Tab ids to exhaustion with a source started near its end. Closing the active, first, last and only tab. A strip one cell too narrow. A flash that ends by key and by time, `next_deadline` in each state. |
| Line editor | Every key in the table, at both ends, over wide and joined clusters. A cursor never inside a cluster, over random edits with a fixed seed. The view at widths 1 to 10. AltGr. |
| Motions | Every built-in binding, letters in both cases, Shift reported or not. Later bindings win. Counts at 0, 9999 and beyond, `0` first and later, `gg`, an operator through `take_count`. |
| Keys | Every row of the glyph table, both forms of a dead key, layers as a table |
| Palette, shortcuts | Words in any order find a row, and a run of letters across two words does not. Enter with nothing left is `Consumed` and the query is still there. A row found by its number. Each kind of parity problem from a table built to have it. A footer that drops whole shortcuts. |
| Menu, `clap` | Levels remembered through home and back. Replaced menus. A definition with aliases, hidden and nested commands. |
| Listing | The key table above, cell by cell. A heading above the first row. Refusals. Rows replaced while filtered. `Natural` golden text. |
| Fuzzy | Highlights over text with separators, decomposed letters and emoji, checked against the text. Order across groups. |
| Tree | Moves before any draw. Missing parents. Root and ceiling. Rebuilt with the highlighted row gone. The walker over a temporary directory with an unreadable part, on Unix. |
| Inputs | Errors cleared by an edit only. Compose at every width with the cursor after a full row, after dropped whitespace and beside a joined emoji that is deleted as one. Confirm focus by default and by kind. With two, three and four buttons, Right reaches each from left to right as drawn, and Left goes back the same way. |
| Dials | One, two and three labels. Ends and wrapping. A replaced wheel. An amount through ten changes of unit. Clock times over both changes of summer time in one zone, with `not_before`. |
| Forms | An invented model with a route that grows and shrinks: back, forward, suspended, resumed. A stand-in control that records its calls. `refresh` shows a new clock and a longer list, and keeps a half-typed answer. A default `view_after` at the end of a route and off it. Each control over each answer and each wanted key of its tables. A failing step. A session through every phase, with nothing to ask as well. Work taken twice gives `None`. |

Test data is invented. No text of an app is copied into the crate.

## Decisions

### Made in this spec

| Decision | Alternative rejected | Why |
| --- | --- | --- |
| Parts that remember their last draw have `to_widget_mut(&mut self, &theme)`, a plain `Widget` | A `StatefulWidget` with the record in a second value | `page_rows`, Page Down and `register_hit_areas(&self)` belong to the part, so the record must be in it. One call shape for every part. |
| `record_size(size)` records what a draw would, and is the only way besides drawing | A `set_page_rows` for the host | The host knows its size. How many rows of it are the list's is the part's to know. |
| `refresh` is a call of its own, and drawing takes no context | A context argument on `to_lines` | Drawing stays a function of state and theme, and hosts that draw do not need to hold the context |
| One `WrappedRow` holds a row and the way back to its source | Offsets worked out again by each part that needs them | One set of breaks, and one rule for whitespace and for clusters that draw nothing |
| `ListSettings` has no `Default` | A neutral default | It would fit no part, and nothing would say so |
| `Debug` writes counts for all typed text | Only for masked fields | A search, a message or a form answer is as private as a password, and logs outlive the screen |
| Widgets are returned as `impl Widget` | A named type per part | Nobody stores one, and twenty names would be public for good |
| `Theme::with_role` | Fixed roles, or a public field per role | An app has shared roles with another look today and must not change by adopting |
| `Paint` is in `style` | In charts | Listings, trees and pickers need it too |
| The band moves by an amount of lightness | By a factor | A factor does nothing on black |
| A joined emoji is drawn as its first character, families too | Leaving families alone | A family takes 6 and 8 cells in two first-class configurations. Only the drawing changes. |
| The table that joins letters and marks is checked in | `unicode-normalization` as a dependency | The crate without features stays at three dependencies |
| No part draws a cursor | A reversed cell | Input methods follow the terminal's cursor, and people configure its look |
| Lists take `Motion`, and `apply` is public | A key table of each list's own type | One table serves every list, and an app with its own motions needs no keys |
| Counts are inside `Motion` | A count beside it | The document crate's motions carry them, and a motion without its count is half an instruction |
| A repeat never confirms | Acting on press only | Moving by holding a key is wanted. Confirming the next dialog by holding Enter is not. |
| Unused keys of a dialog are `Ignored`, and the layer above swallows them | Dialogs that consume everything | One rule for all parts. Precedence is in one list. |
| The listing's data and its browsing are two types | One type with modes | The same data is printed without a screen |
| `ListingAnswer` per row | A choose mode and a show mode | A mixed list needs no third mode |
| Menus are given as a set, and replaced as one | A callback that makes a menu when it opens | No callbacks into the app |
| A walk returns what it found and what it could not read | An error on the first problem | One closed directory must not empty a tree |
| Amounts and their labels come from the app | Milliliters and ounces in the crate | Units and rounding are the app's |
| Controls are a trait with the context passed in | An enum of the toolkit's controls | An app keeps its own time step inside the engine |
| `FormSession` hands the work out once | Running it, or keeping it for a retry | A write must never repeat, and running is the app's |
| A validator is a plain function | A closure | It cannot reach app state. Checks that need it go through `set_error`. |

### Made for the user, not by them

| ID | What it settles here |
| --- | --- |
| [PX5](roadmap.md#made-for-the-user-not-by-them) | Every part made of rows returns them as lines, for a width, a size or a pipe, and a test compares them with its widget cell by cell; ANSI codes, streams and moving the cursor stay in the app. |
| [PX7](roadmap.md#made-for-the-user-not-by-them) | `Theme::from_background` gives huckleberry-cli its detected look, its eleven own roles reach parts as `Paint::Style` with a value per palette, the no-color palette covers everything a part draws, and a selected row keeps a marker besides its color. |
| [PX8](roadmap.md#made-for-the-user-not-by-them) | `input::dial` turns at once and has no animation, so it replaces nothing of the dial loops that huckleberry-cli deletes. |
| [PX10](roadmap.md#made-for-the-user-not-by-them) | The walker uses `walkdir` 2 with its types kept private, and the crate builds on Rust 1.88 with every feature on. |
| [PX14](roadmap.md#made-for-the-user-not-by-them) | The crate's families, its place below charts, document and pty, and its own dependencies are the basis for writing this spec, while the glyph run and the two dead keys stay pending proofs. |
| [PX16](roadmap.md#made-for-the-user-not-by-them) | `text_to_portable` draws a joined emoji family as its first person, joiners outside emoji stay, stored, edited and returned text keeps whole clusters, and `WrappedRow` copies the original across soft wraps and span boundaries. |
| [PX17](roadmap.md#made-for-the-user-not-by-them) | The palette filters by words, Enter leaves an empty palette open, and the arrows of a confirmation follow its buttons as drawn, each held by a test here and in the app that adopts it. |
| [PX18](roadmap.md#made-for-the-user-not-by-them) | `Theme::with_role` lets huckleberry-cli keep a bold bright white selection and bold bright yellow warnings in its dark palette, set again by the function that rebuilds its theme after a late answer, and tested as widgets and as lines in all four palettes. |
| [PX19](roadmap.md#made-for-the-user-not-by-them) | The crate can be published and is in the umbrella from `m4-style` on, because `style` alone is a complete capability, and no later slice adds a part that is not finished. |
| [PX20](roadmap.md#made-for-the-user-not-by-them) | The first version of this spec was sent back for changes, which this version has. |
| [PX21](roadmap.md#made-for-the-user-not-by-them) | The glue that `m10-widget-lab` adds between `mouse` and `document` copies through the document's own surface, so a selection gives table cells with tabs between them and never a border. |
| [PX24](roadmap.md#made-for-the-user-not-by-them) | This version was approved for the user as the basis for the plans. `m12-form` also waits for `m6-tasks-process`, so the umbrella's `full` is checked with every feature. |
| [PX30](roadmap.md#made-for-the-user-not-by-them) | Columns are aligned by `cell_width` in a pipe too. In huckleberry-cli that changes spaces between columns and no text. |
| [PX31](roadmap.md#made-for-the-user-not-by-them) | huckleberry-cli wraps panel text at spaces and shortens one-line labels with an ellipsis, and an empty `NO_COLOR` counts as none. |
| [PX41](roadmap.md#made-for-the-user-not-by-them) to [PX45](roadmap.md#made-for-the-user-not-by-them) | huckleberry-cli takes the shared listing, field, amount dial, form and result as they are. Two rules stay in the app: the filter that Esc clears first, and modified Left and Esc that do nothing. |
| [PX46](roadmap.md#made-for-the-user-not-by-them) | huckleberry-cli's printed output makes its theme without a background. |
| [PX47](roadmap.md#made-for-the-user-not-by-them) to [PX51](roadmap.md#made-for-the-user-not-by-them) | brain takes the shared theme, bands, tabs, help, pickers, checklist and tree. Its printed colors, its single `g`, its stricter short lists and Enter on a directory stay the app's. |

## Open questions

1. **Should flags of two regional indicators be rewritten?** They are 2 cells
   everywhere but 4 through ConPTY, so a flag in a row shifts what follows it
   on Windows. *Recommendation: no.* The two letters would replace a flag
   people chose to type, in the twelve configurations that are right. The docs
   name the limit.
2. **Is Ctrl+J enough for a new line where Alt+Enter cannot be seen?**
   *Recommendation: yes, and the compose hint names both.* It can be told
   from Enter in every configuration.
3. **Do the toolkit's own words need translation support?** *Recommendation:
   no.* Every one is a field an app can replace.
4. **Who proves the time dial?** Its first app is still on `jiff` 0.2, whose
   types differ, so that app keeps its own dial until it moves to `jiff` 1.
   *Recommendation: build it as planned, test it with its own cases, and say in
   its docs that no app uses it yet.*
5. **How long may a fuzzy query take on the thread that draws?** *Answered by
   `m11-fuzzy-tree`: 15 to 20 ms per key over 50,000 paths of 51 bytes, in a
   release build on an Apple M4 Pro. `examples/fuzzy_speed.rs` measures it, and
   `docs/widgets.md` has the number.* An app past it uses `FuzzyMatcher` in a
   task.
