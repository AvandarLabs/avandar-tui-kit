# `m4-style` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Create `avandar-tui-widgets` with its `style` module: a theme of
semantic roles, one measure of text width, wrapping that knows the source of
every cell, fitting, and the list of glyphs every terminal draws in one cell.

**Architecture:** One private module turns a line into the clusters that are
drawn, each with its source. Measuring, portable text, wrapping and cutting all
start from those clusters, so they cannot disagree. The glyph list rests on
answers recorded in thirteen terminal configurations, and a test compares the
two.

**Tech Stack:** Rust 1.88, `ratatui` 0.30 without default features, `crossterm`
0.29, `unicode-segmentation` 1. Tests only: `serde_json` 1 and
`unicode-normalization` 0.1.

**Repository:** `AvandarLabs/avandar-tui-kit`, from `main`.

**Specs:** [roadmap, M4](../specs/roadmap.md#m4-widgets-style) and its
[pending proofs](../specs/roadmap.md#pending-proofs), and of the widgets spec:
[dependencies](../specs/avandar-tui-widgets.md#dependencies-and-features),
[errors](../specs/avandar-tui-widgets.md#errors),
[style](../specs/avandar-tui-widgets.md#style),
[the measuring run](../specs/avandar-tui-widgets.md#pending-proof-one-measuring-run)
and [this slice](../specs/avandar-tui-widgets.md#slice-m4-style).
[Text width](../specs/architecture.md#text-width) and
[theme](../specs/architecture.md#theme) in the architecture spec say why.

---

## Before you start

Use the [toolkit checks](README.md#toolkit-checks), including lab setup,
on a reviewed base with `m3-lab-files`. Its tests and drivers must agree on the
probe that will measure the new samples.

```sh
set -eo pipefail
test ! -e docs/plans/m3-lab-files.md
test ! -e rig/width-samples.json
ls release-plz.toml scripts/ci/test rig/xterm/src/labs/capability_probe.mjs
node rig/xterm/src/describe_lab.mjs capability_probe --cargo-args
test "$(grep -c run_labs.mjs .github/workflows/ci.yml)" -eq 7
grep -n '^ratatui-core' Cargo.toml
cargo test -p rig-probe --lib widths
cargo test -p rig-checks --test expected_baselines
node --test rig/xterm/test/expected.test.mjs
```

Expected: the release configuration, script tests, probe descriptor and
`ratatui-core` row are present. The descriptor builds `rig-probe`'s
`capability_probe` example. CI has seven invocations. Five width tests,
four baseline tests and ten normalization and comparison tests pass.
Use a fresh shell for tasks that expect a failing command.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| A crate's manifest has `[package.metadata.docs.rs]` with `all-features` and `--cfg docsrs`, and its `lib.rs` has `#![cfg_attr(docsrs, feature(doc_cfg))]` | `grep -rn docsrs crates/ratatui-mouse/Cargo.toml crates/ratatui-mouse/src/lib.rs` | Use the form that crate has |
| `README.md` has a crate table with a `ratatui-mouse` row | `grep -n '^. ..ratatui-mouse' README.md` | Put the row of Task 9 where the crates are listed |
| `./scripts/ci/check-features.sh` covers every crate under `crates/`, and CI runs `node --test scripts/ci/test/*.test.mjs` | `grep -n 'ci/test' .github/workflows/ci.yml` | Finish runs the new test by hand. Add it to the step of `ci.yml` that tests scripts |
| The harness discovers the probe and CI runs its comparison through the lab registry | `node rig/xterm/src/describe_lab.mjs capability_probe --cargo-args` names `rig-probe`. `grep -c run_labs.mjs .github/workflows/ci.yml` prints 7. | Check the landed descriptor and the seven hosted configurations before measuring. |

## Interfaces

### Consumes

`ratatui::buffer::CellWidth`, `ratatui::style::{Color, Modifier, Style}`,
`ratatui::text::{Line, Span}`, and
`unicode_segmentation::UnicodeSegmentation::grapheme_indices`.

### Produces

`avandar_tui_widgets` re-exports `Theme`, `Role`, `Palette` and `WidgetsError`
at its root. `avandar_tui_widgets::style` re-exports every item below, and the
umbrella crate has the crate as `avandar_tui_kit::widgets` behind its feature
`widgets`.

```rust
// style::theme
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    Heading, Accent, Value, Selected, Muted, Faint,
    Success, Warning, Error, Info, Prompt,
}
impl Role {
    pub const ALL: &'static [Self];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Palette { Dark, Light, Unknown, NoColor }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme { /* private */ }
impl Theme {
    pub const fn from_palette(palette: Palette) -> Self;
    pub fn from_background(background: Option<Color>, is_color_disabled: bool) -> Self;
    pub const fn palette(&self) -> Palette;
    pub const fn style(&self, role: Role) -> Style;
    pub fn selected_over(&self, base: Style) -> Style;
    pub const fn with_role(self, role: Role, style: Style) -> Self;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paint { Role(Role), Style(Style) }
impl Paint {
    pub const fn to_style(self, theme: &Theme) -> Style;
}
impl From<Role> for Paint;
impl From<Style> for Paint;

// style::oklab
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Oklab { pub lightness: f64, pub green_red: f64, pub blue_yellow: f64 }
impl Oklab {
    pub fn from_color(color: Color) -> Option<Self>;
    pub fn to_color(self) -> Color;
}
pub fn shift_lightness(color: Color, amount: f64) -> Color;

// style::width
pub fn cell_width(text: &str) -> usize;
pub fn text_to_portable(text: &str) -> Cow<'_, str>;
pub fn line_to_portable(line: &Line<'_>) -> Line<'static>;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidthLimit { Natural, Cells(u16) }

// style::wrap
#[derive(Clone, PartialEq, Eq)]
pub struct WrappedRow { /* private */ }
impl WrappedRow {
    pub const fn line(&self) -> &Line<'static>;
    pub fn into_line(self) -> Line<'static>;
    pub fn source_range(&self) -> Range<usize>;
    pub const fn next_start(&self) -> usize;
    pub fn source_at(&self, column: u16) -> Range<usize>;
    pub fn column_of(&self, offset: usize) -> u16;
}
pub fn wrap_line_to_rows(line: &Line<'_>, width: u16) -> Vec<WrappedRow>;
pub fn wrap_line(line: &Line<'_>, width: u16) -> Vec<Line<'static>>;
pub fn wrap_line_with_indent(line: &Line<'_>, width: u16, indent: u16) -> Vec<Line<'static>>;
pub fn wrap_ranges(text: &str, width: u16) -> Vec<Range<usize>>;
pub fn wrapped_height(lines: &[Line<'_>], width: u16) -> usize;

// style::fit
pub fn truncate_to_width(text: &str, width: usize) -> Cow<'_, str>;
pub fn truncate_line(line: &Line<'_>, width: usize) -> Line<'static>;
pub fn join_to_width(left: &Line<'_>, right: &Line<'_>, width: u16) -> Line<'static>;
pub fn allocate_column_widths(natural_widths: &[u16], available_width: u16) -> Vec<u16>;

// style::elide
pub fn elide_file_name(name: &str, width: usize) -> String;
pub fn elide_directory(path: &str, width: usize) -> String;

// style::glyph
pub fn find_unmeasured_glyph(text: &str) -> Option<char>;

// the crate root
#[non_exhaustive]
#[derive(Debug)]
pub enum WidgetsError {
    TabIdsExhausted,
    CommandPathNotFound { num_words_found: usize },
    WalkFailed { path: PathBuf, source: std::io::Error },
}
```

`Theme::style`, `Theme::with_role`, `Paint::to_style`, `WrappedRow::line` and
`WrappedRow::next_start` are `const fn`, which the spec does not show: the
lint `missing_const_for_fn` asks for it. No caller sees a difference.

Files other slices read or copy:

| File | For whom |
| --- | --- |
| `rig/width-samples.json` | Every text the probe measures: `name`, `category`, `code_points` in hexadecimal |
| `crates/avandar-tui-widgets/tests/support/themes.rs` | `ANSWERS` and `create_app_theme`: the themes every later part of this crate is tested with |
| `crates/avandar-tui-widgets/tests/redacted_debug.rs` | Every later part that holds an app's text adds its case |

## Files

`src/` and `tests/` are those of `crates/avandar-tui-widgets/`.

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `rig/width-samples.json` | Create | Every measured text, readable by tests and scripts |
| `rig/probe/src/widths.rs` | Change | 26 more samples, and a test that compares the table with the file above |
| `rig/xterm/src/expected_normalize.mjs` | Change | Takes the names and the order of the samples from the file above |
| `rig/expected/*.json` | Change, all 13 | The width every new sample must have |
| `Cargo.toml`, `Cargo.lock` | Change | The crate, and one dependency of its tests |
| `crates/avandar-tui-widgets/Cargo.toml`, `README.md` | Create | The manifest, and the crate's page |
| `src/lib.rs`, `src/error.rs` | Create | The root module and `WidgetsError` |
| `src/style/mod.rs` | Create | The module list and the re-exports |
| `src/style/theme.rs`, `palette.rs`, `oklab.rs` | Create | Roles and themes, the colors of each palette, lightness |
| `src/style/width.rs` | Create | `cell_width`, portable text, `WidthLimit` |
| `src/style/portable.rs`, `precompose.rs` | Create | The rules for portable text, and the accents that have one character |
| `src/style/wrap.rs`, `fit.rs`, `elide.rs` | Create | Rows, cutting and columns, file names and paths |
| `src/style/glyph.rs` | Create | The measured glyphs |
| `src/style/*/tests.rs`, `src/error/tests.rs`, `src/style/corpus.rs` | Create | Unit tests beside each module, and the texts several of them share |
| `tests/app_theme.rs`, `tests/support/` | Create | An app's own theme in every palette, as styles and as cells |
| `tests/precompose.rs` | Create | The accents compared with the Unicode data |
| `tests/redacted_debug.rs` | Create | `Debug` shows no text of the app |
| `tests/measured_glyphs.rs` | Create | The glyph list compared with `rig/expected` |
| `tests/style_isolation.rs` | Create | `style` imports nothing of the rest of the crate |
| `crates/avandar-tui-kit/Cargo.toml`, `src/lib.rs`, `tests/widgets.rs` | Change, change, create | The feature `widgets` |
| `clippy.toml` | Change | Points at `cell_width` |
| `scripts/ci/check-features.sh`, `scripts/ci/test/widgets_dependencies.test.mjs` | Change, create | Without features the crate has three dependencies |
| `docs/widgets.md` | Create | The guide to the crate, a chapter per family |
| `docs/architecture.md`, `docs/terminals.md`, `README.md` | Change | The crate, what was measured, the crate table |

## Rules for this slice

- Several slices wait for the `style` module and share its signatures. If one
  has to change, stop and report it.
- No number of glyphs is written in code or in a test. The list is the count.
- Preserve the normalizer's `isPlainObject` import, recovery hints and the
  `rig/checks` shim citation in `docs/terminals.md`. Reserve the terminal
  fixtures before measuring. Keep both sets of registration rows if the
  process slice lands during this work. Check the combined feature matrix.
- Run each probe to completion before starting the next. Keep the commit,
  exact command, terminal versions, report and diagnostics for every failure.
  On a missing color reply under tmux (ATK-30) or a missed plain iTerm2
  drag (ATK-32), report the evidence against that task. Neither task gates
  starting this slice. A rerun cannot replace a failed comparison.
- `crossterm` is declared here and used from `m10-keys` on. `Cargo.toml` and
  the check of the dependencies are then right from the first version, and
  recent versions of Cargo print a warning about it that fails nothing.
- [`../rules/rust.md`](../rules/rust.md) and [`../rules/tui.md`](../rules/tui.md)
  apply. A test module lives beside its file, in `{file}/tests.rs`.

## Tasks

### Task 1: Measure every glyph the toolkit will draw

The proof this slice owes. 25 glyphs and the first person of a family join the
capability probe. The recorded answers are given the width the design needs, and
every configuration has to answer exactly that.

**Files:**

- Create: `rig/width-samples.json`
- Modify: `rig/probe/src/widths.rs`, `rig/xterm/src/expected_normalize.mjs`,
  `rig/expected/*.json`

- [ ] **Step 1: Write the failing test**

The count of 17 goes, and the table is compared with a file that scripts and
other crates' tests can read.

In `rig/probe/src/widths.rs`, replace:

```rust
        assert_eq!(toolkit_samples.len(), 17);
```

with:

```rust
        assert_ne!(toolkit_samples.len(), 0);
```

In `rig/probe/src/widths.rs`, replace:

```rust
    #[test]
    fn measured_cell_width_computes_saturating_column_delta() {
```

with:

```rust
    #[test]
    fn width_samples_json_lists_the_same_samples_in_the_same_order() {
        let mut expected_lines = vec!["[".to_owned()];
        for (index, entry) in WIDTH_SAMPLES.iter().enumerate() {
            let code_points: Vec<String> = entry
                .text
                .chars()
                .map(|character| format!("\"{:04X}\"", u32::from(character)))
                .collect();
            let separator = if index + 1 == WIDTH_SAMPLES.len() {
                ""
            } else {
                ","
            };
            expected_lines.push(format!(
                r#"  {{ "name": "{}", "category": "{}", "code_points": [{}] }}{separator}"#,
                entry.name,
                entry.category,
                code_points.join(", "),
            ));
        }
        expected_lines.push("]".to_owned());
        let json_path = concat!(env!("CARGO_MANIFEST_DIR"), "/../width-samples.json");
        let json_text = std::fs::read_to_string(json_path).expect("read rig/width-samples.json");
        assert_eq!(json_text.lines().collect::<Vec<_>>(), expected_lines);
    }

    #[test]
    fn measured_cell_width_computes_saturating_column_delta() {
```

- [ ] **Step 2: Run it**

Run: `cargo test -p rig-probe --lib widths`

Expected: FAIL with `read rig/width-samples.json` and `kind: NotFound`, 5
passed and 1 failed.

- [ ] **Step 3: Add the samples**

Create `rig/width-samples.json`:

```json
[
  { "name": "ascii_a", "category": "ascii_and_accents", "code_points": ["0041"] },
  { "name": "precomposed_acute", "category": "ascii_and_accents", "code_points": ["00E9"] },
  { "name": "combining_acute", "category": "ascii_and_accents", "code_points": ["0065", "0301"] },
  { "name": "cjk_han", "category": "east_asian", "code_points": ["6F22"] },
  { "name": "hangul_syllable", "category": "east_asian", "code_points": ["D55C"] },
  { "name": "fullwidth_latin_a", "category": "east_asian", "code_points": ["FF21"] },
  { "name": "ellipsis", "category": "toolkit_glyph", "code_points": ["2026"] },
  { "name": "middle_dot", "category": "toolkit_glyph", "code_points": ["00B7"] },
  { "name": "chevron", "category": "toolkit_glyph", "code_points": ["203A"] },
  { "name": "pointer_triangle", "category": "toolkit_glyph", "code_points": ["25B8"] },
  { "name": "box_horizontal", "category": "toolkit_glyph", "code_points": ["2500"] },
  { "name": "box_vertical", "category": "toolkit_glyph", "code_points": ["2502"] },
  { "name": "box_top_left", "category": "toolkit_glyph", "code_points": ["250C"] },
  { "name": "box_tee_right", "category": "toolkit_glyph", "code_points": ["251C"] },
  { "name": "box_bottom_left", "category": "toolkit_glyph", "code_points": ["2514"] },
  { "name": "block_eighth_1", "category": "toolkit_glyph", "code_points": ["258F"] },
  { "name": "block_eighth_3", "category": "toolkit_glyph", "code_points": ["258D"] },
  { "name": "block_eighth_4", "category": "toolkit_glyph", "code_points": ["258C"] },
  { "name": "block_eighth_6", "category": "toolkit_glyph", "code_points": ["258A"] },
  { "name": "block_full", "category": "toolkit_glyph", "code_points": ["2588"] },
  { "name": "braille_dot_1", "category": "toolkit_glyph", "code_points": ["2801"] },
  { "name": "braille_full", "category": "toolkit_glyph", "code_points": ["28FF"] },
  { "name": "private_use_icon", "category": "toolkit_glyph", "code_points": ["E0B0"] },
  { "name": "block_eighth_2", "category": "toolkit_glyph", "code_points": ["258E"] },
  { "name": "block_eighth_5", "category": "toolkit_glyph", "code_points": ["258B"] },
  { "name": "block_eighth_7", "category": "toolkit_glyph", "code_points": ["2589"] },
  { "name": "block_lower_1", "category": "toolkit_glyph", "code_points": ["2581"] },
  { "name": "block_lower_2", "category": "toolkit_glyph", "code_points": ["2582"] },
  { "name": "block_lower_3", "category": "toolkit_glyph", "code_points": ["2583"] },
  { "name": "block_lower_4", "category": "toolkit_glyph", "code_points": ["2584"] },
  { "name": "block_lower_5", "category": "toolkit_glyph", "code_points": ["2585"] },
  { "name": "block_lower_6", "category": "toolkit_glyph", "code_points": ["2586"] },
  { "name": "block_lower_7", "category": "toolkit_glyph", "code_points": ["2587"] },
  { "name": "box_tee_down", "category": "toolkit_glyph", "code_points": ["252C"] },
  { "name": "box_top_right", "category": "toolkit_glyph", "code_points": ["2510"] },
  { "name": "box_cross", "category": "toolkit_glyph", "code_points": ["253C"] },
  { "name": "box_tee_left", "category": "toolkit_glyph", "code_points": ["2524"] },
  { "name": "box_tee_up", "category": "toolkit_glyph", "code_points": ["2534"] },
  { "name": "box_bottom_right", "category": "toolkit_glyph", "code_points": ["2518"] },
  { "name": "em_dash", "category": "toolkit_glyph", "code_points": ["2014"] },
  { "name": "bullet", "category": "toolkit_glyph", "code_points": ["2022"] },
  { "name": "pointer_triangle_down", "category": "toolkit_glyph", "code_points": ["25BE"] },
  { "name": "heavy_horizontal", "category": "toolkit_glyph", "code_points": ["2501"] },
  { "name": "heavy_vertical", "category": "toolkit_glyph", "code_points": ["2503"] },
  { "name": "heavy_top_left", "category": "toolkit_glyph", "code_points": ["250F"] },
  { "name": "heavy_top_right", "category": "toolkit_glyph", "code_points": ["2513"] },
  { "name": "heavy_bottom_left", "category": "toolkit_glyph", "code_points": ["2517"] },
  { "name": "heavy_bottom_right", "category": "toolkit_glyph", "code_points": ["251B"] },
  { "name": "plain_emoji", "category": "emoji_consistent", "code_points": ["1F600"] },
  { "name": "family_zwj", "category": "emoji_consistent", "code_points": ["1F468", "200D", "1F469", "200D", "1F467"] },
  { "name": "family_first_person", "category": "portable_rewrite", "code_points": ["1F468"] },
  { "name": "regional_flag_us", "category": "emoji_consistent", "code_points": ["1F1FA", "1F1F8"] },
  { "name": "heart_vs16", "category": "emoji_split", "code_points": ["2764", "FE0F"] },
  { "name": "heart_plain", "category": "portable_rewrite", "code_points": ["2764"] },
  { "name": "thumbs_up_skin_tone", "category": "emoji_split", "code_points": ["1F44D", "1F3FD"] },
  { "name": "thumbs_up_plain", "category": "portable_rewrite", "code_points": ["1F44D"] },
  { "name": "rainbow_flag", "category": "emoji_split", "code_points": ["1F3F3", "FE0F", "200D", "1F308"] },
  { "name": "white_flag_base", "category": "portable_rewrite", "code_points": ["1F3F3"] },
  { "name": "zwsp", "category": "emoji_split", "code_points": ["200B"] }
]
```

In `rig/probe/src/widths.rs`, replace:

```rust
    sample("private_use_icon", "toolkit_glyph", "\u{E0B0}"),
```

with:

```rust
    sample("private_use_icon", "toolkit_glyph", "\u{E0B0}"),
    sample("block_eighth_2", "toolkit_glyph", "\u{258E}"),
    sample("block_eighth_5", "toolkit_glyph", "\u{258B}"),
    sample("block_eighth_7", "toolkit_glyph", "\u{2589}"),
    sample("block_lower_1", "toolkit_glyph", "\u{2581}"),
    sample("block_lower_2", "toolkit_glyph", "\u{2582}"),
    sample("block_lower_3", "toolkit_glyph", "\u{2583}"),
    sample("block_lower_4", "toolkit_glyph", "\u{2584}"),
    sample("block_lower_5", "toolkit_glyph", "\u{2585}"),
    sample("block_lower_6", "toolkit_glyph", "\u{2586}"),
    sample("block_lower_7", "toolkit_glyph", "\u{2587}"),
    sample("box_tee_down", "toolkit_glyph", "\u{252C}"),
    sample("box_top_right", "toolkit_glyph", "\u{2510}"),
    sample("box_cross", "toolkit_glyph", "\u{253C}"),
    sample("box_tee_left", "toolkit_glyph", "\u{2524}"),
    sample("box_tee_up", "toolkit_glyph", "\u{2534}"),
    sample("box_bottom_right", "toolkit_glyph", "\u{2518}"),
    sample("em_dash", "toolkit_glyph", "\u{2014}"),
    sample("bullet", "toolkit_glyph", "\u{2022}"),
    sample("pointer_triangle_down", "toolkit_glyph", "\u{25BE}"),
    sample("heavy_horizontal", "toolkit_glyph", "\u{2501}"),
    sample("heavy_vertical", "toolkit_glyph", "\u{2503}"),
    sample("heavy_top_left", "toolkit_glyph", "\u{250F}"),
    sample("heavy_top_right", "toolkit_glyph", "\u{2513}"),
    sample("heavy_bottom_left", "toolkit_glyph", "\u{2517}"),
    sample("heavy_bottom_right", "toolkit_glyph", "\u{251B}"),
```

In `rig/probe/src/widths.rs`, replace:

```rust
    ),
    sample("regional_flag_us", "emoji_consistent", "\u{1F1FA}\u{1F1F8}"),
```

with:

```rust
    ),
    sample("family_first_person", "portable_rewrite", "\u{1F468}"),
    sample("regional_flag_us", "emoji_consistent", "\u{1F1FA}\u{1F1F8}"),
```

In `rig/xterm/src/expected_normalize.mjs`, replace:

```js
 * across terminal runners into a host-portable capability baseline object.
 */

const TOOLKIT_GLYPH_SAMPLE_ORDER = [
  'ellipsis', 'middle_dot', 'chevron', 'pointer_triangle',
  'box_horizontal', 'box_vertical', 'box_top_left', 'box_tee_right', 'box_bottom_left',
  'block_eighth_1', 'block_eighth_3', 'block_eighth_4', 'block_eighth_6', 'block_full',
  'braille_dot_1', 'braille_full', 'private_use_icon',
];

const CANONICAL_WIDTH_SAMPLE_ORDER = Object.freeze([
  'ascii_a', 'precomposed_acute', 'combining_acute',
  'cjk_han', 'hangul_syllable', 'fullwidth_latin_a',
  ...TOOLKIT_GLYPH_SAMPLE_ORDER,
  'plain_emoji', 'family_zwj', 'regional_flag_us',
  'heart_vs16', 'heart_plain', 'thumbs_up_skin_tone', 'thumbs_up_plain',
  'rainbow_flag', 'white_flag_base', 'zwsp',
]);

const TOOLKIT_GLYPH_NAMES = new Set(TOOLKIT_GLYPH_SAMPLE_ORDER);
```

with:

```js
 * across terminal runners into a host-portable capability baseline object. The
 * width samples, their order and which of them are toolkit glyphs come from
 * rig/width-samples.json.
 */

import fs from 'node:fs';

const WIDTH_SAMPLES = JSON.parse(
  fs.readFileSync(new URL('../../width-samples.json', import.meta.url), 'utf8'),
);

const CANONICAL_WIDTH_SAMPLE_ORDER = Object.freeze(WIDTH_SAMPLES.map(({ name }) => name));

const TOOLKIT_GLYPH_NAMES = new Set(
  WIDTH_SAMPLES.filter(({ category }) => category === 'toolkit_glyph').map(({ name }) => name),
);
```

- [ ] **Step 4: Run it again**

Run: `cargo test -p rig-probe --lib widths`

Expected: PASS, 6 tests.

- [ ] **Step 5: See that the recorded answers are incomplete**

Run: `cargo test -p rig-checks --test expected_baselines`

Expected: FAIL with `left: 33` and `right: 59`, 3 passed and 1 failed.

- [ ] **Step 6: Write the width each new sample must have**

One cell for a glyph and two for the first person. What was recorded before
stays. The runs below compare against these files, so nothing here is taken on
trust.

Run:

```sh
node --input-type=module -e '
  import fs from "node:fs";
  const samples = JSON.parse(fs.readFileSync("rig/width-samples.json", "utf8"));
  for (const fileName of fs.readdirSync("rig/expected")) {
    const filePath = `rig/expected/${fileName}`;
    const baseline = JSON.parse(fs.readFileSync(filePath, "utf8"));
    const recorded = baseline.widths.samples;
    baseline.widths.samples = Object.fromEntries(samples.map(({ name, category }) =>
      [name, recorded[name] ?? (category === "toolkit_glyph" ? 1 : 2)]));
    fs.writeFileSync(filePath, `${JSON.stringify(baseline, null, 2)}\n`);
  }
'
git --no-pager diff --stat -- rig/expected
```

Expected: 13 files changed, 338 insertions, no deletion.

- [ ] **Step 7: Run the tests of the recorded answers**

```sh
cargo test -p rig-checks --test expected_baselines
node --test rig/xterm/test/expected.test.mjs
```

Expected: PASS, 4 tests and 10 tests.

- [ ] **Step 8: Commit**

```sh
git add rig/width-samples.json rig/probe/src/widths.rs \
  rig/xterm/src/expected_normalize.mjs rig/expected
git commit -m "test(rig): measure every glyph the toolkit will draw"
```

- [ ] **Step 9: Measure in xterm.js and tmux on macOS**

Run Steps 9 to 13 in one dedicated Bash shell. Keep its stderr with the reports.
Stop on a failed command so a later match cannot mask it. Archive any
previous `target/width-run` directory before starting another series.

```sh
set -eo pipefail
mkdir -p target
mkdir target/width-run
test -z "$(git status --porcelain)"
exec 2> >(tee target/width-run/diagnostics.log >&2)
git rev-parse HEAD > target/width-run/revision
compare_width_report() { node rig/xterm/src/expected_compare.mjs "target/width-run/$1" "rig/expected/$1"; }

./rig/xterm/run.sh capability_probe > target/width-run/xterm-macos.json
compare_width_report xterm-macos.json
for tmux_mode in stock full; do
  report="xterm-tmux-$tmux_mode-macos.json"
  ./rig/xterm/run-tmux.sh "$tmux_mode" capability_probe > "target/width-run/$report"
  compare_width_report "$report"
done
```

Expected: three lines that start with `✅ Baseline matched`.

A line with `❌` names the field that differs. What to do depends on it, here
and in the next steps:

| What differs | What to do |
| --- | --- |
| `widths.samples` of a glyph | That glyph is not drawn. Remove its line from `WIDTH_SAMPLES` in `rig/probe/src/widths.rs` and from `rig/width-samples.json`, run Step 6 again, leave it out of the list of Task 7 and of the finding in `docs/terminals.md`, and change the table in the [widgets spec](../specs/avandar-tui-widgets.md#pending-proof-one-measuring-run) and the glyph table of the crate that draws it to the glyph in the last column. Commit the correction and repeat all thirteen comparisons on the revised corpus. |
| `family_first_person` | Stop and report. Rule P2 of portable text rests on it, and this slice does not land without a change to the spec. |
| Missing color or drag evidence, a runner error or another difference | Preserve the first failure. Compare with the unmodified base to isolate the cause, record ATK-30 or ATK-32 evidence when applicable and report anything unresolved. Do not infer a version difference from a second failure, relax a baseline or count an incomplete run. Continue independent work only. |

- [ ] **Step 10: Measure in the Linux container**

Run, in the same shell:

```sh
./rig/linux/run.sh ./rig/xterm/run.sh capability_probe > target/width-run/xterm-linux.json
compare_width_report xterm-linux.json
for tmux_mode in stock full; do
  report="xterm-tmux-$tmux_mode-linux.json"
  ./rig/linux/run.sh ./rig/xterm/run-tmux.sh "$tmux_mode" capability_probe > "target/width-run/$report"
  compare_width_report "$report"
done
```

Expected: three lines that start with `✅ Baseline matched`.

- [ ] **Step 11: Measure in Orca**

Run in background Orca terminals. The runner writes JSON lines for its default `batch` scenario.

```sh
./rig/orca/run.sh capability_probe > target/width-run/orca.json
compare_width_report orca.json
./rig/orca/run.sh --tmux full capability_probe > target/width-run/orca-tmux.json
compare_width_report orca-tmux.json
```

Expected: two lines that start with `✅ Baseline matched`.

- [ ] **Step 12: Measure in iTerm2**

Run, where the virtual machine of [layer 6](../testing.md) is set up:

```sh
./rig/iterm2/run.sh capability_probe > target/width-run/iterm2.json
compare_width_report iterm2.json
./rig/iterm2/run.sh capability_probe --tmux stock > target/width-run/iterm2-tmux-stock.json
compare_width_report iterm2-tmux-stock.json
./rig/iterm2/run.sh capability_probe --tmux full > target/width-run/iterm2-tmux-full.json
compare_width_report iterm2-tmux-full.json
./rig/iterm2/run.sh capability_probe --tmux cc-full > target/width-run/iterm2-tmux-cc.json
compare_width_report iterm2-tmux-cc.json
```

Expected: four lines that start with `✅ Baseline matched`.

- [ ] **Step 13: Measure on Windows**

In the Windows job's `xterm.js harness` step, `run_labs.mjs` runs the probe
descriptor and compares its output with `rig/expected/xterm-windows.json`.
Wait for CI on the measurement commit before reading the Windows job.

```sh
width_commit="$(cat target/width-run/revision)"
test "$(git rev-parse HEAD)" = "$width_commit" || exit 1
git push -u origin HEAD || exit 1
while true; do
  width_run="$(gh run list --workflow ci.yml --event push \
    --branch "$(git branch --show-current)" --commit "$width_commit" \
    --limit 1 --json databaseId --jq '.[0].databaseId // empty')" || exit 1
  test -n "$width_run" && break
  sleep 2
done
./rig/windows/run.sh --run-id "$width_run" --wait > target/width-run/windows.json
python3 - "$width_commit" <<'PY'
import json
import sys
from pathlib import Path

summary = json.loads(Path("target/width-run/windows.json").read_text())
if summary["head_sha"] != sys.argv[1]:
    sys.exit("Windows measured another revision")
for job in summary["windows_jobs"]:
    log = Path(job["log_path"]).read_text()
    if "==> capability_probe all (windows, tmux none)" not in log or "✅ capability_probe" not in log:
        sys.exit("Missing Windows probe evidence")
PY
```

Require the Windows job and probe to pass on `width_commit`. If the log
is missing, retrieve the same job log before crediting the run.
The measurement is complete only when all thirteen comparisons pass.
Other tasks can proceed while CI runs. Keep the measurement commit
reachable until the Windows evidence is recorded.

### Task 2: The crate and its error type

**Files:**

- Create: `crates/avandar-tui-widgets/Cargo.toml`, `src/lib.rs`,
  `src/error.rs`, `src/error/tests.rs`
- Modify: `Cargo.toml`, `Cargo.lock`

- [ ] **Step 1: Write the crate and the failing test**

In `Cargo.toml`, replace:

```toml
ratatui-mouse = { path = "crates/ratatui-mouse", version = "0.1.0" }
```

with:

```toml
ratatui-mouse = { path = "crates/ratatui-mouse", version = "0.1.0" }
# The style module of this crate is what charts, document and pty share.
avandar-tui-widgets = { path = "crates/avandar-tui-widgets", version = "0.1.0" }
```

Create `crates/avandar-tui-widgets/Cargo.toml`:

```toml
[package]
name = "avandar-tui-widgets"
description = "Theme roles, text width, wrapping and other parts for terminal apps built with ratatui."
readme = "README.md"
keywords = ["ratatui", "tui", "terminal", "widgets", "theme"]
categories = ["command-line-interface"]
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true
repository.workspace = true
homepage.workspace = true
authors.workspace = true
# This test reads the measurements in rig/, which the package does not have.
exclude = ["tests/measured_glyphs.rs"]

[package.metadata.docs.rs]
all-features = true
rustdoc-args = ["--cfg", "docsrs"]

[features]
default = []

[dependencies]
ratatui.workspace = true
# Key events, for the parts that take keys.
crossterm.workspace = true
unicode-segmentation.workspace = true

[lints]
workspace = true
```

Create `crates/avandar-tui-widgets/src/lib.rs`:

```rust
//! Parts for terminal apps built with [ratatui](https://ratatui.rs).
//!
//! Each part is something an app calls. None of them owns the event loop, the
//! terminal or the app's state, and none of them starts a thread.

#![cfg_attr(docsrs, feature(doc_cfg))]

mod error;

pub use error::WidgetsError;
```

Create `crates/avandar-tui-widgets/src/error/tests.rs`:

```rust
//! Tests for the error sentences and causes.

use super::*;

#[test]
fn every_error_reads_as_one_sentence_without_typed_words() {
    let not_found = WidgetsError::CommandPathNotFound { num_words_found: 2 };
    assert_eq!(
        not_found.to_string(),
        "no command at this path: 2 of its words were found"
    );
    assert_eq!(
        WidgetsError::TabIdsExhausted.to_string(),
        "every tab id has been given out"
    );
    assert!(not_found.source().is_none());
}

#[test]
fn a_failed_walk_names_the_path_and_keeps_the_cause() {
    let error = WidgetsError::WalkFailed {
        path: PathBuf::from("notes/closed"),
        source: io::Error::from(io::ErrorKind::PermissionDenied),
    };
    assert_eq!(
        error.to_string(),
        format!("could not read {}", PathBuf::from("notes/closed").display())
    );
    let cause = error.source().expect("a cause");
    assert_eq!(cause.to_string(), "permission denied");
}
```

- [ ] **Step 2: Run it**

Run: `cargo test -p avandar-tui-widgets`

Expected: FAIL with ``error[E0583]: file not found for module `error` ``.

- [ ] **Step 3: Write the error type**

No family uses it yet. Its variants are fixed now, so that the enum is the same
with any set of features.

Create `crates/avandar-tui-widgets/src/error.rs`:

```rust
//! What can go wrong in this crate.

use std::error::Error;
use std::fmt;
use std::io;
use std::path::PathBuf;

#[cfg(test)]
mod tests;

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
        /// Why it could not be read.
        source: io::Error,
    },
}

impl fmt::Display for WidgetsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TabIdsExhausted => formatter.write_str("every tab id has been given out"),
            Self::CommandPathNotFound { num_words_found } => write!(
                formatter,
                "no command at this path: {num_words_found} of its words were found"
            ),
            Self::WalkFailed { path, .. } => {
                write!(formatter, "could not read {}", path.display())
            }
        }
    }
}

impl Error for WidgetsError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::WalkFailed { source, .. } => Some(source),
            Self::TabIdsExhausted | Self::CommandPathNotFound { .. } => None,
        }
    }
}
```

- [ ] **Step 4: Run it again**

Run: `cargo test -p avandar-tui-widgets`

Expected: PASS, 2 unit tests. Cargo added the new crate to `Cargo.lock` and
nothing else: read the diff.

- [ ] **Step 5: Commit**

```sh
git add Cargo.toml Cargo.lock crates/avandar-tui-widgets
git commit -m "feat(widgets): create the crate with its error type"
```

### Task 3: Theme, palettes and Oklab

**Files:**

- Create: `src/style/mod.rs`, `src/style/theme.rs`, `src/style/palette.rs`,
  `src/style/oklab.rs`, `src/style/theme/tests.rs`, `src/style/oklab/tests.rs`,
  `tests/app_theme.rs`, `tests/support/mod.rs`, `tests/support/themes.rs`, all
  in `crates/avandar-tui-widgets/`
- Modify: `crates/avandar-tui-widgets/src/lib.rs`

- [ ] **Step 1: Write the failing tests**

`tests/support/themes.rs` has the look of an app that changes two roles, and
the answers a terminal can give. Every later part of this crate is tested with
it.

In `crates/avandar-tui-widgets/src/lib.rs`, replace:

```rust
//! Parts for terminal apps built with [ratatui](https://ratatui.rs).
```

with:

```rust
//! Parts for terminal apps built with [ratatui](https://ratatui.rs).
//!
//! [`style`] has a theme of semantic roles, one way to measure text, and
//! wrapping and fitting that give the same rows in every terminal.
```

In `crates/avandar-tui-widgets/src/lib.rs`, replace:

```rust

pub use error::WidgetsError;
```

with:

```rust
pub mod style;

pub use error::WidgetsError;
pub use style::theme::{Palette, Role, Theme};
```

Create `crates/avandar-tui-widgets/src/style/mod.rs`:

```rust
//! How text looks and how much room it takes: a theme of semantic roles, one
//! measure of width, wrapping, fitting, and the glyphs every terminal draws in
//! one cell.
//!
//! Nothing here needs another module of the crate, and none of it reads or
//! writes the terminal.

pub mod oklab;
mod palette;
pub mod theme;

pub use oklab::{Oklab, shift_lightness};
pub use theme::{Paint, Palette, Role, Theme};
```

Create `crates/avandar-tui-widgets/src/style/oklab/tests.rs`:

```rust
//! Tests for the conversions and for moving a color's lightness.

use super::*;

fn lightness_of(color: Color) -> f64 {
    Oklab::from_color(color).expect("an RGB color").lightness
}

fn assert_near(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 0.001,
        "{actual} is not {expected}"
    );
}

#[test]
fn published_values_come_out() {
    let red = Oklab::from_color(Color::Rgb(255, 0, 0)).expect("an RGB color");
    assert_near(red.lightness, 0.628);
    assert_near(red.green_red, 0.225);
    assert_near(red.blue_yellow, 0.126);
    assert_near(lightness_of(Color::Rgb(0, 0, 0)), 0.0);
    assert_near(lightness_of(Color::Rgb(255, 255, 255)), 1.0);
}

#[test]
fn every_channel_value_survives_the_round_trip() {
    for channel in 0..=u8::MAX {
        for color in [
            Color::Rgb(channel, channel, channel),
            Color::Rgb(channel, 40, 200),
            Color::Rgb(250, channel, 3),
        ] {
            let lab = Oklab::from_color(color).expect("an RGB color");
            assert_eq!(lab.to_color(), color);
        }
    }
}

#[test]
fn colors_outside_the_screen_are_clamped() {
    let too_light = Oklab {
        lightness: 4.0,
        green_red: 0.0,
        blue_yellow: 0.0,
    };
    assert_eq!(too_light.to_color(), Color::Rgb(255, 255, 255));
    let too_dark = Oklab {
        lightness: -4.0,
        ..too_light
    };
    assert_eq!(too_dark.to_color(), Color::Rgb(0, 0, 0));
}

#[test]
fn a_shift_moves_the_lightness_by_the_amount() {
    let gray = Color::Rgb(0x28, 0x2C, 0x34);
    let lighter = shift_lightness(gray, 0.125);
    assert!((lightness_of(lighter) - lightness_of(gray) - 0.125).abs() < 0.005);
    let darker = shift_lightness(Color::Rgb(0xFA, 0xFA, 0xFA), -0.125);
    assert!(lightness_of(darker) < 0.87);
}

#[test]
fn a_shift_works_on_black_and_stops_at_white() {
    assert_ne!(
        shift_lightness(Color::Rgb(0, 0, 0), 0.125),
        Color::Rgb(0, 0, 0)
    );
    let white = Color::Rgb(255, 255, 255);
    assert_eq!(shift_lightness(white, 0.125), white);
}

#[test]
fn named_colors_are_the_terminals_business() {
    for color in [Color::Reset, Color::Blue, Color::Indexed(17)] {
        assert_eq!(Oklab::from_color(color), None);
        assert_eq!(shift_lightness(color, 0.5), color);
    }
}
```

Create `crates/avandar-tui-widgets/src/style/theme/tests.rs`:

```rust
//! Tests for the four palettes, the choice between them, and the selection.

use ratatui::style::Modifier;

use super::*;

const PALETTES: [Palette; 4] = [
    Palette::Dark,
    Palette::Light,
    Palette::Unknown,
    Palette::NoColor,
];

const PLAIN: Style = Style::new();
const BOLD: Style = PLAIN.add_modifier(Modifier::BOLD);
const DIM: Style = PLAIN.add_modifier(Modifier::DIM);
const REVERSED: Style = PLAIN.add_modifier(Modifier::REVERSED);

/// The table of `docs/widgets.md`: dark, light, unknown, no color.
const EXPECTED: [(Role, [Style; 4]); 11] = [
    (
        Role::Heading,
        [
            BOLD.fg(Color::LightMagenta),
            BOLD.fg(Color::Magenta),
            BOLD.fg(Color::Magenta),
            BOLD,
        ],
    ),
    (
        Role::Accent,
        [
            PLAIN.fg(Color::LightCyan),
            PLAIN.fg(Color::Blue),
            PLAIN.fg(Color::Cyan),
            PLAIN,
        ],
    ),
    (Role::Value, [PLAIN.fg(Color::White), BOLD, BOLD, BOLD]),
    (Role::Selected, [REVERSED; 4]),
    (
        Role::Muted,
        [
            PLAIN.fg(Color::DarkGray),
            PLAIN.fg(Color::DarkGray),
            DIM,
            DIM,
        ],
    ),
    (
        Role::Faint,
        [DIM.fg(Color::DarkGray), DIM.fg(Color::DarkGray), DIM, DIM],
    ),
    (
        Role::Success,
        [
            PLAIN.fg(Color::LightGreen),
            PLAIN.fg(Color::Green),
            PLAIN.fg(Color::Green),
            PLAIN,
        ],
    ),
    (
        Role::Warning,
        [
            PLAIN.fg(Color::LightYellow),
            PLAIN.fg(Color::Yellow),
            PLAIN.fg(Color::Yellow),
            BOLD,
        ],
    ),
    (
        Role::Error,
        [
            PLAIN.fg(Color::LightRed),
            PLAIN.fg(Color::Red),
            PLAIN.fg(Color::Red),
            BOLD,
        ],
    ),
    (
        Role::Info,
        [
            PLAIN.fg(Color::LightBlue),
            PLAIN.fg(Color::Cyan),
            PLAIN.fg(Color::Cyan),
            PLAIN,
        ],
    ),
    (
        Role::Prompt,
        [
            BOLD.fg(Color::LightCyan),
            BOLD.fg(Color::Blue),
            BOLD.fg(Color::Cyan),
            BOLD,
        ],
    ),
];

#[test]
fn every_role_has_its_style_in_every_palette() {
    let roles: Vec<Role> = EXPECTED.iter().map(|(role, _)| *role).collect();
    assert_eq!(roles, Role::ALL);
    for (role, styles) in EXPECTED {
        for (palette, style) in PALETTES.into_iter().zip(styles) {
            let theme = Theme::from_palette(palette);
            assert_eq!(theme.palette(), palette);
            assert_eq!(theme.style(role), style, "{role:?} in {palette:?}");
        }
    }
}

#[test]
fn the_unknown_palette_reads_on_any_background() {
    let theme = Theme::from_palette(Palette::Unknown);
    let readable = [
        Color::Red,
        Color::Green,
        Color::Yellow,
        Color::Magenta,
        Color::Cyan,
    ];
    for role in Role::ALL {
        let style = theme.style(*role);
        assert_eq!(style.bg, None);
        assert!(style.fg.is_none_or(|color| readable.contains(&color)));
    }
}

#[test]
fn no_role_has_a_color_when_color_is_disabled() {
    for background in [
        None,
        Some(Color::Rgb(0, 0, 0)),
        Some(Color::Rgb(9, 99, 255)),
    ] {
        let theme = Theme::from_background(background, true);
        assert_eq!(theme, Theme::from_palette(Palette::NoColor));
        for role in Role::ALL {
            let style = theme.selected_over(theme.style(*role));
            assert_eq!((style.fg, style.bg), (None, None));
        }
    }
}

#[test]
fn a_background_without_channels_gives_the_unknown_palette() {
    for background in [None, Some(Color::Reset), Some(Color::Black)] {
        assert_eq!(
            Theme::from_background(background, false),
            Theme::from_palette(Palette::Unknown)
        );
    }
}

#[test]
fn the_choice_turns_at_a_luminance_of_0_179() {
    let palette_of =
        |gray| Theme::from_background(Some(Color::Rgb(gray, gray, gray)), false).palette();
    assert!(relative_luminance(0x75, 0x75, 0x75) < DARK_LUMINANCE_LIMIT);
    assert!(relative_luminance(0x76, 0x76, 0x76) > DARK_LUMINANCE_LIMIT);
    assert_eq!(palette_of(0x75), Palette::Dark);
    assert_eq!(palette_of(0x76), Palette::Light);
    assert_eq!(palette_of(0), Palette::Dark);
    assert_eq!(palette_of(255), Palette::Light);
}

#[test]
fn the_band_is_a_background_moved_toward_the_text() {
    let brightness = |color| {
        let Color::Rgb(red, green, blue) = color else {
            panic!("{color:?} has no channels");
        };
        u32::from(red) + u32::from(green) + u32::from(blue)
    };
    for (background, is_dark) in [
        (Color::Rgb(0, 0, 0), true),
        (Color::Rgb(0x28, 0x2C, 0x34), true),
        (Color::Rgb(0xFA, 0xFA, 0xFA), false),
        (Color::Rgb(255, 255, 255), false),
    ] {
        let theme = Theme::from_background(Some(background), false);
        let selected = theme.style(Role::Selected);
        let band = selected.bg.expect("a band");
        assert_eq!(selected, Style::new().bg(band));
        assert_eq!(brightness(band) > brightness(background), is_dark);
        assert_ne!(band, background);
    }
}

#[test]
fn a_selected_row_keeps_its_text_color() {
    let base = Style::new()
        .fg(Color::LightRed)
        .add_modifier(Modifier::BOLD);
    let band_theme = Theme::from_background(Some(Color::Rgb(0, 0, 0)), false);
    let on_band = band_theme.selected_over(base);
    assert_eq!(on_band.fg, base.fg);
    assert_eq!(on_band.bg, band_theme.style(Role::Selected).bg);
    assert_eq!(on_band.add_modifier, Modifier::BOLD);

    let reversed = Theme::from_palette(Palette::Dark).selected_over(base);
    assert_eq!(reversed, base.add_modifier(Modifier::REVERSED));
}

#[test]
fn a_replaced_role_is_the_only_one_that_changes() {
    let own = Style::new().fg(Color::White).add_modifier(Modifier::BOLD);
    for palette in PALETTES {
        let plain = Theme::from_palette(palette);
        let changed = plain.with_role(Role::Selected, own);
        for role in Role::ALL {
            let expected = if *role == Role::Selected {
                own
            } else {
                plain.style(*role)
            };
            assert_eq!(changed.style(*role), expected);
        }
        let row = Style::new().fg(Color::Green);
        assert_eq!(changed.selected_over(row), own);
    }
}

#[test]
fn a_paint_is_a_role_or_the_apps_own_style() {
    let theme = Theme::from_palette(Palette::Light);
    let own = Style::new().fg(Color::Indexed(208));
    assert_eq!(
        Paint::from(Role::Error).to_style(&theme),
        theme.style(Role::Error)
    );
    assert_eq!(Paint::from(own).to_style(&theme), own);
}
```

Create `crates/avandar-tui-widgets/tests/app_theme.rs`:

```rust
//! An app with a look of its own keeps it when the terminal answers late, in
//! the palette it was made for and in no other.

mod support;

use avandar_tui_widgets::style::theme::Paint;
use avandar_tui_widgets::{Palette, Role, Theme};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;

use support::themes::{ANSWERS, create_app_theme};

/// The look the app asked for, or the shared one.
const fn expected_style(plain: &Theme, role: Role) -> Style {
    let bold = Style::new().add_modifier(Modifier::BOLD);
    match (plain.palette(), role) {
        (Palette::Dark, Role::Selected) => bold.fg(Color::White),
        (Palette::Dark, Role::Warning) => bold.fg(Color::LightYellow),
        _ => plain.style(role),
    }
}

/// One letter in each way a part can use a role.
fn create_role_line(theme: &Theme, role: Role) -> Line<'static> {
    let style = theme.style(role);
    Line::from(vec![
        Span::styled("s", style),
        Span::styled("p", Paint::from(role).to_style(theme)),
        Span::styled("o", theme.selected_over(style)),
        Span::styled("a", Paint::from(style).to_style(theme)),
    ])
}

#[test]
fn every_role_keeps_its_look_through_every_answer() {
    let mut palettes = Vec::new();
    for (background, is_color_disabled, palette) in ANSWERS {
        let theme = create_app_theme(background, is_color_disabled);
        let plain = Theme::from_background(background, is_color_disabled);
        assert_eq!(theme.palette(), palette);
        palettes.push(palette);
        for &role in Role::ALL {
            let style = expected_style(&plain, role);
            let selected = style.patch(expected_style(&plain, Role::Selected));
            let line = create_role_line(&theme, role);
            let styles: Vec<Style> = line.iter().map(|span| span.style).collect();
            assert_eq!(styles, [style, style, selected, style], "{role:?}");
            assert_cells_have_styles(line, &styles);
        }
    }
    assert_eq!(palettes.len(), 4);
}

/// Draws `line` and compares each cell with the style of its letter.
fn assert_cells_have_styles(line: Line<'_>, styles: &[Style]) {
    let area = Rect::new(0, 0, 4, 1);
    let mut buffer = Buffer::empty(area);
    line.render(area, &mut buffer);
    for (cell, style) in buffer.content().iter().zip(styles) {
        assert_eq!(cell.fg, style.fg.unwrap_or(Color::Reset));
        assert_eq!(cell.bg, style.bg.unwrap_or(Color::Reset));
        assert_eq!(cell.modifier, style.add_modifier);
    }
}
```

Create `crates/avandar-tui-widgets/tests/support/mod.rs`:

```rust
//! What several integration tests share.

pub mod themes;
```

Create `crates/avandar-tui-widgets/tests/support/themes.rs`:

```rust
//! The themes of an invented app that keeps a look of its own.

use avandar_tui_widgets::{Palette, Role, Theme};
use ratatui::style::{Color, Modifier, Style};

/// What a terminal may answer, whether color is disabled, and the palette that
/// follows.
pub const ANSWERS: [(Option<Color>, bool, Palette); 4] = [
    (None, false, Palette::Unknown),
    (Some(Color::Rgb(0x28, 0x2C, 0x34)), false, Palette::Dark),
    (Some(Color::Rgb(0xFA, 0xFA, 0xFA)), false, Palette::Light),
    (Some(Color::Rgb(0x28, 0x2C, 0x34)), true, Palette::NoColor),
];

/// The only place this app makes a theme: at start, and again when the
/// terminal answers later.
pub fn create_app_theme(background: Option<Color>, is_color_disabled: bool) -> Theme {
    let theme = Theme::from_background(background, is_color_disabled);
    if theme.palette() != Palette::Dark {
        return theme;
    }
    let bold = Style::new().add_modifier(Modifier::BOLD);
    theme
        .with_role(Role::Selected, bold.fg(Color::White))
        .with_role(Role::Warning, bold.fg(Color::LightYellow))
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets`

Expected: FAIL with `error[E0583]: file not found for module` for `oklab`,
`palette` and `theme`.

- [ ] **Step 3: Write the three modules**

Create `crates/avandar-tui-widgets/src/style/oklab.rs`:

```rust
//! Colors by how light they look, so that one step makes any color lighter or
//! darker by the same visible amount.

use ratatui::style::Color;

#[cfg(test)]
mod tests;

type Matrix = [[f64; 3]; 3];

/// Linear sRGB to the cone responses Oklab is built on.
const RGB_TO_CONES: Matrix = [
    [0.412_221_470_8, 0.536_332_536_3, 0.051_445_994_1],
    [0.211_903_498_2, 0.680_699_545_1, 0.107_396_956_6],
    [0.088_302_461_9, 0.281_718_837_6, 0.629_978_700_5],
];

/// The cube roots of the cone responses to Oklab.
const CONES_TO_LAB: Matrix = [
    [0.210_454_255_3, 0.793_617_785_0, -0.004_072_046_8],
    [1.977_998_495_1, -2.428_592_205_0, 0.450_593_709_9],
    [0.025_904_037_1, 0.782_771_766_2, -0.808_675_766_0],
];

/// Oklab to the cube roots of the cone responses.
const LAB_TO_CONES: Matrix = [
    [1.0, 0.396_337_777_4, 0.215_803_757_3],
    [1.0, -0.105_561_345_8, -0.063_854_172_8],
    [1.0, -0.089_484_177_5, -1.291_485_548_0],
];

/// The cone responses to linear sRGB.
const CONES_TO_RGB: Matrix = [
    [4.076_741_662_1, -3.307_711_591_3, 0.230_969_929_2],
    [-1.268_438_004_6, 2.609_757_401_1, -0.341_319_396_5],
    [-0.004_196_086_3, -0.703_418_614_7, 1.707_614_701_0],
];

/// A color by how light it looks, and two axes for its hue.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Oklab {
    /// 0.0 is black, 1.0 is white.
    pub lightness: f64,
    /// Negative is green, positive is red.
    pub green_red: f64,
    /// Negative is blue, positive is yellow.
    pub blue_yellow: f64,
}

impl Oklab {
    /// `None` when `color` is not `Color::Rgb`, since the terminal decides
    /// what a named color looks like.
    #[must_use]
    pub fn from_color(color: Color) -> Option<Self> {
        let Color::Rgb(red, green, blue) = color else {
            return None;
        };
        let cones = multiply(RGB_TO_CONES, [red, green, blue].map(channel_to_linear));
        let [lightness, green_red, blue_yellow] = multiply(CONES_TO_LAB, cones.map(f64::cbrt));
        Some(Self {
            lightness,
            green_red,
            blue_yellow,
        })
    }

    /// The nearest `Color::Rgb`, each channel clamped.
    #[must_use]
    pub fn to_color(self) -> Color {
        let lab = [self.lightness, self.green_red, self.blue_yellow];
        let cones = multiply(LAB_TO_CONES, lab).map(|root| root.powi(3));
        let [red, green, blue] = multiply(CONES_TO_RGB, cones).map(linear_to_channel);
        Color::Rgb(red, green, blue)
    }
}

/// `color` moved by `amount` of lightness: positive is lighter. Any color but
/// `Color::Rgb` is returned unchanged.
#[must_use]
pub fn shift_lightness(color: Color, amount: f64) -> Color {
    Oklab::from_color(color).map_or(color, |lab| {
        let lightness = (lab.lightness + amount).clamp(0.0, 1.0);
        Oklab { lightness, ..lab }.to_color()
    })
}

/// An sRGB channel as an amount of light, from 0.0 to 1.0.
pub(super) fn channel_to_linear(channel: u8) -> f64 {
    let encoded = f64::from(channel) / 255.0;
    if encoded <= 0.040_45 {
        encoded / 12.92
    } else {
        ((encoded + 0.055) / 1.055).powf(2.4)
    }
}

/// The channel nearest to an amount of light. Amounts no screen can show are
/// clamped.
fn linear_to_channel(linear: f64) -> u8 {
    let encoded = if linear <= 0.003_130_8 {
        linear * 12.92
    } else {
        linear.powf(1.0 / 2.4).mul_add(1.055, -0.055)
    };
    let target = encoded * 255.0;
    (0..u8::MAX)
        .find(|&channel| target < f64::from(channel) + 0.5)
        .unwrap_or(u8::MAX)
}

fn multiply(matrix: Matrix, vector: [f64; 3]) -> [f64; 3] {
    matrix.map(|row| {
        row.iter()
            .zip(vector)
            .map(|(weight, value)| weight * value)
            .sum()
    })
}
```

Create `crates/avandar-tui-widgets/src/style/palette.rs`:

```rust
//! The style of every role in the four palettes. Data only: `theme` decides
//! which palette is used.

use ratatui::style::{Color, Modifier, Style};

use super::theme::Palette;

/// One style per role, in the order of `Role::ALL`.
pub(super) type RoleStyles = [Style; 11];

const PLAIN: Style = Style::new();
const BOLD: Style = PLAIN.add_modifier(Modifier::BOLD);
const DIM: Style = PLAIN.add_modifier(Modifier::DIM);
const REVERSED: Style = PLAIN.add_modifier(Modifier::REVERSED);

const DARK: RoleStyles = [
    BOLD.fg(Color::LightMagenta),
    PLAIN.fg(Color::LightCyan),
    PLAIN.fg(Color::White),
    REVERSED,
    PLAIN.fg(Color::DarkGray),
    DIM.fg(Color::DarkGray),
    PLAIN.fg(Color::LightGreen),
    PLAIN.fg(Color::LightYellow),
    PLAIN.fg(Color::LightRed),
    PLAIN.fg(Color::LightBlue),
    BOLD.fg(Color::LightCyan),
];

const LIGHT: RoleStyles = [
    BOLD.fg(Color::Magenta),
    PLAIN.fg(Color::Blue),
    BOLD,
    REVERSED,
    PLAIN.fg(Color::DarkGray),
    DIM.fg(Color::DarkGray),
    PLAIN.fg(Color::Green),
    PLAIN.fg(Color::Yellow),
    PLAIN.fg(Color::Red),
    PLAIN.fg(Color::Cyan),
    BOLD.fg(Color::Blue),
];

/// Reads on a dark and on a light background, so it has no black, no white, no
/// bright color and no blue.
const UNKNOWN: RoleStyles = [
    BOLD.fg(Color::Magenta),
    PLAIN.fg(Color::Cyan),
    BOLD,
    REVERSED,
    DIM,
    DIM,
    PLAIN.fg(Color::Green),
    PLAIN.fg(Color::Yellow),
    PLAIN.fg(Color::Red),
    PLAIN.fg(Color::Cyan),
    BOLD.fg(Color::Cyan),
];

const NO_COLOR: RoleStyles = [
    BOLD, PLAIN, BOLD, REVERSED, DIM, DIM, PLAIN, BOLD, BOLD, PLAIN, BOLD,
];

/// The styles of `palette`, before the terminal's background is known.
pub(super) const fn role_styles_from_palette(palette: Palette) -> RoleStyles {
    match palette {
        Palette::Dark => DARK,
        Palette::Light => LIGHT,
        Palette::Unknown => UNKNOWN,
        Palette::NoColor => NO_COLOR,
    }
}
```

Create `crates/avandar-tui-widgets/src/style/theme.rs`:

```rust
//! Semantic roles and the theme that gives each of them a style.
//!
//! Parts ask for a [`Role`] and never name a color. The app makes one
//! [`Theme`] from what the terminal says about its background, and makes
//! another when a late answer arrives.
//!
//! ```
//! use avandar_tui_widgets::{Palette, Role, Theme};
//! use ratatui::style::Color;
//!
//! // Nothing is known yet, so the palette reads on any background.
//! let mut theme = Theme::from_background(None, false);
//! assert_eq!(theme.palette(), Palette::Unknown);
//!
//! // The terminal answered.
//! theme = Theme::from_background(Some(Color::Rgb(0x28, 0x2C, 0x34)), false);
//! assert_eq!(theme.palette(), Palette::Dark);
//! assert_eq!(theme.style(Role::Success).fg, Some(Color::LightGreen));
//! ```

use ratatui::style::{Color, Style};

use super::oklab::{channel_to_linear, shift_lightness};
use super::palette::{RoleStyles, role_styles_from_palette};

#[cfg(test)]
mod tests;

/// Backgrounds with a relative luminance below this are dark: black and white
/// text read equally well on it.
const DARK_LUMINANCE_LIMIT: f64 = 0.179;

/// How far the band behind a selected row is from the background, in Oklab
/// lightness.
const BAND_LIGHTNESS_STEP: f64 = 0.125;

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
    /// Something went well.
    Success,
    /// Something needs attention.
    Warning,
    /// Something failed.
    Error,
    /// A neutral notice.
    Info,
    /// A question waiting on an answer.
    Prompt,
}

impl Role {
    /// Every role, in the order above.
    pub const ALL: &'static [Self] = &[
        Self::Heading,
        Self::Accent,
        Self::Value,
        Self::Selected,
        Self::Muted,
        Self::Faint,
        Self::Success,
        Self::Warning,
        Self::Error,
        Self::Info,
        Self::Prompt,
    ];
}

/// Which set of colors a theme uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Palette {
    /// For a dark background.
    Dark,
    /// For a light background.
    Light,
    /// The terminal did not say what its background is.
    Unknown,
    /// Modifiers only.
    NoColor,
}

/// A style for every role.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    palette: Palette,
    styles: RoleStyles,
}

impl Theme {
    /// A theme for a palette the app chose itself. Selected rows are
    /// reversed, since no background color is known.
    #[must_use]
    pub const fn from_palette(palette: Palette) -> Self {
        Self {
            palette,
            styles: role_styles_from_palette(palette),
        }
    }

    /// The theme for what the terminal answered. `None`, or a color that is
    /// not `Color::Rgb`, gives the unknown palette. `is_color_disabled` wins
    /// over any color.
    #[must_use]
    pub fn from_background(background: Option<Color>, is_color_disabled: bool) -> Self {
        if is_color_disabled {
            return Self::from_palette(Palette::NoColor);
        }
        let Some(color @ Color::Rgb(red, green, blue)) = background else {
            return Self::from_palette(Palette::Unknown);
        };
        let (palette, step) = if relative_luminance(red, green, blue) < DARK_LUMINANCE_LIMIT {
            (Palette::Dark, BAND_LIGHTNESS_STEP)
        } else {
            (Palette::Light, -BAND_LIGHTNESS_STEP)
        };
        let band = Style::new().bg(shift_lightness(color, step));
        Self::from_palette(palette).with_role(Role::Selected, band)
    }

    /// The palette the theme was made with.
    #[must_use]
    pub const fn palette(&self) -> Palette {
        self.palette
    }

    /// How text of this role looks.
    #[must_use]
    pub const fn style(&self, role: Role) -> Style {
        self.styles[role as usize]
    }

    /// `base` as it looks on a selected row, keeping its own text color
    /// unless the app gave `Role::Selected` one.
    #[must_use]
    pub fn selected_over(&self, base: Style) -> Style {
        base.patch(self.style(Role::Selected))
    }

    /// This theme with one role drawn differently. Every theme starts without
    /// such changes, so an app makes them again with each theme it builds.
    #[must_use]
    pub const fn with_role(mut self, role: Role, style: Style) -> Self {
        self.styles[role as usize] = style;
        self
    }
}

/// Where a piece of a part gets its style: a role of the theme, or a style
/// the app made, for apps with roles of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paint {
    /// The theme's style for this role.
    Role(Role),
    /// This style, whatever the theme is.
    Style(Style),
}

impl Paint {
    /// The style to draw with.
    #[must_use]
    pub const fn to_style(self, theme: &Theme) -> Style {
        match self {
            Self::Role(role) => theme.style(role),
            Self::Style(style) => style,
        }
    }
}

impl From<Role> for Paint {
    fn from(role: Role) -> Self {
        Self::Role(role)
    }
}

impl From<Style> for Paint {
    fn from(style: Style) -> Self {
        Self::Style(style)
    }
}

/// The relative luminance WCAG defines, from 0.0 to 1.0.
fn relative_luminance(red: u8, green: u8, blue: u8) -> f64 {
    let weights = [0.2126, 0.7152, 0.0722];
    [red, green, blue]
        .map(channel_to_linear)
        .iter()
        .zip(weights)
        .map(|(light, weight)| light * weight)
        .sum()
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets`

Expected: PASS, 17 unit tests, 1 in `app_theme` and 1 doc test.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): add the theme, its palettes and Oklab"
```

### Task 4: Width and portable text

**Files:**

- Create: `src/style/width.rs`, `src/style/portable.rs`,
  `src/style/precompose.rs`, `src/style/width/tests.rs`, `src/style/corpus.rs`,
  `tests/precompose.rs`, all in `crates/avandar-tui-widgets/`
- Modify: `Cargo.toml`, `Cargo.lock`, `crates/avandar-tui-widgets/Cargo.toml`,
  `src/style/mod.rs`

- [ ] **Step 1: Write the failing tests**

`corpus.rs` holds the texts that are hard to measure. The tests of width,
wrapping and fitting all run over it. `tests/precompose.rs` derives the table of
accents from the Unicode data, so the table cannot be wrong or incomplete.

In `Cargo.toml`, replace:

```toml
serde_json = "1"
```

with:

```toml
serde_json = "1"
# Test-only: the Unicode data the widgets crate's table of accents is checked with.
unicode-normalization = "0.1"
```

In `crates/avandar-tui-widgets/Cargo.toml`, replace:

```toml

[lints]
```

with:

```toml

[dev-dependencies]
unicode-normalization.workspace = true

[lints]
```

In `crates/avandar-tui-widgets/src/style/mod.rs`, replace:

```rust
pub mod oklab;
mod palette;
pub mod theme;
```

with:

```rust
#[cfg(test)]
mod corpus;
pub mod oklab;
mod palette;
mod portable;
mod precompose;
pub mod theme;
pub mod width;
```

In `crates/avandar-tui-widgets/src/style/mod.rs`, replace:

```rust
pub use theme::{Paint, Palette, Role, Theme};
```

with:

```rust
pub use theme::{Paint, Palette, Role, Theme};
pub use width::{WidthLimit, cell_width, line_to_portable, text_to_portable};
```

Create `crates/avandar-tui-widgets/src/style/corpus.rs`:

```rust
//! Texts the width, wrap and fit tests share.

/// Clusters terminals agree on, clusters they do not, and clusters that draw
/// nothing.
pub const CLUSTERS: &[&str] = &[
    "a",
    " ",
    "\u{A0}",
    "\u{3000}",
    "\t",
    "\r\n",
    "\u{1B}",
    "\u{E9}",
    "e\u{301}",
    "e\u{302}\u{301}",
    "q\u{301}",
    "\u{304B}\u{3099}",
    "\u{FF76}\u{FF9E}",
    "\u{6F22}",
    "\u{D55C}",
    "\u{1112}\u{1161}\u{11AB}",
    "\u{1F600}",
    "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}",
    "\u{1F3F3}\u{FE0F}\u{200D}\u{1F308}",
    "\u{2764}\u{FE0F}",
    "\u{1F44D}\u{1F3FD}",
    "\u{1F1FA}\u{1F1F8}",
    "\u{1F1FA}",
    "\u{1F3FD}",
    "1\u{FE0F}\u{20E3}",
    "\u{915}\u{94D}\u{200D}\u{937}",
    "\u{915}\u{93F}",
    "\u{200B}",
    "\u{200D}",
    "\u{301}",
    "\u{FE0F}",
];

/// Lines a person might write, with every kind of whitespace trouble.
pub const LINES: &[&str] = &[
    "",
    " ",
    "      ",
    "word",
    "two words",
    "  indented text that goes on",
    "trailing space      ",
    "wide   gaps    between     words",
    "a_word_longer_than_any_width_the_tests_use then more",
    "short a_word_longer_than_any_width_the_tests_use",
    "\u{6F22}\u{5B57} mixed \u{6F22}\u{5B57}\u{6F22}\u{5B57} in",
    "cafe\u{301} \u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} e\u{301}t \u{2764}\u{FE0F}",
    "\u{200B}zero \u{200B}width\u{200B} \u{200B}",
    "\u{200B}\u{200B}",
    "tab\tand\u{A0}no-break space",
    "\u{1F1FA}\u{200B}\u{1F1F8} \u{1F44D}\u{200B}\u{1F3FD} x\u{301}",
];
```

Create `crates/avandar-tui-widgets/src/style/width/tests.rs`:

```rust
//! Tests for measuring text and for each rewriting rule.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::Span;

use super::*;
use crate::style::corpus::{CLUSTERS, LINES};

const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";

/// The column ratatui stops at after placing `text`.
fn placed_width(text: &str) -> usize {
    let mut buffer = Buffer::empty(Rect::new(0, 0, 200, 1));
    let (end, _) = buffer.set_stringn(0, 0, text, 200, Style::new());
    usize::from(end)
}

#[test]
fn the_width_is_the_cells_of_a_buffer() {
    for first in CLUSTERS {
        for second in CLUSTERS {
            let text = format!("{first}{second}");
            assert_eq!(cell_width(&text), placed_width(&text), "{text:?}");
        }
    }
    for line in LINES {
        assert_eq!(cell_width(line), placed_width(line), "{line:?}");
    }
}

#[test]
fn each_kind_of_cluster_becomes_its_portable_form() {
    for (source, expected) in [
        ("\t", " "),
        ("\r\n", " "),
        ("\u{1B}[31m", " [31m"),
        (FAMILY, "\u{1F468}"),
        ("\u{1F3F3}\u{FE0F}\u{200D}\u{1F308}", "\u{1F3F3}"),
        ("\u{2764}\u{FE0F}", "\u{2764}"),
        ("\u{2764}\u{FE0E}", "\u{2764}"),
        ("\u{1F44D}\u{1F3FD}", "\u{1F44D}"),
        ("a\u{200B}b", "ab"),
        ("\u{301}", ""),
        ("e\u{301}", "\u{E9}"),
        ("e\u{302}\u{301}", "\u{1EBF}"),
        ("\u{3B1}\u{314}\u{342}\u{345}", "\u{1F87}"),
        ("\u{438}\u{306}", "\u{439}"),
        ("\u{304B}\u{3099}", "\u{304C}"),
    ] {
        assert_eq!(text_to_portable(source), expected, "{source:?}");
    }
}

#[test]
fn what_no_measurement_covers_stays_as_it_is() {
    for text in [
        "\u{915}\u{94D}\u{200D}\u{937}",
        "\u{1F1FA}\u{1F1F8}",
        "q\u{301}",
        "\u{1112}\u{1161}\u{11AB}",
        "\u{FF76}\u{FF9E}",
        "\u{1F3FD}",
    ] {
        assert_eq!(text_to_portable(text), text, "{text:?}");
    }
}

#[test]
fn text_without_anything_to_rewrite_is_borrowed() {
    for text in ["", "plain ~ text", "caf\u{E9} \u{6F22}\u{5B57} \u{1F600}"] {
        assert!(matches!(text_to_portable(text), Cow::Borrowed(same) if same == text));
    }
}

#[test]
fn portable_text_is_portable_already() {
    for first in CLUSTERS {
        for second in CLUSTERS {
            for third in CLUSTERS {
                let text = format!("{first}{second}{third}");
                let once = text_to_portable(&text);
                assert_eq!(text_to_portable(&once), once, "{text:?}");
                assert!(!once.contains(char::is_control));
            }
        }
    }
}

#[test]
fn a_line_is_rewritten_like_its_text() {
    for text in LINES {
        for middle in (0..=text.len()).filter(|&offset| text.is_char_boundary(offset)) {
            let (left, right) = text.split_at(middle);
            let line = Line::from(vec![Span::raw(left), Span::raw(right).red()]);
            let portable = line_to_portable(&line);
            let drawn: String = portable.iter().map(|span| &*span.content).collect();
            assert_eq!(drawn, text_to_portable(text), "{text:?} at {middle}");
            assert!(portable.iter().all(|span| !span.content.is_empty()));
        }
    }
}

#[test]
fn a_split_cluster_takes_the_style_of_its_first_character() {
    let first = Style::new().fg(Color::Red);
    let line = Line::from(vec![
        Span::styled("x\u{1F468}", first),
        Span::raw("\u{200D}\u{1F469}").blue(),
        Span::raw("\u{200D}\u{1F467}!").green(),
    ]);
    assert_eq!(
        line_to_portable(&line).spans,
        [Span::styled("x\u{1F468}", first), Span::raw("!").green()]
    );

    let flag = Line::from(vec![
        Span::styled("\u{1F1FA}", first),
        Span::raw("\u{1F1F8}").blue(),
    ]);
    assert_eq!(
        line_to_portable(&flag).spans,
        [Span::styled("\u{1F1FA}\u{1F1F8}", first)]
    );

    let accent = Line::from(vec![Span::styled("e", first), Span::raw("\u{301}").blue()]);
    assert_eq!(
        line_to_portable(&accent).spans,
        [Span::styled("\u{E9}", first)]
    );
}

#[test]
fn a_line_keeps_its_own_style_and_alignment() {
    let line = Line::from("a\tb").centered().yellow();
    let portable = line_to_portable(&line);
    assert_eq!(portable, Line::from("a b").centered().yellow());
}
```

Create `crates/avandar-tui-widgets/tests/precompose.rs`:

```rust
//! The crate's table of letters and marks, compared with the Unicode data.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;

use avandar_tui_widgets::style::width::text_to_portable;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::compose;

/// Latin, Greek, Cyrillic and kana.
const BLOCKS: [RangeInclusive<char>; 4] = [
    '\u{C0}'..='\u{24F}',
    '\u{370}'..='\u{52F}',
    '\u{1E00}'..='\u{1FFF}',
    '\u{3040}'..='\u{30FF}',
];

/// Every letter and mark of the blocks that make one character together.
fn derive_pairs() -> BTreeMap<(char, char), char> {
    let mut pairs = BTreeMap::new();
    for character in BLOCKS.into_iter().flatten() {
        let mut parts: Vec<char> = character.nfd().collect();
        let mark = parts.pop().expect("at least one character");
        let letters: Vec<char> = parts.into_iter().nfc().collect();
        if let [letter] = letters[..]
            && compose(letter, mark) == Some(character)
        {
            pairs.insert((letter, mark), character);
        }
    }
    pairs
}

#[test]
fn every_pair_of_the_blocks_is_joined_and_no_other() {
    let pairs = derive_pairs();
    assert!(pairs.contains_key(&('e', '\u{301}')));
    let marks: BTreeSet<char> = pairs.keys().map(|(_, mark)| *mark).collect();
    let letters: BTreeSet<char> = ('A'..='z')
        .chain(BLOCKS.into_iter().flatten())
        .chain(pairs.keys().map(|(letter, _)| *letter))
        // A mark that stands alone draws nothing.
        .filter(|letter| !text_to_portable(&letter.to_string()).is_empty())
        .collect();
    for &letter in &letters {
        for &mark in &marks {
            let source = format!("{letter}{mark}");
            let joined = pairs.get(&(letter, mark)).map(char::to_string);
            let expected = joined.unwrap_or_else(|| source.clone());
            assert_eq!(text_to_portable(&source), expected, "{source:?}");
        }
    }
}

#[test]
fn separated_text_comes_out_as_one_character_each() {
    let text = "Ein \u{DC}bel, S\u{F8}ren \u{E9}t\u{E9}, \u{1EC7} \u{439} \u{1F87} \u{30AC}";
    let separated: String = text.nfd().collect();
    assert_ne!(separated, text);
    assert_eq!(text_to_portable(&separated), text);
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets`

Expected: FAIL with `error[E0583]: file not found for module` for `portable`,
`precompose` and `width`.

- [ ] **Step 3: Write the three modules**

`portable.rs` is the one place that turns text into what is drawn. Two clusters
that become one once something between them is removed are joined, so making
portable text portable again changes nothing.

Create `crates/avandar-tui-widgets/src/style/portable.rs`:

```rust
//! The rewriting rules for text that terminals measure differently, and the
//! clusters a line is drawn with.
//!
//! Every function that lays text out starts from [`JoinedLine::clusters`], so
//! there is one answer to what is drawn and which source it stands for.

use std::borrow::Cow;
use std::ops::Range;

use ratatui::style::Style;
use ratatui::text::{Line, Span};
use unicode_segmentation::UnicodeSegmentation;

use super::precompose::compose;
use super::width::cluster_width;

const JOINER: char = '\u{200D}';

/// One cluster as it is drawn, and the source it stands for.
pub(super) struct PortableCluster<'a> {
    pub text: Cow<'a, str>,
    /// The cells it takes, never 0.
    pub width: usize,
    /// Bytes of the source. Clusters that draw nothing are part of the one
    /// before them, or of the first one.
    pub source: Range<usize>,
}

/// The spans of a line as one text, so a cluster split between spans is whole.
pub(super) struct JoinedLine<'a> {
    pub text: Cow<'a, str>,
    /// Where each span ends in `text`, and its style.
    span_ends: Vec<(usize, Style)>,
}

impl<'a> JoinedLine<'a> {
    pub fn from_line(line: &'a Line<'_>) -> Self {
        let mut end = 0;
        let span_ends = line
            .spans
            .iter()
            .map(|span| {
                end += span.content.len();
                (end, span.style)
            })
            .collect();
        let text = match line.spans.as_slice() {
            [span] => Cow::Borrowed(span.content.as_ref()),
            spans => Cow::Owned(spans.iter().map(|span| span.content.as_ref()).collect()),
        };
        Self { text, span_ends }
    }

    /// The style of the span that holds the byte at `offset`.
    pub fn style_at(&self, offset: usize) -> Style {
        let index = self.span_ends.partition_point(|(end, _)| *end <= offset);
        self.span_ends
            .get(index)
            .map_or_else(Style::new, |(_, style)| *style)
    }

    /// What is drawn of the line when no cluster may be wider than
    /// `max_width`.
    pub fn clusters(&self, max_width: usize) -> Vec<PortableCluster<'_>> {
        portable_clusters(&self.text, max_width)
    }

    /// `clusters` in the styles of their spans. Neighbors with equal styles
    /// are one span.
    pub fn to_spans(&self, clusters: &[PortableCluster<'_>]) -> Vec<Span<'static>> {
        let mut spans = Vec::new();
        for cluster in clusters {
            push_text(
                &mut spans,
                &cluster.text,
                self.style_at(cluster.source.start),
            );
        }
        spans
    }
}

/// `text` at the end of `spans`, in the last span when its style is the same.
pub(super) fn push_text(spans: &mut Vec<Span<'static>>, text: &str, style: Style) {
    match spans.last_mut() {
        _ if text.is_empty() => {}
        Some(last) if last.style == style => last.content.to_mut().push_str(text),
        _ => spans.push(Span::styled(text.to_owned(), style)),
    }
}

/// `spans` as a line with the style and alignment of `source`.
pub(super) const fn create_line_like(
    source: &Line<'_>,
    spans: Vec<Span<'static>>,
) -> Line<'static> {
    Line {
        style: source.style,
        alignment: source.alignment,
        spans,
    }
}

/// What is drawn of `text`, in order. A cluster that takes no cells, or more
/// than `max_width`, draws nothing.
pub(super) fn portable_clusters(text: &str, max_width: usize) -> Vec<PortableCluster<'_>> {
    let mut clusters = Vec::new();
    // Whether something was rewritten or left out just before, so that its two
    // sides may now belong together.
    let mut is_at_seam = false;
    for (start, cluster) in text.grapheme_indices(true) {
        let drawn = cluster_to_portable(cluster);
        let is_rewritten = drawn != cluster;
        let whole = PortableCluster {
            width: cluster_width(&drawn),
            text: drawn,
            source: start..start + cluster.len(),
        };
        let whole = if is_at_seam {
            join_to_last(&mut clusters, whole)
        } else {
            whole
        };
        let is_drawn = push_cluster(&mut clusters, whole, max_width);
        is_at_seam = is_rewritten || !is_drawn;
    }
    clusters
}

/// `cluster`, or the last of `clusters` and `cluster` as one when they are one
/// cluster now that nothing is between them.
fn join_to_last<'a>(
    clusters: &mut Vec<PortableCluster<'a>>,
    cluster: PortableCluster<'a>,
) -> PortableCluster<'a> {
    let Some(last) = clusters.last() else {
        return cluster;
    };
    let both = format!("{}{}", last.text, cluster.text);
    if both.graphemes(true).nth(1).is_some() {
        return cluster;
    }
    let text = cluster_to_portable(&both).into_owned();
    let joined = PortableCluster {
        width: cluster_width(&text),
        text: Cow::Owned(text),
        source: last.source.start..cluster.source.end,
    };
    clusters.pop();
    joined
}

/// Adds `cluster`, or gives its source to the one before it when it draws
/// nothing. Returns whether it is drawn.
fn push_cluster<'a>(
    clusters: &mut Vec<PortableCluster<'a>>,
    mut cluster: PortableCluster<'a>,
    max_width: usize,
) -> bool {
    let is_drawn = (1..=max_width).contains(&cluster.width);
    match clusters.last_mut() {
        Some(last) if !is_drawn => last.source.end = cluster.source.end,
        None if is_drawn => cluster.source.start = 0,
        _ => {}
    }
    if is_drawn {
        clusters.push(cluster);
    }
    is_drawn
}

/// One cluster rewritten so that terminals agree on its width. Empty when it
/// takes no cells.
pub(super) fn cluster_to_portable(cluster: &str) -> Cow<'_, str> {
    let cluster = cluster.trim_start_matches(is_variation_selector);
    let Some(first) = cluster.chars().next() else {
        return Cow::Borrowed("");
    };
    if cluster.contains(char::is_control) {
        return Cow::Borrowed(" ");
    }
    if is_emoji(first) && cluster.contains(JOINER) {
        return Cow::Borrowed(&cluster[..first.len_utf8()]);
    }
    let is_dropped = |character: char| {
        is_variation_selector(character)
            || (is_emoji(first) && !is_skin_tone(first) && is_skin_tone(character))
    };
    let text = if cluster.contains(is_dropped) {
        Cow::Owned(cluster.replace(is_dropped, ""))
    } else {
        Cow::Borrowed(cluster)
    };
    if cluster_width(&text) == 0 {
        return Cow::Borrowed("");
    }
    join_marks(&text).map_or(text, Cow::Owned)
}

/// `text` with its first letter and the marks after it as one character, as
/// far as there is one. `None` when there is none.
fn join_marks(text: &str) -> Option<String> {
    let mut rest = text.chars();
    let first = rest.next()?;
    let mut letter = first;
    while let Some(joined) = rest.clone().next().and_then(|mark| compose(letter, mark)) {
        letter = joined;
        rest.next();
    }
    (letter != first).then(|| format!("{letter}{}", rest.as_str()))
}

/// Whether a cluster that starts with this character is an emoji. Letters are
/// left out: Indic scripts use the same joiner to shape them.
const fn is_emoji(first: char) -> bool {
    matches!(
        first,
        '\u{A9}'
            | '\u{AE}'
            | '\u{2190}'..='\u{2BFF}'
            | '\u{3030}'
            | '\u{303D}'
            | '\u{3297}'
            | '\u{3299}'
            | '\u{1F000}'..='\u{1FAFF}'
    )
}

const fn is_variation_selector(character: char) -> bool {
    matches!(character, '\u{FE0E}' | '\u{FE0F}')
}

const fn is_skin_tone(character: char) -> bool {
    matches!(character, '\u{1F3FB}'..='\u{1F3FF}')
}
```

Create `crates/avandar-tui-widgets/src/style/precompose.rs`:

```rust
//! One-character forms of a letter and a combining mark, for Latin, Greek,
//! Cyrillic and kana.
//!
//! File names that come from a Mac hold letters and marks as separate
//! characters, and the Windows console gives the mark a cell of its own. A
//! test derives the same pairs from the Unicode data and compares.

/// A mark, the letters it joins, and what each becomes, in the same order.
type MarkRow = (char, &'static str, &'static str);

#[rustfmt::skip]
const ROWS: &[MarkRow] = &[
    ('\u{0300}', "AEIOUaeiouÜüNnЕИеиĒēŌōWwÂâĂăÊêÔô", "ÀÈÌÒÙàèìòùǛǜǸǹЀЍѐѝḔḕṐṑẀẁẦầẰằỀềỒồ"),
    ('\u{0300}', "ƠơƯưYyἀἁἈἉἐἑἘἙἠἡἨἩἰἱἸἹὀὁὈὉὐὑὙὠὡὨ", "ỜờỪừỲỳἂἃἊἋἒἓἚἛἢἣἪἫἲἳἺἻὂὃὊὋὒὓὛὢὣὪ"),
    ('\u{0300}', "ὩαεηιουωΑΕΗ᾿ϊΙ῾ϋΥ¨ΟΩ", "ὫὰὲὴὶὸὺὼᾺῈῊ῍ῒῚ῝ῢῪ῭ῸῺ"),
    ('\u{0301}', "AEIOUYaeiouyCcLlNnRrSsZzÜüGgÅåÆæ", "ÁÉÍÓÚÝáéíóúýĆćĹĺŃńŔŕŚśŹźǗǘǴǵǺǻǼǽ"),
    ('\u{0301}', "Øø¨ΑΕΗΙΟΥΩϊαεηιϋουωϒГКгкÇçĒēÏïKk", "Ǿǿ΅ΆΈΉΊΌΎΏΐάέήίΰόύώϓЃЌѓќḈḉḖḗḮḯḰḱ"),
    ('\u{0301}', "MmÕõŌōPpŨũWwÂâĂăÊêÔôƠơƯưἀἁἈἉἐἑἘἙ", "ḾḿṌṍṒṓṔṕṸṹẂẃẤấẮắẾếỐốỚớỨứἄἅἌἍἔἕἜἝ"),
    ('\u{0301}', "ἠἡἨἩἰἱἸἹὀὁὈὉὐὑὙὠὡὨὩ᾿῾", "ἤἥἬἭἴἵἼἽὄὅὌὍὔὕὝὤὥὬὭ῎῞"),
    ('\u{0302}', "AEIOUaeiouCcGgHhJjSsWwYyZzẠạẸẹỌọ", "ÂÊÎÔÛâêîôûĈĉĜĝĤĥĴĵŜŝŴŵŶŷẐẑẬậỆệỘộ"),
    ('\u{0303}', "ANOanoIiUuVvÂâĂăEeÊêÔôƠơƯưYy", "ÃÑÕãñõĨĩŨũṼṽẪẫẴẵẼẽỄễỖỗỠỡỮữỸỹ"),
    ('\u{0304}', "AaEeIiOoUuÜüÄäȦȧÆæǪǫÖöÕõȮȯYyИиУу", "ĀāĒēĪīŌōŪūǕǖǞǟǠǡǢǣǬǭȪȫȬȭȰȱȲȳӢӣӮӯ"),
    ('\u{0304}', "GgḶḷṚṛαΑιΙυΥ", "ḠḡḸḹṜṝᾱᾹῑῙῡῩ"),
    ('\u{0306}', "AaEeGgIiOoUuУИиуЖжАаЕеȨȩẠạαΑιΙυΥ", "ĂăĔĕĞğĬĭŎŏŬŭЎЙйўӁӂӐӑӖӗḜḝẶặᾰᾸῐῘῠῨ"),
    ('\u{0307}', "CcEeGgIZzAaOoBbDdFfHhMmNnPpRrSsŚ", "ĊċĖėĠġİŻżȦȧȮȯḂḃḊḋḞḟḢḣṀṁṄṅṖṗṘṙṠṡṤ"),
    ('\u{0307}', "śŠšṢṣTtWwXxYyſ", "ṥṦṧṨṩṪṫẆẇẊẋẎẏẛ"),
    ('\u{0308}', "AEIOUaeiouyYΙΥιυϒЕІеіАаӘәЖжЗзИиО", "ÄËÏÖÜäëïöüÿŸΪΫϊϋϔЁЇёїӒӓӚӛӜӝӞӟӤӥӦ"),
    ('\u{0308}', "оӨөЭэУуЧчЫыHhÕõŪūWwXxt", "ӧӪӫӬӭӰӱӴӵӸӹḦḧṎṏṺṻẄẅẌẍẗ"),
    ('\u{0309}', "AaÂâĂăEeÊêIiOoÔôƠơUuƯưYy", "ẢảẨẩẲẳẺẻỂểỈỉỎỏỔổỞởỦủỬửỶỷ"),
    ('\u{030A}', "AaUuwy", "ÅåŮůẘẙ"),
    ('\u{030B}', "OoUuУу", "ŐőŰűӲӳ"),
    ('\u{030C}', "CcDdEeLlNnRrSsTtZzAaIiOoUuÜüGgKk", "ČčĎďĚěĽľŇňŘřŠšŤťŽžǍǎǏǐǑǒǓǔǙǚǦǧǨǩ"),
    ('\u{030C}', "ƷʒjHh", "ǮǯǰȞȟ"),
    ('\u{030F}', "AaEeIiOoRrUuѴѵ", "ȀȁȄȅȈȉȌȍȐȑȔȕѶѷ"),
    ('\u{0311}', "AaEeIiOoRrUu", "ȂȃȆȇȊȋȎȏȒȓȖȗ"),
    ('\u{0313}', "αΑεΕηΗιΙοΟυωΩρ", "ἀἈἐἘἠἨἰἸὀὈὐὠὨῤ"),
    ('\u{0314}', "αΑεΕηΗιΙοΟυΥωΩρΡ", "ἁἉἑἙἡἩἱἹὁὉὑὙὡὩῥῬ"),
    ('\u{031B}', "OoUu", "ƠơƯư"),
    ('\u{0323}', "BbDdHhKkLlMmNnRrSsTtVvWwZzAaEeIi", "ḄḅḌḍḤḥḲḳḶḷṂṃṆṇṚṛṢṣṬṭṾṿẈẉẒẓẠạẸẹỊị"),
    ('\u{0323}', "OoƠơUuƯưYy", "ỌọỢợỤụỰựỴỵ"),
    ('\u{0324}', "Uu", "Ṳṳ"),
    ('\u{0325}', "Aa", "Ḁḁ"),
    ('\u{0326}', "SsTt", "ȘșȚț"),
    ('\u{0327}', "CcGgKkLlNnRrSsTtEeDdHh", "ÇçĢģĶķĻļŅņŖŗŞşŢţȨȩḐḑḨḩ"),
    ('\u{0328}', "AaEeIiUuOo", "ĄąĘęĮįŲųǪǫ"),
    ('\u{032D}', "DdEeLlNnTtUu", "ḒḓḘḙḼḽṊṋṰṱṶṷ"),
    ('\u{032E}', "Hh", "Ḫḫ"),
    ('\u{0330}', "EeIiUu", "ḚḛḬḭṴṵ"),
    ('\u{0331}', "BbDdKkLlNnRrTtZzh", "ḆḇḎḏḴḵḺḻṈṉṞṟṮṯẔẕẖ"),
    ('\u{0342}', "ἀἁἈἉἠἡἨἩἰἱἸἹὐὑὙὠὡὨὩα¨η᾿ιϊ῾υϋω", "ἆἇἎἏἦἧἮἯἶἷἾἿὖὗὟὦὧὮὯᾶ῁ῆ῏ῖῗ῟ῦῧῶ"),
    ('\u{0345}', "ἀἁἂἃἄἅἆἇἈἉἊἋἌἍἎἏἠἡἢἣἤἥἦἧἨἩἪἫἬἭἮἯ", "ᾀᾁᾂᾃᾄᾅᾆᾇᾈᾉᾊᾋᾌᾍᾎᾏᾐᾑᾒᾓᾔᾕᾖᾗᾘᾙᾚᾛᾜᾝᾞᾟ"),
    ('\u{0345}', "ὠὡὢὣὤὥὦὧὨὩὪὫὬὭὮὯὰαάᾶΑὴηήῆΗὼωώῶΩ", "ᾠᾡᾢᾣᾤᾥᾦᾧᾨᾩᾪᾫᾬᾭᾮᾯᾲᾳᾴᾷᾼῂῃῄῇῌῲῳῴῷῼ"),
    ('\u{3099}', "かきくけこさしすせそたちつてとはひふへほうゝカキクケコサシスセソ", "がぎぐげござじずぜぞだぢづでどばびぶべぼゔゞガギグゲゴザジズゼゾ"),
    ('\u{3099}', "タチツテトハヒフヘホウワヰヱヲヽ", "ダヂヅデドバビブベボヴヷヸヹヺヾ"),
    ('\u{309A}', "はひふへほハヒフヘホ", "ぱぴぷぺぽパピプペポ"),
];

/// The one character `letter` and `mark` make together.
pub(super) fn compose(letter: char, mark: char) -> Option<char> {
    ROWS.iter()
        .filter(|(row_mark, ..)| *row_mark == mark)
        .find_map(|(_, letters, composed)| {
            let position = letters.chars().position(|candidate| candidate == letter)?;
            composed.chars().nth(position)
        })
}
```

Create `crates/avandar-tui-widgets/src/style/width.rs`:

```rust
//! How many cells text takes, and text every terminal gives the same cells.
//!
//! [`cell_width`] is the only way this workspace measures text. It counts what
//! ratatui does when it places text in a buffer, cluster by cluster, so a
//! width that was measured and a width that is drawn never differ.
//!
//! Terminals disagree on some clusters: a joined family takes 2 cells in one
//! and 8 in another. [`text_to_portable`] rewrites those for drawing. Text that
//! is stored, edited or copied keeps its original clusters.

use std::borrow::Cow;

use ratatui::buffer::CellWidth;
use ratatui::text::Line;
use unicode_segmentation::UnicodeSegmentation;

use super::portable::{JoinedLine, cluster_to_portable, create_line_like, portable_clusters};

#[cfg(test)]
mod tests;

/// The cells `text` takes, grapheme cluster by grapheme cluster, as ratatui
/// places them.
#[must_use]
pub fn cell_width(text: &str) -> usize {
    text.graphemes(true).map(cluster_width).sum()
}

/// `text` with the clusters terminals disagree on rewritten. Borrows when
/// there is nothing to rewrite.
///
/// ```
/// use avandar_tui_widgets::style::width::text_to_portable;
///
/// // A family is drawn as its first person, a heart without its selector.
/// assert_eq!(
///     text_to_portable("\u{1F468}\u{200D}\u{1F467} \u{2764}\u{FE0F}"),
///     "\u{1F468} \u{2764}"
/// );
/// ```
#[must_use]
pub fn text_to_portable(text: &str) -> Cow<'_, str> {
    let is_plain = text.bytes().all(|byte| matches!(byte, b' '..=b'~'));
    if is_plain
        || text
            .graphemes(true)
            .all(|cluster| cluster_to_portable(cluster) == cluster)
    {
        return Cow::Borrowed(text);
    }
    let clusters = portable_clusters(text, usize::MAX);
    Cow::Owned(clusters.iter().map(|cluster| &*cluster.text).collect())
}

/// `line` made portable as one text. A cluster split between spans is one
/// cluster, in the style of the span that holds its first character. Spans
/// left without text are dropped.
#[must_use]
pub fn line_to_portable(line: &Line<'_>) -> Line<'static> {
    let joined = JoinedLine::from_line(line);
    create_line_like(line, joined.to_spans(&joined.clusters(usize::MAX)))
}

/// How wide a part may lay its rows out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidthLimit {
    /// As wide as the content needs, for output that is not a screen. The
    /// app's text is written as it was given.
    Natural,
    /// At most this many cells, with the text made portable.
    Cells(u16),
}

/// The cells ratatui gives one cluster. It leaves out a cluster with a control
/// character, and its own measure asserts on one.
pub(super) fn cluster_width(cluster: &str) -> usize {
    if cluster.contains(char::is_control) {
        0
    } else {
        usize::from(cluster.cell_width())
    }
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets`

Expected: PASS, 25 unit tests, 1 in `app_theme`, 2 in `precompose` and 2 doc
tests. `Cargo.lock` gained `unicode-normalization` and the `tinyvec` it uses.

- [ ] **Step 5: Commit**

```sh
git add Cargo.toml Cargo.lock crates/avandar-tui-widgets
git commit -m "feat(widgets): measure text and make it portable"
```

### Task 5: Wrapping, and the way back to the source

**Files:**

- Create: `src/style/wrap.rs`, `src/style/wrap/tests.rs`,
  `tests/redacted_debug.rs`, all in `crates/avandar-tui-widgets/`
- Modify: `crates/avandar-tui-widgets/src/style/mod.rs`

- [ ] **Step 1: Write the failing tests**

They run over the corpus at every width up to 12: no row is too wide, the rows
cover the source in order, and what lies between any two cells is the source as
it was given.

In `crates/avandar-tui-widgets/src/style/mod.rs`, replace:

```rust
pub mod width;
```

with:

```rust
pub mod width;
pub mod wrap;
```

In `crates/avandar-tui-widgets/src/style/mod.rs`, replace:

```rust
pub use width::{WidthLimit, cell_width, line_to_portable, text_to_portable};
```

with:

```rust
pub use width::{WidthLimit, cell_width, line_to_portable, text_to_portable};
pub use wrap::{
    WrappedRow, wrap_line, wrap_line_to_rows, wrap_line_with_indent, wrap_ranges, wrapped_height,
};
```

Create `crates/avandar-tui-widgets/src/style/wrap/tests.rs`:

```rust
//! Tests for the breaks, and for the way from cells back to the source.

use ratatui::style::{Color, Stylize};
use unicode_segmentation::UnicodeSegmentation;

use super::*;
use crate::style::corpus::{CLUSTERS, LINES};
use crate::style::width::{cell_width, text_to_portable};

fn wrap_text(text: &str, width: u16) -> Vec<WrappedRow> {
    wrap_line_to_rows(&Line::from(Span::raw(text)), width)
}

fn drawn_rows(text: &str, width: u16) -> Vec<String> {
    wrap_text(text, width)
        .iter()
        .map(|row| row.line().to_string())
        .collect()
}

/// Every corpus line, and every pair of clusters between two letters.
fn all_texts() -> Vec<String> {
    let mut texts: Vec<String> = LINES.iter().map(|&line| line.to_owned()).collect();
    for first in CLUSTERS {
        for second in CLUSTERS {
            texts.push(format!("{first}{second}"));
            texts.push(format!("ab {first}{second}cd"));
        }
    }
    texts
}

#[test]
fn rows_break_at_whitespace_which_neither_row_draws() {
    assert_eq!(drawn_rows("one two   three", 7), ["one two", "three"]);
    assert_eq!(drawn_rows("one two", 3), ["one", "two"]);
    assert_eq!(drawn_rows("one two three", 9), ["one two", "three"]);
}

#[test]
fn whitespace_stays_at_the_start_and_as_far_as_it_fits_at_the_end() {
    assert_eq!(drawn_rows("  one two", 5), ["  one", "two"]);
    assert_eq!(drawn_rows("   three", 6), ["   ", "three"]);
    assert_eq!(drawn_rows("      one", 4), ["    ", "one"]);
    assert_eq!(drawn_rows("one     ", 5), ["one  "]);
    assert_eq!(drawn_rows("one ", 3), ["one"]);
    assert_eq!(drawn_rows("     ", 3), ["   "]);
}

#[test]
fn a_long_word_starts_on_its_own_row_and_is_split() {
    assert_eq!(
        drawn_rows("an abcdefgh ij", 4),
        ["an", "abcd", "efgh", "ij"]
    );
    assert_eq!(drawn_rows("abcdef gh", 4), ["abcd", "ef", "gh"]);
    assert_eq!(
        drawn_rows("\u{6F22}\u{5B57}\u{6F22}", 3),
        ["\u{6F22}", "\u{5B57}", "\u{6F22}"]
    );
}

#[test]
fn a_no_break_space_holds_its_words_together() {
    assert_eq!(drawn_rows("at 10\u{A0}km", 6), ["at", "10\u{A0}km"]);
}

#[test]
fn nothing_to_draw_is_one_empty_row_and_no_width_is_none() {
    for text in ["", "\u{200B}\u{200B}"] {
        let rows = wrap_text(text, 4);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].source_range(), 0..text.len());
        assert_eq!(rows[0].next_start(), text.len());
        assert_eq!(rows[0].source_at(0), text.len()..text.len());
    }
    let too_wide = wrap_text("\u{6F22}\u{5B57}", 1);
    assert_eq!(too_wide.len(), 1);
    assert_eq!(too_wide[0].source_range(), 0..6);
    for text in LINES {
        assert_eq!(wrap_text(text, 0).len(), 0);
    }
}

/// What holds for every text at every width, however its spans are split.
fn check_rows(text: &str, rows: &[WrappedRow], width: u16) {
    assert_ne!(rows.len(), 0);
    let mut position = 0;
    for row in rows {
        let drawn = row.line().to_string();
        let source = row.source_range();
        assert!(cell_width(&drawn) <= usize::from(width), "{text:?} {width}");
        // Beside whitespace, only what is wider than the row is left out.
        for cluster in text_to_portable(&text[position..source.start]).graphemes(true) {
            let is_space = cluster.chars().all(char::is_whitespace);
            assert!(
                is_space || cell_width(cluster) > usize::from(width),
                "{text:?} {width}"
            );
        }
        assert!(source.end <= row.next_start());
        position = source.end;
        check_cells(row, &drawn);
    }
    let last = rows.last().expect("a row");
    assert_eq!(last.next_start(), text.len());
}

/// The cells of a row cover its source without a gap, and lead back to
/// themselves.
fn check_cells(row: &WrappedRow, drawn: &str) {
    let width = u16::try_from(cell_width(drawn)).expect("a short row");
    let source = row.source_range();
    let mut position = source.start;
    let mut column = 0;
    while column < width {
        let cluster = row.source_at(column);
        assert_eq!(cluster.start, position);
        assert_eq!(row.column_of(cluster.start), column);
        assert_eq!(row.column_of(cluster.end - 1), column);
        position = cluster.end;
        column += 1;
        while column < width && row.source_at(column) == cluster {
            column += 1;
        }
    }
    if width > 0 {
        assert_eq!(position, source.end);
    }
    assert_eq!(row.source_at(width), source.end..source.end);
    assert_eq!(row.source_at(u16::MAX), source.end..source.end);
    assert_eq!(row.column_of(usize::MAX), width);
    if source.start > 0 {
        assert_eq!(row.column_of(0), 0);
    }
}

#[test]
fn rows_fit_and_cover_the_line_at_every_width() {
    for text in all_texts() {
        for width in 1..=30 {
            check_rows(&text, &wrap_text(&text, width), width);
        }
    }
}

#[test]
fn a_split_into_spans_changes_no_break_and_no_offset() {
    for text in LINES {
        for middle in (0..=text.len()).filter(|&offset| text.is_char_boundary(offset)) {
            let (left, right) = text.split_at(middle);
            let line = Line::from(vec![Span::raw(left), Span::raw(right).red()]);
            for width in 0..=30 {
                let rows = wrap_line_to_rows(&line, width);
                let whole = wrap_text(text, width);
                assert_eq!(rows.len(), whole.len());
                for (row, expected) in rows.iter().zip(&whole) {
                    assert_eq!(row.cells.len(), expected.cells.len());
                    assert!(row.cells == expected.cells, "{text:?} {middle} {width}");
                    assert_eq!(row.source_range(), expected.source_range());
                    assert_eq!(row.next_start(), expected.next_start());
                    assert_eq!(row.line().to_string(), expected.line().to_string());
                }
                assert_eq!(wrap_line(&line, width).len(), whole.len());
                assert_eq!(
                    wrapped_height(std::slice::from_ref(&line), width),
                    whole.len()
                );
            }
        }
    }
}

#[test]
fn every_function_has_the_same_breaks() {
    for text in LINES {
        let line = Line::from(Span::raw(*text));
        for width in 0..=30 {
            let rows = wrap_text(text, width);
            let lines: Vec<Line<'_>> = rows.iter().map(|row| row.line().clone()).collect();
            assert_eq!(wrap_line(&line, width), lines);
            let ranges: Vec<Range<usize>> = rows.iter().map(WrappedRow::source_range).collect();
            assert_eq!(wrap_ranges(text, width), ranges);
        }
    }
    let lines = [Line::from("one two"), Line::from(""), Line::from("three")];
    assert_eq!(wrapped_height(&lines, 3), 5);
    assert_eq!(wrapped_height(&lines, 0), 0);
}

#[test]
fn a_copy_between_two_cells_is_a_slice_of_the_source() {
    let source = "a\u{200B}b  \u{2764}\u{FE0F}\u{1F468}\u{200D}\u{1F467} e\u{301}\u{200B}z";
    let rows = wrap_text(source, 3);
    let drawn: Vec<String> = rows.iter().map(|row| row.line().to_string()).collect();
    assert_eq!(drawn, ["ab", "\u{2764}\u{1F468}", "\u{E9}z"]);

    let slice = |(first_row, first): (usize, u16), (last_row, last): (usize, u16)| {
        &source[rows[first_row].source_at(first).start..rows[last_row].source_at(last).end]
    };
    assert_eq!(slice((0, 0), (0, 0)), "a\u{200B}");
    assert_eq!(slice((0, 1), (1, 0)), "b  \u{2764}\u{FE0F}");
    assert_eq!(slice((1, 1), (1, 2)), "\u{1F468}\u{200D}\u{1F467}");
    assert_eq!(
        slice((1, 2), (2, 0)),
        "\u{1F468}\u{200D}\u{1F467} e\u{301}\u{200B}"
    );
    assert_eq!(slice((0, 0), (2, 1)), source);
}

#[test]
fn the_first_cluster_owns_what_draws_nothing_before_it() {
    let row = &wrap_text("\u{200B}\u{200B}ab", 5)[0];
    assert_eq!(row.source_at(0), 0..7);
    assert_eq!(row.column_of(0), 0);
    assert_eq!(row.column_of(7), 1);
}

#[test]
fn rows_keep_styles_and_alignment() {
    let line = Line::from(vec!["one tw".red(), "o three".bold()])
        .right_aligned()
        .on_blue();
    let rows = wrap_line(&line, 7);
    assert_eq!(
        rows,
        [
            Line::from(vec!["one tw".red(), "o".bold()])
                .right_aligned()
                .on_blue(),
            Line::from("three".bold()).right_aligned().on_blue(),
        ]
    );
}

#[test]
fn an_indent_counts_toward_the_width_of_later_rows() {
    let line = Line::from("one two three four".red());
    let drawn = |width, indent| -> Vec<String> {
        wrap_line_with_indent(&line, width, indent)
            .iter()
            .map(ToString::to_string)
            .collect()
    };
    assert_eq!(drawn(9, 2), ["one two", "  three", "  four"]);
    assert_eq!(drawn(9, 0), ["one two", "three", "four"]);
    assert_eq!(drawn(40, 2), ["one two three four"]);
    assert_eq!(drawn(4, 9), drawn(4, 3));
    assert_eq!(drawn(0, 2).len(), 0);
    assert_eq!(
        wrap_line_with_indent(&line, 9, 2)[1].spans,
        [Span::raw("  "), Span::raw("three").fg(Color::Red)]
    );
}

#[test]
fn an_indented_row_is_never_too_wide() {
    for text in LINES {
        let line = Line::from(Span::raw(*text));
        for width in 0..=12 {
            for indent in 0..=14 {
                let lines = wrap_line_with_indent(&line, width, indent);
                assert_eq!(lines.is_empty(), width == 0);
                for row in &lines {
                    assert!(cell_width(&row.to_string()) <= usize::from(width));
                }
            }
        }
    }
}
```

Create `crates/avandar-tui-widgets/tests/redacted_debug.rs`:

```rust
//! No type of this crate that can hold what a person typed shows it in its
//! `Debug`.
//!
//! A slice that adds such a type adds a case to [`debug_texts`].

use std::fmt::Debug;

use avandar_tui_widgets::style::wrap::wrap_line_to_rows;
use ratatui::text::Line;

/// Typed into every type below. No `Debug` may contain it.
const MARKER: &str = "xyzzy";

/// The name of each case, with both forms of its `Debug`.
fn debug_texts() -> Vec<(&'static str, String)> {
    let line = Line::from(format!("{MARKER} {MARKER}{MARKER}"));
    let rows = wrap_line_to_rows(&line, 8);
    vec![("WrappedRow", format_both(&rows))]
}

fn format_both(value: &impl Debug) -> String {
    format!("{value:?}\n{value:#?}")
}

#[test]
fn typed_text_is_never_in_a_debug_text() {
    for (name, text) in debug_texts() {
        assert!(text.contains(name), "{text}");
        assert!(!text.contains(MARKER), "{name} shows typed text: {text}");
    }
}

#[test]
fn a_wrapped_row_shows_its_offsets_and_its_width() {
    let rows = wrap_line_to_rows(&Line::from("one two"), 4);
    assert_eq!(
        format!("{:?}", rows[0]),
        "WrappedRow { source_range: 0..3, next_start: 4, width: 3, .. }"
    );
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets`

Expected: FAIL with ``error[E0583]: file not found for module `wrap` ``.

- [ ] **Step 3: Write the module**

The no-break spaces U+00A0, U+2007 and U+202F are whitespace and no place to
break. `Debug` prints offsets and widths, never the text.

Create `crates/avandar-tui-widgets/src/style/wrap.rs`:

```rust
//! Wrapping a line into rows that remember which text they came from.
//!
//! A drawn row is not the text it shows: whitespace at a break is gone and
//! some clusters are rewritten. [`WrappedRow`] knows the source of every cell,
//! so copying a selection is a slice of the source and never a reading of the
//! screen.
//!
//! ```
//! use avandar_tui_widgets::style::wrap::wrap_line_to_rows;
//! use ratatui::text::Line;
//!
//! let source = "one two  three";
//! let rows = wrap_line_to_rows(&Line::from(source), 7);
//! assert_eq!(rows[0].line().to_string(), "one two");
//! assert_eq!(rows[1].line().to_string(), "three");
//!
//! // From the second word to the first letter of the last one.
//! let start = rows[0].source_at(4).start;
//! let end = rows[1].source_at(0).end;
//! assert_eq!(&source[start..end], "two  t");
//! ```

use std::fmt;
use std::ops::Range;

use ratatui::style::Style;
use ratatui::text::{Line, Span};

use super::portable::{JoinedLine, PortableCluster, create_line_like, push_text};

#[cfg(test)]
mod tests;

/// One drawn row and where its cells come from. Offsets are bytes into the
/// line's spans joined together.
#[derive(Clone, PartialEq, Eq)]
pub struct WrappedRow {
    line: Line<'static>,
    source_range: Range<usize>,
    next_start: usize,
    /// The drawn clusters, from left to right.
    cells: Vec<RowCell>,
    width: u16,
}

/// One drawn cluster: the column it starts in, and its source.
#[derive(Clone, PartialEq, Eq)]
struct RowCell {
    column: u16,
    source: Range<usize>,
}

impl WrappedRow {
    /// The row as it is drawn.
    #[must_use]
    pub const fn line(&self) -> &Line<'static> {
        &self.line
    }

    /// The row as it is drawn, without the way back to its source.
    #[must_use]
    pub fn into_line(self) -> Line<'static> {
        self.line
    }

    /// The source this row draws. Clusters that draw nothing belong to the
    /// cluster before them, or to the first one of the row.
    #[must_use]
    pub fn source_range(&self) -> Range<usize> {
        self.source_range.clone()
    }

    /// Where the next row starts. What lies between is whitespace the wrap
    /// dropped.
    #[must_use]
    pub const fn next_start(&self) -> usize {
        self.next_start
    }

    /// The whole cluster drawn at `column`. Past the last cell: the empty range
    /// at the end of the row.
    #[must_use]
    pub fn source_at(&self, column: u16) -> Range<usize> {
        let end = self.source_range.end;
        if column >= self.width {
            return end..end;
        }
        let num_started = self.cells.partition_point(|cell| cell.column <= column);
        self.cells[..num_started]
            .last()
            .map_or(end..end, |cell| cell.source.clone())
    }

    /// The column where the cluster holding `offset` starts. An offset before
    /// the row gives 0, and one after it the column after its last cell.
    #[must_use]
    pub fn column_of(&self, offset: usize) -> u16 {
        let index = self.cells.partition_point(|cell| cell.source.end <= offset);
        self.cells.get(index).map_or(self.width, |cell| cell.column)
    }
}

/// Counts and offsets only: the text may be something a person typed.
impl fmt::Debug for WrappedRow {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("WrappedRow")
            .field("source_range", &self.source_range)
            .field("next_start", &self.next_start)
            .field("width", &self.width)
            .finish_non_exhaustive()
    }
}

/// `line` as rows no wider than `width`, in portable text, each with the way
/// back to the original.
///
/// A row breaks at whitespace, and that whitespace belongs to neither row. A
/// word longer than the width starts on its own row and is split. A width of 0
/// gives no rows, and an empty line is one empty row.
#[must_use]
pub fn wrap_line_to_rows(line: &Line<'_>, width: u16) -> Vec<WrappedRow> {
    let joined = JoinedLine::from_line(line);
    let clusters = joined.clusters(usize::from(width));
    split_into_rows(&clusters, width)
        .into_iter()
        .map(|row| create_row(line, &joined, &clusters, row))
        .collect()
}

/// The lines of [`wrap_line_to_rows`], keeping styles and alignment.
#[must_use]
pub fn wrap_line(line: &Line<'_>, width: u16) -> Vec<Line<'static>> {
    wrap_line_to_rows(line, width)
        .into_iter()
        .map(WrappedRow::into_line)
        .collect()
}

/// `line` wrapped with `indent` spaces before every row but the first. The
/// rows, indent included, are no wider than `width`. An indent of `width` or
/// more is one less than it.
#[must_use]
pub fn wrap_line_with_indent(line: &Line<'_>, width: u16, indent: u16) -> Vec<Line<'static>> {
    let mut rows = wrap_line_to_rows(line, width).into_iter();
    let Some(first) = rows.next() else {
        return Vec::new();
    };
    let indent = indent.min(width - 1);
    let rest_start = first.next_start();
    let mut lines = vec![first.into_line()];
    if rows.next().is_some() {
        let rest = skip_source(line, rest_start);
        lines.extend(
            wrap_line(&rest, width - indent)
                .into_iter()
                .map(|row| indent_line(row, indent)),
        );
    }
    lines
}

/// The source ranges of [`wrap_line_to_rows`] for `text` as one span.
#[must_use]
pub fn wrap_ranges(text: &str, width: u16) -> Vec<Range<usize>> {
    let line = Line::from(Span::raw(text));
    wrap_line_to_rows(&line, width)
        .iter()
        .map(WrappedRow::source_range)
        .collect()
}

/// How many rows `lines` take.
#[must_use]
pub fn wrapped_height(lines: &[Line<'_>], width: u16) -> usize {
    lines
        .iter()
        .map(|line| {
            let joined = JoinedLine::from_line(line);
            split_into_rows(&joined.clusters(usize::from(width)), width).len()
        })
        .sum()
}

/// The clusters of one row, and the first one of the next row.
struct RowSplit {
    drawn: Range<usize>,
    next: usize,
}

/// Where the rows of `clusters` begin and end. None at a width of 0, and one
/// empty row when there is nothing to draw.
fn split_into_rows(clusters: &[PortableCluster<'_>], width: u16) -> Vec<RowSplit> {
    let mut rows = Vec::new();
    if width == 0 {
        return rows;
    }
    let mut start = 0;
    loop {
        let row = find_row(clusters, start, usize::from(width));
        start = row.next;
        rows.push(row);
        if start == clusters.len() {
            return rows;
        }
    }
}

/// The row that begins with the cluster at `start`.
fn find_row(clusters: &[PortableCluster<'_>], start: usize, width: usize) -> RowSplit {
    let overflow = find_overflow(clusters, start, width);
    let Some(first_left_out) = clusters.get(overflow) else {
        return RowSplit {
            drawn: start..overflow,
            next: overflow,
        };
    };
    if is_breakable(first_left_out) {
        let next = overflow + count_leading_spaces(&clusters[overflow..]);
        let end = overflow - count_trailing_spaces(&clusters[start..overflow]);
        // Whitespace is dropped at a break between two words, not at either
        // end of the line.
        let has_two_sides = end > start && next < clusters.len();
        return RowSplit {
            drawn: start..if has_two_sides { end } else { overflow },
            next,
        };
    }
    let last_space = clusters[start..overflow].iter().rposition(is_breakable);
    let Some(last_space) = last_space else {
        // One word fills the row, so it is split here.
        return RowSplit {
            drawn: start..overflow,
            next: overflow,
        };
    };
    let next = start + last_space + 1;
    let end = next - count_trailing_spaces(&clusters[start..next]);
    RowSplit {
        drawn: start..if end > start { end } else { next },
        next,
    }
}

/// The first cluster from `start` on that does not fit in `width` cells.
fn find_overflow(clusters: &[PortableCluster<'_>], start: usize, width: usize) -> usize {
    let mut used = 0;
    clusters[start..]
        .iter()
        .position(|cluster| {
            used += cluster.width;
            used > width
        })
        .map_or(clusters.len(), |position| start + position)
}

fn count_leading_spaces(clusters: &[PortableCluster<'_>]) -> usize {
    clusters
        .iter()
        .take_while(|cluster| is_breakable(cluster))
        .count()
}

fn count_trailing_spaces(clusters: &[PortableCluster<'_>]) -> usize {
    clusters
        .iter()
        .rev()
        .take_while(|cluster| is_breakable(cluster))
        .count()
}

/// Whether a row may break here: any whitespace but the kinds that ask not to
/// be broken at.
fn is_breakable(cluster: &PortableCluster<'_>) -> bool {
    cluster.text.chars().all(|character| {
        character.is_whitespace() && !matches!(character, '\u{A0}' | '\u{2007}' | '\u{202F}')
    })
}

fn create_row(
    source: &Line<'_>,
    joined: &JoinedLine<'_>,
    clusters: &[PortableCluster<'_>],
    row: RowSplit,
) -> WrappedRow {
    let drawn = &clusters[row.drawn];
    let mut width = 0;
    let cells = drawn
        .iter()
        .map(|cluster| {
            let column = width;
            width += u16::try_from(cluster.width).unwrap_or(u16::MAX);
            RowCell {
                column,
                source: cluster.source.clone(),
            }
        })
        .collect();
    let text_end = joined.text.len();
    WrappedRow {
        line: create_line_like(source, joined.to_spans(drawn)),
        source_range: match drawn {
            [first, .., last] => first.source.start..last.source.end,
            [only] => only.source.clone(),
            [] => 0..text_end,
        },
        next_start: clusters
            .get(row.next)
            .map_or(text_end, |next| next.source.start),
        cells,
        width,
    }
}

/// `line` without the first `num_bytes` bytes of its text.
fn skip_source<'a>(line: &'a Line<'_>, num_bytes: usize) -> Line<'a> {
    let mut num_left = num_bytes;
    let spans = line
        .spans
        .iter()
        .filter_map(|span| {
            let num_skipped = num_left.min(span.content.len());
            num_left -= num_skipped;
            let rest = &span.content[num_skipped..];
            (!rest.is_empty()).then(|| Span::styled(rest, span.style))
        })
        .collect();
    Line {
        style: line.style,
        alignment: line.alignment,
        spans,
    }
}

fn indent_line(line: Line<'static>, indent: u16) -> Line<'static> {
    let mut spans = Vec::new();
    push_text(&mut spans, &" ".repeat(usize::from(indent)), Style::new());
    for span in line.spans {
        push_text(&mut spans, &span.content, span.style);
    }
    Line { spans, ..line }
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets`

Expected: PASS, 38 unit tests, 1 in `app_theme`, 2 in `precompose`, 2 in
`redacted_debug` and 3 doc tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): wrap text with the way back to its source"
```

### Task 6: Fitting and shortening

**Files:**

- Create: `src/style/fit.rs`, `src/style/elide.rs`, `src/style/fit/tests.rs`,
  `src/style/elide/tests.rs`, all in `crates/avandar-tui-widgets/`
- Modify: `crates/avandar-tui-widgets/src/style/mod.rs`

- [ ] **Step 1: Write the failing tests**

In `crates/avandar-tui-widgets/src/style/mod.rs`, replace:

```rust
mod corpus;
```

with:

```rust
mod corpus;
pub mod elide;
pub mod fit;
```

In `crates/avandar-tui-widgets/src/style/mod.rs`, replace:

```rust

pub use oklab::{Oklab, shift_lightness};
```

with:

```rust

pub use elide::{elide_directory, elide_file_name};
pub use fit::{allocate_column_widths, join_to_width, truncate_line, truncate_to_width};
pub use oklab::{Oklab, shift_lightness};
```

Create `crates/avandar-tui-widgets/src/style/fit/tests.rs`:

```rust
//! Tests for cutting text and for sharing a width between columns.

use ratatui::style::{Color, Modifier, Stylize};

use super::*;
use crate::style::corpus::LINES;

fn drawn(line: &Line<'_>) -> String {
    line.to_string()
}

#[test]
fn text_that_fits_is_borrowed() {
    for text in ["", "report", "\u{6F22}\u{5B57}"] {
        assert!(matches!(truncate_to_width(text, 6), Cow::Borrowed(same) if same == text));
    }
}

#[test]
fn a_cut_text_ends_in_an_ellipsis_inside_the_width() {
    assert_eq!(truncate_to_width("report", 5), "repo…");
    assert_eq!(truncate_to_width("report", 1), "…");
    assert_eq!(truncate_to_width("report", 0), "");
    assert_eq!(
        truncate_to_width("\u{6F22}\u{5B57}\u{6F22}", 4),
        "\u{6F22}…"
    );
    assert_eq!(truncate_to_width("e\u{301}te\u{301}s", 3), "\u{E9}t…");
}

#[test]
fn a_line_is_cut_like_its_text() {
    for text in LINES {
        for middle in (0..=text.len()).filter(|&offset| text.is_char_boundary(offset)) {
            let (left, right) = text.split_at(middle);
            let line = Line::from(vec![Span::raw(left), Span::raw(right).red()]);
            for width in 0..=20 {
                let cut = drawn(&truncate_line(&line, width));
                assert_eq!(cut, truncate_to_width(text, width), "{text:?} {width}");
                assert!(cell_width(&cut) <= width);
            }
        }
    }
}

#[test]
fn the_ellipsis_takes_the_style_of_the_text_before_it() {
    let line = Line::from(vec!["one".red(), " two".bold()]).centered();
    assert_eq!(
        truncate_line(&line, 6),
        Line::from(vec!["one".red(), " t…".bold()]).centered()
    );
    assert_eq!(truncate_line(&line, 4), Line::from("one…".red()).centered());
    assert_eq!(truncate_line(&line, 1), Line::from("…".red()).centered());
    assert_eq!(truncate_line(&line, 0).spans, []);
}

#[test]
fn the_right_side_is_against_the_edge() {
    let left = Line::from("name");
    let right = Line::from("3 of 12".dim());
    let join = |width| drawn(&join_to_width(&left, &right, width));
    assert_eq!(join(14), "name   3 of 12");
    assert_eq!(join(12), "name 3 of 12");
    assert_eq!(join(11), "na… 3 of 12");
    assert_eq!(join(9), "… 3 of 12");
    assert_eq!(join(8), "name");
    assert_eq!(join(3), "na…");
    assert_eq!(join(0), "");
}

#[test]
fn an_empty_side_leaves_the_row_to_the_other() {
    let empty = Line::default();
    let text = Line::from("text");
    assert_eq!(drawn(&join_to_width(&empty, &text, 6)), "  text");
    assert_eq!(drawn(&join_to_width(&empty, &text, 4)), "text");
    assert_eq!(drawn(&join_to_width(&empty, &text, 3)), "");
    assert_eq!(drawn(&join_to_width(&text, &empty, 6)), "text");
}

#[test]
fn both_sides_keep_the_style_of_their_line() {
    let left = Line::from("a").red();
    let right = Line::from("b".bold()).blue();
    let bold_blue = Style::new().fg(Color::Blue).add_modifier(Modifier::BOLD);
    assert_eq!(
        join_to_width(&left, &right, 4),
        Line::from(vec![
            "a".red(),
            Span::raw("  "),
            Span::styled("b", bold_blue)
        ])
    );
}

#[test]
fn a_narrow_column_leaves_its_share_to_the_wide_ones() {
    assert_eq!(allocate_column_widths(&[4, 40, 9], 30), [4, 17, 9]);
    assert_eq!(allocate_column_widths(&[3, 5, 7], 40), [3, 5, 7]);
    assert_eq!(allocate_column_widths(&[10, 10, 10], 20), [6, 7, 7]);
    assert_eq!(allocate_column_widths(&[50], 20), [20]);
    assert_eq!(allocate_column_widths(&[], 20), [0_u16; 0]);
}

#[test]
fn every_column_keeps_one_cell() {
    assert_eq!(allocate_column_widths(&[5, 5, 5], 2), [1, 1, 1]);
    assert_eq!(allocate_column_widths(&[0, 9], 5), [1, 4]);
    assert_eq!(allocate_column_widths(&[9, 9], 0), [1, 1]);
}

#[test]
fn columns_never_take_more_than_there_is() {
    let samples = [0, 1, 2, 7, 30, u16::MAX];
    for first in samples {
        for second in samples {
            for third in samples {
                for available in [3, 4, 10, 61, 200, u16::MAX] {
                    let widths = allocate_column_widths(&[first, second, third], available);
                    let total: usize = widths.iter().copied().map(usize::from).sum();
                    assert!(total <= usize::from(available));
                    assert!(widths.iter().all(|&width| width > 0));
                }
            }
        }
    }
}
```

Create `crates/avandar-tui-widgets/src/style/elide/tests.rs`:

```rust
//! Tests for shortening names and paths in the middle.

use super::*;
use crate::style::corpus::LINES;

#[test]
fn a_file_name_keeps_its_start_and_its_extension() {
    let name = "quarterly-report.pdf";
    assert_eq!(elide_file_name(name, 20), name);
    assert_eq!(elide_file_name(name, 17), "quarterly-re….pdf");
    assert_eq!(elide_file_name(name, 6), "q….pdf");
    assert_eq!(elide_file_name("archive.tar.gz", 9), "archi….gz");
}

#[test]
fn a_name_without_room_for_its_extension_is_cut_at_the_end() {
    assert_eq!(elide_file_name("quarterly-report.pdf", 5), "quar…");
    assert_eq!(elide_file_name("quarterly-report.pdf", 1), "…");
    assert_eq!(elide_file_name("quarterly-report.pdf", 0), "");
    assert_eq!(
        elide_file_name("\u{6F22}\u{5B57}.pdf", 6),
        "\u{6F22}\u{5B57}.…"
    );
}

#[test]
fn a_name_without_an_extension_is_cut_at_the_end() {
    assert_eq!(elide_file_name("Makefile.", 6), "Makef…");
    assert_eq!(elide_file_name(".gitignore", 6), ".giti…");
    assert_eq!(elide_file_name("README", 4), "REA…");
}

#[test]
fn a_path_keeps_its_first_part_and_the_most_of_its_end() {
    let path = "notes/archive/meetings/2026/june";
    assert_eq!(elide_directory(path, 40), path);
    assert_eq!(elide_directory(path, 31), "notes/…/meetings/2026/june");
    assert_eq!(elide_directory(path, 17), "notes/…/2026/june");
    assert_eq!(elide_directory(path, 16), "notes/…/june");
    assert_eq!(elide_directory(path, 11), "notes/…/ju…");
}

#[test]
fn a_path_without_room_for_both_ends_is_cut_at_the_end() {
    let path = "notes/archive/meetings/2026/june";
    assert_eq!(elide_directory(path, 9), "notes/ar…");
    assert_eq!(elide_directory(path, 0), "");
    assert_eq!(elide_directory("notes/averylongname", 9), "notes/av…");
    assert_eq!(elide_directory("averylongname", 5), "aver…");
}

#[test]
fn slashes_at_the_ends_belong_to_their_parts() {
    assert_eq!(elide_directory("/usr/local/share/doc", 12), "/usr/…/doc");
    assert_eq!(elide_directory("usr/local/share/doc/", 12), "usr/…/doc/");
    assert_eq!(
        elide_directory("\u{E9}t\u{E9}/local/share/doc", 12),
        "\u{E9}t\u{E9}/…/doc"
    );
}

#[test]
fn nothing_is_ever_wider_than_asked() {
    let paths = [
        "/",
        "//",
        "a//b//c",
        "\u{6F22}/\u{5B57}/\u{6F22}\u{5B57}/x.y",
    ];
    for text in LINES.iter().chain(&paths) {
        for width in 0..=30 {
            assert!(cell_width(&elide_file_name(text, width)) <= width);
            assert!(cell_width(&elide_directory(text, width)) <= width);
        }
    }
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets`

Expected: FAIL with `error[E0583]: file not found for module` for `elide` and
`fit`.

- [ ] **Step 3: Write the two modules**

Create `crates/avandar-tui-widgets/src/style/fit.rs`:

```rust
//! Cutting text to a number of cells, and sharing a width between columns.
//!
//! Every function returns portable text, worked out over the whole text or
//! line, so it is for text that is drawn.

use std::borrow::Cow;

use ratatui::style::Style;
use ratatui::text::{Line, Span};
use unicode_segmentation::UnicodeSegmentation;

use super::portable::{JoinedLine, PortableCluster, create_line_like, push_text};
use super::width::{cell_width, cluster_width, text_to_portable};

#[cfg(test)]
mod tests;

/// What stands for text that was cut.
pub(super) const ELLIPSIS: &str = "…";

/// `text` cut to `width` cells, ending in `…` when anything was cut.
///
/// ```
/// use avandar_tui_widgets::style::fit::truncate_to_width;
///
/// assert_eq!(truncate_to_width("quarterly report", 10), "quarterly…");
/// assert_eq!(truncate_to_width("report", 10), "report");
/// ```
#[must_use]
pub fn truncate_to_width(text: &str, width: usize) -> Cow<'_, str> {
    let portable = text_to_portable(text);
    if cell_width(&portable) <= width {
        return portable;
    }
    let Some(room) = width.checked_sub(1) else {
        return Cow::Borrowed("");
    };
    Cow::Owned(format!("{}{ELLIPSIS}", take_cells(&portable, room)))
}

/// `line` cut the same way. Every span keeps its style, and the `…` takes the
/// style of the text it follows.
#[must_use]
pub fn truncate_line(line: &Line<'_>, width: usize) -> Line<'static> {
    let joined = JoinedLine::from_line(line);
    let clusters = joined.clusters(usize::MAX);
    if count_cells(&clusters) <= width {
        return create_line_like(line, joined.to_spans(&clusters));
    }
    let Some(room) = width.checked_sub(1) else {
        return create_line_like(line, Vec::new());
    };
    let kept = &clusters[..count_fitting(clusters.iter().map(|cluster| cluster.width), room)];
    let mut spans = joined.to_spans(kept);
    let style = spans
        .last()
        .map_or_else(|| joined.style_at(0), |span| span.style);
    push_text(&mut spans, ELLIPSIS, style);
    create_line_like(line, spans)
}

/// `left` and `right` on one row, `right` against the edge. `left` is cut
/// first. When there is no room for both and a space, `right` is left out.
#[must_use]
pub fn join_to_width(left: &Line<'_>, right: &Line<'_>, width: u16) -> Line<'static> {
    let width = usize::from(width);
    let right = truncate_line(right, usize::MAX);
    let left_width = line_width(&truncate_line(left, usize::MAX));
    let right_width = line_width(&right);
    // The space between the two, and as much of the left text.
    let space = usize::from(left_width > 0);
    if right_width == 0 || right_width + space + space > width {
        return truncate_line(left, width);
    }
    let room = width - right_width;
    let left = truncate_line(left, room - space);
    let gap = " ".repeat(room - line_width(&left));
    let mut spans = Vec::new();
    push_line(&mut spans, &left);
    push_text(&mut spans, &gap, Style::new());
    push_line(&mut spans, &right);
    Line::from(spans)
}

/// Widths for columns whose content needs `natural_widths`.
///
/// The narrowest column is served first. Each gets the smaller of what it
/// needs and an equal share of what is left, and at least 1, so what a narrow
/// column does not use goes to the wider ones. Subtract the gaps between the
/// columns from `available_width` first.
///
/// ```
/// use avandar_tui_widgets::style::fit::allocate_column_widths;
///
/// assert_eq!(allocate_column_widths(&[4, 40, 9], 30), [4, 17, 9]);
/// ```
#[must_use]
pub fn allocate_column_widths(natural_widths: &[u16], available_width: u16) -> Vec<u16> {
    let mut narrowest_first: Vec<usize> = (0..natural_widths.len()).collect();
    narrowest_first.sort_by_key(|&column| natural_widths[column]);
    let mut widths = vec![1; natural_widths.len()];
    let mut cells_left = usize::from(available_width);
    for (num_served, column) in narrowest_first.into_iter().enumerate() {
        let share = cells_left / (natural_widths.len() - num_served);
        let share = u16::try_from(share).unwrap_or(u16::MAX);
        let width = natural_widths[column].min(share).max(1);
        widths[column] = width;
        cells_left = cells_left.saturating_sub(usize::from(width));
    }
    widths
}

/// The longest start of `text` that takes no more than `width` cells.
pub(super) fn take_cells(text: &str, width: usize) -> &str {
    let clusters = || text.graphemes(true);
    let num_kept = count_fitting(clusters().map(cluster_width), width);
    let num_bytes = clusters().take(num_kept).map(str::len).sum();
    &text[..num_bytes]
}

/// How many of the first `widths` fit in `room` cells together.
fn count_fitting(widths: impl Iterator<Item = usize>, room: usize) -> usize {
    let mut used = 0;
    widths
        .take_while(|width| {
            used += width;
            used <= room
        })
        .count()
}

fn count_cells(clusters: &[PortableCluster<'_>]) -> usize {
    clusters.iter().map(|cluster| cluster.width).sum()
}

fn line_width(line: &Line<'_>) -> usize {
    line.spans
        .iter()
        .map(|span| cell_width(&span.content))
        .sum()
}

/// The spans of `line` at the end of `spans`, with the style of the line in
/// each of them.
fn push_line(spans: &mut Vec<Span<'static>>, line: &Line<'_>) {
    for span in &line.spans {
        push_text(spans, &span.content, line.style.patch(span.style));
    }
}
```

Create `crates/avandar-tui-widgets/src/style/elide.rs`:

```rust
//! Shortening file names and paths in the middle, where they say least.

use super::fit::{ELLIPSIS, take_cells, truncate_to_width};
use super::width::{cell_width, text_to_portable};

#[cfg(test)]
mod tests;

/// A file name cut in the middle, keeping its start and its whole extension:
/// `quarterly-re….pdf`.
///
/// When not one character of the name fits beside the extension, the name is
/// cut at its end.
///
/// ```
/// use avandar_tui_widgets::style::elide::elide_file_name;
///
/// assert_eq!(elide_file_name("quarterly-report.pdf", 17), "quarterly-re….pdf");
/// ```
#[must_use]
pub fn elide_file_name(name: &str, width: usize) -> String {
    let name = text_to_portable(name);
    if cell_width(&name) <= width {
        return name.into_owned();
    }
    let (stem, extension) = split_extension(&name);
    let start = width
        .checked_sub(cell_width(extension) + 1)
        .map_or("", |room| take_cells(stem, room));
    if start.is_empty() || extension.is_empty() {
        return truncate_to_width(&name, width).into_owned();
    }
    format!("{start}{ELLIPSIS}{extension}")
}

/// A directory path cut in the middle, keeping its first part and as much of
/// its end as fits: `notes/…/2026/june`. Separators are `/`.
///
/// When the first part and one character of the last do not fit, the path is
/// cut at its end.
///
/// ```
/// use avandar_tui_widgets::style::elide::elide_directory;
///
/// let path = "notes/archive/meetings/2026/june";
/// assert_eq!(elide_directory(path, 17), "notes/…/2026/june");
/// ```
#[must_use]
pub fn elide_directory(path: &str, width: usize) -> String {
    let path = text_to_portable(path);
    if cell_width(&path) <= width {
        return path.into_owned();
    }
    elide_middle(&path, width).unwrap_or_else(|| truncate_to_width(&path, width).into_owned())
}

/// `None` when nothing between the first and the last part can be left out, or
/// when that is not enough.
fn elide_middle(path: &str, width: usize) -> Option<String> {
    let (first_end, _) = path
        .char_indices()
        .skip(1)
        .find(|(_, character)| *character == '/')?;
    let head = &path[..first_end];
    let starts: Vec<usize> = path
        .trim_end_matches('/')
        .match_indices('/')
        .map(|(position, _)| position + 1)
        .filter(|&start| start > first_end + 1)
        .collect();
    let room = width.checked_sub(cell_width(head) + cell_width("/…/"))?;
    let tail = starts
        .iter()
        .map(|&start| &path[start..])
        .find(|tail| cell_width(tail) <= room)
        .map(str::to_owned);
    let tail = match tail {
        Some(tail) => tail,
        None => truncate_last_part(&path[*starts.last()?..], room)?,
    };
    Some(format!("{head}/{ELLIPSIS}/{tail}"))
}

/// The start of the last part, when at least one character of it fits.
fn truncate_last_part(part: &str, room: usize) -> Option<String> {
    let start = take_cells(part, room.checked_sub(1)?);
    (!start.is_empty()).then(|| format!("{start}{ELLIPSIS}"))
}

/// `name` before and from the dot of its extension. A name that starts with
/// its only dot has none.
fn split_extension(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(dot) if dot > 0 && dot + 1 < name.len() => name.split_at(dot),
        _ => (name, ""),
    }
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets`

Expected: PASS, 55 unit tests, 1 in `app_theme`, 2 in `precompose`, 2 in
`redacted_debug` and 7 doc tests.

- [ ] **Step 5: Commit**

```sh
git add crates/avandar-tui-widgets
git commit -m "feat(widgets): fit and shorten text"
```

### Task 7: The measured glyphs, and a module that stands alone

**Files:**

- Create: `src/style/glyph.rs`, `src/style/glyph/tests.rs`,
  `tests/measured_glyphs.rs`, `tests/style_isolation.rs`, all in
  `crates/avandar-tui-widgets/`
- Modify: `crates/avandar-tui-widgets/Cargo.toml`, `src/style/mod.rs`,
  `Cargo.lock`

- [ ] **Step 1: Write the failing tests**

`tests/measured_glyphs.rs` goes through every character there is: one is on the
list exactly when it has a sample of one cell in all thirteen files of
`rig/expected`. It reads files outside the crate, so the manifest leaves it out
of the package.

In `crates/avandar-tui-widgets/Cargo.toml`, replace:

```toml
[dev-dependencies]
```

with:

```toml
[dev-dependencies]
serde_json.workspace = true
```

In `crates/avandar-tui-widgets/src/style/mod.rs`, replace:

```rust
pub mod fit;
```

with:

```rust
pub mod fit;
pub mod glyph;
```

In `crates/avandar-tui-widgets/src/style/mod.rs`, replace:

```rust
pub use fit::{allocate_column_widths, join_to_width, truncate_line, truncate_to_width};
```

with:

```rust
pub use fit::{allocate_column_widths, join_to_width, truncate_line, truncate_to_width};
pub use glyph::find_unmeasured_glyph;
```

Create `crates/avandar-tui-widgets/src/style/glyph/tests.rs`:

```rust
//! Tests for finding a character no measurement covers.

use super::*;

#[test]
fn printable_ascii_is_covered() {
    let ascii: String = (' '..='~').collect();
    assert_eq!(find_unmeasured_glyph(&ascii), None);
    assert_eq!(find_unmeasured_glyph(""), None);
}

#[test]
fn the_first_uncovered_character_is_the_answer() {
    assert_eq!(find_unmeasured_glyph("▸ Up/Down ↑↓"), Some('↑'));
    assert_eq!(find_unmeasured_glyph("a\tb"), Some('\t'));
    assert_eq!(find_unmeasured_glyph("▎│…"), None);
}
```

Create `crates/avandar-tui-widgets/tests/measured_glyphs.rs`:

```rust
//! The crate's list of measured glyphs and its portable forms, compared with
//! what thirteen terminal configurations answered.
//!
//! The answers are in `rig/` of the repository, so this test is not part of
//! the published package.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use avandar_tui_widgets::style::glyph::find_unmeasured_glyph;
use avandar_tui_widgets::style::width::{cell_width, text_to_portable};
use serde_json::Value;

/// Two letters that make a flag take 4 cells in the Windows console and 2
/// elsewhere. They are left alone, and `docs/widgets.md` names the limit.
const NOT_CLAIMED: [&str; 1] = ["regional_flag_us"];

struct Sample {
    name: String,
    text: String,
    /// The cells it took in each configuration.
    cells: BTreeSet<u64>,
}

fn rig_path(relative_path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../rig")
        .join(relative_path)
}

fn read_json(path: &Path) -> Value {
    let text = fs::read_to_string(path).expect("a readable file");
    serde_json::from_str(&text).expect("valid JSON")
}

fn parse_code_points(sample: &Value) -> String {
    let code_points = sample["code_points"].as_array().expect("code points");
    code_points
        .iter()
        .map(|code_point| {
            let digits = code_point.as_str().expect("a code point");
            let number = u32::from_str_radix(digits, 16).expect("a hexadecimal number");
            char::from_u32(number).expect("a character")
        })
        .collect()
}

/// Every sample of the probe, by its text.
fn read_samples() -> BTreeMap<String, Sample> {
    let baselines: Vec<Value> = fs::read_dir(rig_path("expected"))
        .expect("the expected answers")
        .map(|entry| read_json(&entry.expect("a file").path()))
        .collect();
    let samples = read_json(&rig_path("width-samples.json"));
    let samples = samples.as_array().expect("a list of samples");
    samples
        .iter()
        .map(|sample| {
            let name = sample["name"].as_str().expect("a name").to_owned();
            let text = parse_code_points(sample);
            let cells = baselines
                .iter()
                .map(|baseline| {
                    let cells = &baseline["widths"]["samples"][&name];
                    cells.as_u64().expect("a measured sample")
                })
                .collect();
            (text.clone(), Sample { name, text, cells })
        })
        .collect()
}

#[test]
fn a_character_is_covered_exactly_when_it_was_measured_as_one_cell() {
    let samples = read_samples();
    for character in '\0'..=char::MAX {
        let text = character.to_string();
        let is_measured = samples
            .get(&text)
            .is_some_and(|sample| sample.cells == BTreeSet::from([1]));
        let is_expected = matches!(character, ' '..='~') || is_measured;
        let is_covered = find_unmeasured_glyph(&text).is_none();
        assert_eq!(is_covered, is_expected, "U+{:04X}", u32::from(character));
    }
}

#[test]
fn a_family_is_drawn_as_its_first_person_in_two_cells() {
    let samples = read_samples();
    let find = |name: &str| {
        let mut all = samples.values();
        all.find(|sample| sample.name == name).expect("the sample")
    };
    let first_person = find("family_first_person");
    assert_eq!(
        text_to_portable(&find("family_zwj").text),
        first_person.text
    );
    assert_eq!(first_person.cells, BTreeSet::from([2]));
}

#[test]
fn portable_text_is_as_wide_as_every_terminal_draws_it() {
    let samples = read_samples();
    for sample in samples.values() {
        let portable = text_to_portable(&sample.text);
        if portable.is_empty() || NOT_CLAIMED.contains(&sample.name.as_str()) {
            continue;
        }
        let measured = samples
            .get(&*portable)
            .unwrap_or_else(|| panic!("no sample for the portable form of {}", sample.name));
        let width = u64::try_from(cell_width(&portable)).expect("a short text");
        assert_eq!(measured.cells, BTreeSet::from([width]), "{}", sample.name);
    }
}
```

Create `crates/avandar-tui-widgets/tests/style_isolation.rs`:

```rust
//! `src/style` needs nothing else of this crate, so it can move out whole.

use std::fs;
use std::path::{Path, PathBuf};

/// Crates and tools the style files may name.
const ALLOWED_CRATES: [&str; 4] = ["std", "ratatui", "unicode_segmentation", "rustfmt"];

/// Types with paths of their own, such as `char::MAX`.
const PRIMITIVES: [&str; 8] = ["char", "str", "u8", "u16", "u32", "u64", "usize", "f64"];

/// The first two names of a path in the code, and its line.
struct PathStart<'a> {
    line_number: usize,
    head: &'a str,
    second: &'a str,
}

/// `source` without comments and without what is between quotes. Lines keep
/// their numbers.
fn strip_comments_and_quotes(source: &str) -> String {
    let mut code = String::new();
    let mut rest = source;
    while let Some(character) = rest.chars().next() {
        let num_left_out = if rest.starts_with("//") {
            rest.find('\n').unwrap_or(rest.len())
        } else if rest.starts_with("/*") {
            rest.find("*/").map_or(rest.len(), |end| end + 2)
        } else if character == '"' || opens_character(rest) {
            count_quoted_bytes(rest, character)
        } else {
            code.push(character);
            rest = &rest[character.len_utf8()..];
            continue;
        };
        let (left_out, remaining) = rest.split_at(num_left_out);
        code.extend(left_out.matches('\n'));
        rest = remaining;
    }
    code
}

/// Whether `text` starts with a quoted character, and not with a lifetime.
fn opens_character(text: &str) -> bool {
    let mut characters = text.chars();
    characters.next() == Some('\'')
        && (characters.next() == Some('\\') || characters.next() == Some('\''))
}

/// The bytes of a quoted text with its quotes, past escaped characters.
fn count_quoted_bytes(text: &str, quote: char) -> usize {
    let mut characters = text.char_indices().skip(1);
    while let Some((position, character)) = characters.next() {
        if character == '\\' {
            characters.next();
        } else if character == quote {
            return position + 1;
        }
    }
    text.len()
}

const fn is_name_character(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

fn last_name(text: &str) -> &str {
    let start = text
        .rfind(|character| !is_name_character(character))
        .map_or(0, |position| position + 1);
    &text[start..]
}

fn first_name(text: &str) -> &str {
    let end = text
        .find(|character| !is_name_character(character))
        .unwrap_or(text.len());
    &text[..end]
}

fn find_path_starts(code: &str) -> Vec<PathStart<'_>> {
    let mut starts = Vec::new();
    for (index, line) in code.lines().enumerate() {
        for (position, separator) in line.match_indices("::") {
            let head = last_name(&line[..position]);
            if !line[..position - head.len()].ends_with(separator) {
                starts.push(PathStart {
                    line_number: index + 1,
                    head,
                    second: first_name(&line[position + separator.len()..]),
                });
            }
        }
    }
    starts
}

/// What is wrong with a path in the style file `file_name`, if anything.
fn find_fault(file_name: &str, code: &str, path: &PathStart<'_>) -> Option<&'static str> {
    let leaves_folder = match path.head {
        "crate" => path.second != "style",
        "super" => path.second == "super" || file_name == "mod.rs",
        _ => false,
    };
    if leaves_folder {
        return Some("leaves the style folder");
    }
    let head = path.head;
    let is_known = matches!(head, "" | "crate" | "super" | "self")
        || head.starts_with(|character: char| character.is_uppercase())
        || ALLOWED_CRATES.contains(&head)
        || PRIMITIVES.contains(&head)
        // A module the file declares, or one it imports by name.
        || code.contains(&format!("mod {head};"))
        || code.contains(&format!("::{head};"));
    (!is_known).then_some("names another crate")
}

fn find_faults(file_name: &str, source: &str) -> Vec<String> {
    let code = strip_comments_and_quotes(source);
    find_path_starts(&code)
        .iter()
        .filter_map(|path| {
            let fault = find_fault(file_name, &code, path)?;
            let (line, head, second) = (path.line_number, path.head, path.second);
            Some(format!("{file_name}:{line}: {head}::{second} {fault}"))
        })
        .collect()
}

fn list_rust_files(directory: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in fs::read_dir(directory).expect("the style folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            files.extend(list_rust_files(&path));
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
    files
}

#[test]
fn style_names_nothing_outside_its_folder() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/style");
    let files = list_rust_files(&folder);
    assert!(files.contains(&folder.join("mod.rs")));
    let faults: Vec<String> = files
        .iter()
        .flat_map(|path| {
            let relative_path = path.strip_prefix(&folder).expect("a file in the folder");
            let source = fs::read_to_string(path).expect("a readable file");
            find_faults(&relative_path.to_string_lossy(), &source)
        })
        .collect();
    assert_eq!(faults.join("\n"), "");
}

#[test]
fn every_way_out_of_the_folder_is_found() {
    let source = concat!(
        "//! crate::layout in a comment\n",
        "use crate::style::theme::Theme;\n",
        "use crate::error::WidgetsError;\n",
        "/* super::super::a\n */ use super::super::command;\n",
        "const TEXT: &str = \"crossterm::event\";\n",
        "fn read<'a>(key: &'a crossterm::event::KeyEvent) -> char { char::from(b'a') }\n",
        "const QUOTE: char = '\"'; use std::fmt; fn show(_: fmt::Error) {}\n",
    );
    assert_eq!(
        find_faults("theme.rs", source),
        [
            "theme.rs:3: crate::error leaves the style folder",
            "theme.rs:5: super::super leaves the style folder",
            "theme.rs:7: crossterm::event names another crate",
        ]
    );
    assert_eq!(
        find_faults(
            "mod.rs",
            "mod width;\npub use width::cell_width;\nuse super::draw;\n"
        ),
        ["mod.rs:3: super::draw leaves the style folder"]
    );
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p avandar-tui-widgets`

Expected: FAIL with ``error[E0583]: file not found for module `glyph` ``.

- [ ] **Step 3: Write the list**

A glyph that Task 1 took out is left out here too.

Create `crates/avandar-tui-widgets/src/style/glyph.rs`:

```rust
//! The characters every supported terminal was measured to draw in one cell.
//!
//! A part draws nothing else on its own account, so its columns line up in
//! every terminal. A crate that draws runs [`find_unmeasured_glyph`] over its
//! constants in a test.

#[cfg(test)]
mod tests;

/// Every character but printable ASCII that took one cell in all thirteen
/// measured configurations. `tests/measured_glyphs.rs` compares this list with
/// the measurements, in both directions.
#[rustfmt::skip]
const MEASURED: &[char] = &[
    // Punctuation and markers.
    '…', '·', '›', '▸', '▾', '•', '\u{2014}',
    // Light and heavy box drawing.
    '─', '│', '┌', '┐', '└', '┘', '├', '┤', '┬', '┴', '┼',
    '━', '┃', '┏', '┓', '┗', '┛',
    // Horizontal eighths of a cell, then vertical ones, then the full block.
    '▏', '▎', '▍', '▌', '▋', '▊', '▉',
    '▁', '▂', '▃', '▄', '▅', '▆', '▇',
    '█',
    // One Braille dot, all eight, and a private-use icon.
    '\u{2801}', '\u{28FF}', '\u{E0B0}',
    // What portable text is made of: an accented letter, a heart, a flag.
    'é', '\u{2764}', '\u{1F3F3}',
];

/// The first character of `text` that no terminal measurement covers.
///
/// ```
/// use avandar_tui_widgets::style::glyph::find_unmeasured_glyph;
///
/// assert_eq!(find_unmeasured_glyph("▸ open"), None);
/// assert_eq!(find_unmeasured_glyph("✓ done"), Some('✓'));
/// ```
#[must_use]
pub fn find_unmeasured_glyph(text: &str) -> Option<char> {
    text.chars()
        .find(|character| !matches!(character, ' '..='~') && !MEASURED.contains(character))
}
```

- [ ] **Step 4: Run them again**

Run: `cargo test -p avandar-tui-widgets`

Expected: PASS, 57 unit tests, 1 in `app_theme`, 3 in `measured_glyphs`, 2 in
`precompose`, 2 in `redacted_debug`, 2 in `style_isolation` and 8 doc tests.

- [ ] **Step 5: Commit**

```sh
git add Cargo.lock crates/avandar-tui-widgets
git commit -m "feat(widgets): list the glyphs every terminal draws in one cell"
```

### Task 8: The umbrella, the lint and the dependency check

**Files:**

- Create: `crates/avandar-tui-kit/tests/widgets.rs`,
  `scripts/ci/test/widgets_dependencies.test.mjs`
- Modify: `crates/avandar-tui-kit/Cargo.toml`, `crates/avandar-tui-kit/src/lib.rs`,
  `Cargo.lock`, `clippy.toml`, `scripts/ci/check-features.sh`

- [ ] **Step 1: Write the failing tests**

Create `crates/avandar-tui-kit/tests/widgets.rs`:

```rust
//! The umbrella widgets feature exposes the standalone style module.
#![cfg(feature = "widgets")]

use avandar_tui_kit::widgets::style::width::{cell_width, text_to_portable};
use avandar_tui_kit::widgets::{Palette, Theme};

#[test]
fn umbrella_widgets_reexport_is_usable() {
    let theme = Theme::from_background(None, false);
    assert_eq!(theme.palette(), Palette::Unknown);
    assert_eq!(cell_width(&text_to_portable("e\u{301}t\u{E9}")), 3);
}
```

Create `scripts/ci/test/widgets_dependencies.test.mjs`:

```js
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { after, before, test } from 'node:test';
import { fileURLToPath } from 'node:url';

const SCRIPT = fileURLToPath(new URL('../check-features.sh', import.meta.url));
const MANIFEST = fileURLToPath(
  new URL('../../../crates/avandar-tui-widgets/Cargo.toml', import.meta.url),
);
const METADATA = {
  packages: [
    { name: 'avandar-tui-widgets', manifest_path: MANIFEST, publish: null, features: {} },
  ],
};
const EXPECTED_TREE = [
  'avandar-tui-widgets v0.1.0 (/workspace)',
  'crossterm v0.29.0',
  'ratatui v0.30.2',
  'unicode-segmentation v1.13.3',
];
const FAKE_CARGO = `#!/usr/bin/env bash
case "$1" in
  metadata) printf '%s\\n' "$FAKE_METADATA" ;;
  tree) printf '%s\\n' "$FAKE_TREE" ;;
esac
`;

let binDirectory;

before(() => {
  binDirectory = mkdtempSync(path.join(tmpdir(), 'tuikit-features-'));
  const cargo = path.join(binDirectory, 'cargo');
  writeFileSync(cargo, FAKE_CARGO);
  chmodSync(cargo, 0o755);
});

after(() => rmSync(binDirectory, { recursive: true, force: true }));

function checkFeatures(treeLines) {
  return spawnSync(SCRIPT, [], {
    encoding: 'utf8',
    env: {
      ...process.env,
      PATH: `${binDirectory}:${process.env.PATH}`,
      FAKE_METADATA: JSON.stringify(METADATA),
      FAKE_TREE: treeLines.join('\n'),
    },
  });
}

test('the widgets crate without features has three dependencies', () => {
  const result = checkFeatures(EXPECTED_TREE);
  assert.equal(result.status, 0, result.stderr);
});

test('a dependency that is not behind a feature is refused and named', () => {
  const result = checkFeatures([...EXPECTED_TREE, 'walkdir v2.5.0']);
  assert.notEqual(result.status, 0);
  assert.match(result.stderr, /walkdir/);
});
```

- [ ] **Step 2: Run them**

```sh
cargo test -p avandar-tui-kit --features widgets --test widgets
node --test scripts/ci/test/widgets_dependencies.test.mjs
```

Expected: both FAIL. Cargo says that `avandar-tui-kit` does not contain the
feature `widgets`. Node reports 1 passed and 1 failed: `a dependency that is not
behind a feature is refused and named`.

- [ ] **Step 3: Add the feature**

In `crates/avandar-tui-kit/Cargo.toml`, after:

```toml
mouse = ["dep:ratatui-mouse"]
```

add:

```toml
widgets = ["dep:avandar-tui-widgets"]
```

In `crates/avandar-tui-kit/Cargo.toml`, after:

```toml
[dependencies]
```

add:

```toml
avandar-tui-widgets = { workspace = true, optional = true }
```

In `crates/avandar-tui-kit/src/lib.rs`, after:

```rust
pub use ratatui_mouse as mouse;
```

add:

```rust

/// Theme roles, text width, wrapping and fitting.
#[cfg(feature = "widgets")]
pub use avandar_tui_widgets as widgets;
```

- [ ] **Step 4: Point the lint at the one measure of width**

In `clippy.toml`, replace:

```toml
# Selection columns must match ratatui buffer cells per grapheme.
disallowed-methods = [
    { path = "unicode_width::UnicodeWidthStr::width", reason = "Use ratatui::buffer::CellWidth per grapheme." },
    { path = "unicode_width::UnicodeWidthChar::width", reason = "Use ratatui::buffer::CellWidth per grapheme." },
    { path = "ratatui_core::text::span::Span::width", reason = "Use ratatui::buffer::CellWidth per grapheme." },
    { path = "ratatui_core::text::line::Line::width", reason = "Use ratatui::buffer::CellWidth per grapheme." },
```

with:

```toml
# Text is measured cluster by cluster, the way ratatui places it in a buffer.
# `avandar_tui_widgets::style::width::cell_width` does that. A crate that does
# not depend on the widgets crate sums `ratatui::buffer::CellWidth` per grapheme.
disallowed-methods = [
    { path = "unicode_width::UnicodeWidthStr::width", reason = "Use avandar_tui_widgets::style::width::cell_width." },
    { path = "unicode_width::UnicodeWidthChar::width", reason = "Use avandar_tui_widgets::style::width::cell_width." },
    { path = "ratatui_core::text::span::Span::width", reason = "Use avandar_tui_widgets::style::width::cell_width." },
    { path = "ratatui_core::text::line::Line::width", reason = "Use avandar_tui_widgets::style::width::cell_width." },
    { path = "ratatui_core::text::text::Text::width", reason = "Use avandar_tui_widgets::style::width::cell_width." },
```

- [ ] **Step 5: Check the dependencies**

In `scripts/ci/check-features.sh`, replace:

```sh

parse_arguments "$@"
```

with:

```sh

# Three crates depend on avandar-tui-widgets for its style module alone, so
# without features it has to stay this light.
check_widgets_dependencies() {
  local workspace_dir="$1" rows_text="$2"
  local expected="crossterm ratatui unicode-segmentation" actual
  local cargo_args=(tree -p avandar-tui-widgets --no-default-features --edges normal --target all --depth 1)
  [[ "$rows_text" == *avandar-tui-widgets* ]] || return 0
  log_info "cargo ${cargo_args[*]}"
  actual="$(cd "$workspace_dir" && cargo "${cargo_args[@]}" --prefix none | sed 1d | cut -d ' ' -f 1 | sort | xargs)"
  [ "$actual" = "$expected" ] || fail_error \
    "avandar-tui-widgets without features depends on '$actual', not on '$expected'." \
    "Put the new dependency behind a feature of avandar-tui-widgets."
}

parse_arguments "$@"
```

In `scripts/ci/check-features.sh`, replace:

```sh
feature_rows="$(build_feature_check_rows "$metadata_output" "$workspace_directory")"
```

with:

```sh
feature_rows="$(build_feature_check_rows "$metadata_output" "$workspace_directory")"
check_widgets_dependencies "$workspace_directory" "$feature_rows"
```

- [ ] **Step 6: Run them again**

```sh
cargo test -p avandar-tui-kit --features widgets --test widgets
node --test scripts/ci/test/widgets_dependencies.test.mjs
```

Expected: both PASS, 1 test and 2 tests.

- [ ] **Step 7: Commit**

```sh
git add Cargo.lock clippy.toml crates/avandar-tui-kit scripts/ci
git commit -m "feat(kit): add the widgets feature"
```

### Task 9: Finish

**Files:**

- Create: `crates/avandar-tui-widgets/README.md`, `docs/widgets.md`
- Modify: `crates/avandar-tui-widgets/src/lib.rs`, `README.md`,
  `docs/architecture.md`, `docs/terminals.md`
- Delete: `docs/plans/m4-style.md`

- [ ] **Step 1: Write the docs**

The crate's page. Its examples are compiled as doc tests.

Create `crates/avandar-tui-widgets/README.md`:

````markdown
# avandar-tui-widgets

Parts for terminal apps built with [ratatui](https://ratatui.rs) and crossterm.
Today it has one module, `style`: a theme of semantic roles, one way to measure
text, and wrapping, cutting and copying that give the same result in every
terminal. More parts are being added.

If your app only needs a list, a table or a gauge, use the widgets in ratatui.
This crate is for the parts around them.

There are no default features. The dependencies are ratatui without its default
features, crossterm and unicode-segmentation. Rust 1.88, ratatui 0.30 and
crossterm 0.29 are required. The `avandar-tui-kit` umbrella has this crate as
`avandar_tui_kit::widgets`, behind its `widgets` feature.

## Colors by role

Ask the theme for a role and never for a color. The terminal's background
decides between a dark and a light palette, a third one reads on both while the
answer is missing, and a fourth has no color at all for `NO_COLOR`.

```rust
use avandar_tui_widgets::{Palette, Role, Theme};
use ratatui::style::Color;
use ratatui::text::Span;

let mut theme = Theme::from_background(None, false);
assert_eq!(theme.palette(), Palette::Unknown);

// The terminal answered after the first draw.
theme = Theme::from_background(Some(Color::Rgb(0x1E, 0x1E, 0x2E)), false);
let title = Span::styled("Reports", theme.style(Role::Heading));
assert_eq!(title.style.fg, Some(Color::LightMagenta));
```

The app asks the terminal for its background and reads `NO_COLOR`. This crate
does neither.

## Text that lines up everywhere

Terminals disagree on how many cells some text takes. A family emoji is 2 cells
in one and 8 in another. Lines from this crate are rewritten to clusters that
were measured to be the same in iTerm2, xterm.js, tmux and the Windows console.
Each wrapped row still knows which text every cell came from, so a copy gives
the original back.

```rust
use avandar_tui_widgets::style::fit::truncate_to_width;
use avandar_tui_widgets::style::wrap::wrap_line_to_rows;
use ratatui::text::Line;

let text = "Thanks \u{2764}\u{FE0F} to  everyone";
let rows = wrap_line_to_rows(&Line::from(text), 11);
assert_eq!(rows[0].line().to_string(), "Thanks \u{2764} to");
assert_eq!(rows[1].line().to_string(), "everyone");

let copied = &text[rows[0].source_at(7).start..rows[1].source_at(7).end];
assert_eq!(copied, "\u{2764}\u{FE0F} to  everyone");

assert_eq!(truncate_to_width("quarterly report", 10), "quarterly…");
```

What each module has, and what is not covered, is in the
[guide](https://github.com/AvandarLabs/avandar-tui-kit/blob/main/docs/widgets.md).

## License

MIT.
````

In `crates/avandar-tui-widgets/src/lib.rs`, replace:

```rust

mod error;
```

with:

```rust

/// Compiles the README's examples.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;

mod error;
```

The guide. Every later slice of this crate adds a chapter to it.

Create `docs/widgets.md`:

````markdown
# Widgets

`avandar-tui-widgets` is the crate of parts most apps share. An app uses it
directly, or as `avandar_tui_kit::widgets` with the umbrella's `widgets`
feature. This page is the crate's guide: a chapter per family of modules.

## The crate

- Each part is something the app calls. No part owns the event loop, reads or
  writes the terminal, or starts a thread.
- Every family's module re-exports its public items, so `style::Theme` and
  `style::theme::Theme` are one type. The crate root has `Theme`, `Role`,
  `Palette` and `WidgetsError`.
- Without features the crate depends on ratatui, crossterm and
  unicode-segmentation, and on nothing else.
  `./scripts/ci/check-features.sh` fails when that changes.
- `WidgetsError` is the same enum with any set of features. Most of the crate
  cannot fail. A lookup that may find nothing returns an `Option`.
- A type that can hold what a person typed never shows it in `Debug`. The cases
  are one list, in `tests/redacted_debug.rs`.

## Style

`style` is what the charts, document and pty crates share with this one. It
imports nothing from the rest of the crate, which `tests/style_isolation.rs`
checks, so it could move to a crate of its own.

| Module | What it has |
| --- | --- |
| `theme` | `Role`, `Palette`, `Theme`, and `Paint` for apps with roles of their own |
| `oklab` | Making a color lighter or darker by a visible amount |
| `width` | `cell_width`, `text_to_portable`, `line_to_portable`, `WidthLimit` |
| `wrap` | Rows that know the source of every cell |
| `fit` | Cutting text, two texts on one row, sharing a width between columns |
| `elide` | Cutting file names and paths in the middle |
| `glyph` | Which characters take one cell in every terminal |

### Theme

A part asks for a role. The theme has a style for each role in four palettes:

| Role | For | Dark | Light | Unknown | No color |
| --- | --- | --- | --- | --- | --- |
| `Heading` | A section title | bright magenta, bold | magenta, bold | magenta, bold | bold |
| `Accent` | A key, a command, a label, the focused border | bright cyan | blue | cyan | plain |
| `Value` | Text that carries the answer | bright white | default, bold | default, bold | bold |
| `Selected` | The selected row, selected text | a band, or reversed | a band, or reversed | reversed | reversed |
| `Muted` | Secondary text, an unfocused border | bright black | bright black | dim | dim |
| `Faint` | Text that recedes further | bright black, dim | bright black, dim | dim | dim |
| `Success` | Something went well | bright green | green | green | plain |
| `Warning` | Something needs attention | bright yellow | yellow | yellow | bold |
| `Error` | Something failed | bright red | red | red | bold |
| `Info` | A neutral notice | bright blue | cyan | cyan | plain |
| `Prompt` | A question waiting on an answer | bright cyan, bold | blue, bold | cyan, bold | bold |

- **Sixteen colors by name.** The user's own color scheme decides what they
  look like. ratatui calls bright black `DarkGray`, bright white `White`, and
  the other bright colors `Light*`.
- **Choosing.** `Theme::from_background` takes the terminal's answer. A
  background with a WCAG relative luminance below 0.179 is dark. No answer, or
  a color without channels, gives the unknown palette, which uses no black,
  white, bright color or blue. A disabled color wins over any answer.
- **The band** behind a selected row is the terminal's own background, moved
  0.125 of Oklab lightness toward the text. It needs a known background:
  `Theme::from_palette` has none, so its selected rows are reversed.
- **`selected_over(base)`** keeps the text color of a row under the band.

A late answer means a new theme, so an app that changes a role does it in the
one function that makes its theme:

```rust
/// The only place this app makes a theme.
fn create_theme(background: Option<Color>, is_color_disabled: bool) -> Theme {
    let theme = Theme::from_background(background, is_color_disabled);
    if theme.palette() != Palette::Dark {
        return theme;
    }
    let bold = Style::new().add_modifier(Modifier::BOLD);
    theme.with_role(Role::Selected, bold.fg(Color::White))
}
```

The check of the palette keeps the change out of the palettes it was not made
for, `NO_COLOR` among them. Roles only one app has stay in that app, and reach a
part as `Paint::Style`.

### Width

`cell_width` is the only way this workspace measures text. It sums what ratatui
gives each grapheme cluster when it places text in a buffer. `clippy.toml`
disallows the measures that count a whole string at once.

Terminals disagree on some clusters, so text is rewritten before it is drawn.
What each terminal answered is in
[How wide a character is](terminals.md#how-wide-a-character-is).

| Cluster | Is drawn as |
| --- | --- |
| A control character: a tab, a line break, an escape | One space |
| Joined emoji: a family, a rainbow flag | The first one |
| A character with a variation selector | The character |
| An emoji with a skin tone | The emoji without it |
| A cluster without cells: a zero-width space | Nothing |
| A Latin, Greek, Cyrillic or kana letter with separate marks | One character, where there is one |

- Rewriting is for drawing only. What an app stores, edits and copies is the
  original text.
- Clusters are found over the whole line. One that is split between two spans
  is drawn in the style of its first character.
- Joiners inside words of Indic scripts shape letters and stay.
- The table of letters and marks is checked in, and a test compares it with the
  Unicode data.
- A part that shows source text expands tabs first: a string does not know its
  column.
- **Not covered:** a flag of two regional indicators is 4 cells in the Windows
  console and 2 elsewhere, and is left as it is. Hangul written in separate
  letters and keycaps were not measured.
- `WidthLimit::Natural` is for output that is not a screen. Nothing is cut,
  wrapped or rewritten there.

### Wrapping and copying

`wrap_line_to_rows` breaks at whitespace and drops the whitespace at the break.
A word longer than the width starts on its own row and is split between
clusters. Whitespace at the start of a line stays, and at the end it stays as
far as it fits.

Text cannot be copied from drawn rows: the break is gone and a family is one
person. `WrappedRow` keeps the way back. `source_at(column)` is the source of
the cluster in a cell, and `column_of(offset)` is the reverse. A copy is one
slice, from the start of the first cell's source to the end of the last one's,
on whatever rows the two are. Dropped whitespace, characters that draw nothing
and joined emoji come back as they were given.

Offsets count bytes in the spans of the line, joined. ratatui's `Line::raw`
drops line breaks, so they are not offsets into the text such a line was made
from.

`wrap_line`, `wrap_line_with_indent`, `wrap_ranges` and `wrapped_height` have the
same breaks.

### Glyphs

The toolkit draws only printable ASCII and characters that took one cell in all
thirteen measured configurations. `find_unmeasured_glyph` finds any other, and
each crate that draws runs it over its constants in a test. To add a glyph:

1. Add a sample to `WIDTH_SAMPLES` in `rig/probe/src/widths.rs` and to
   `rig/width-samples.json`.
2. Run the capability probe in every configuration and record the answers in
   `rig/expected/`. See [testing](testing.md).
3. Add the character to the list in `style/glyph.rs`.
   `tests/measured_glyphs.rs` compares the list with the answers in both
   directions, so it cannot be listed without them.
````

The crate table:

In `README.md`, replace:

```markdown
| [`ratatui-mouse`](crates/ratatui-mouse/README.md) | `mouse` | Mouse reporting, hit areas, text selection, and mouse input for embedded panes |
```

with:

```markdown
| [`ratatui-mouse`](crates/ratatui-mouse/README.md) | `mouse` | Mouse reporting, hit areas, text selection, and mouse input for embedded panes |
| [`avandar-tui-widgets`](crates/avandar-tui-widgets/README.md) | `widgets` | A theme of semantic roles, and text width, wrapping and copying that agree in every terminal |
```

The architecture page:

In `docs/architecture.md`, before:

```markdown
└── ratatui-mouse/      reporting, selection, keyboard select mode, pane routing
```

add:

```markdown
├── avandar-tui-widgets/ theme roles, text width, wrapping and fitting
```

In `docs/architecture.md`, after:

```markdown
├── testing.md          the test layers, where each runs, and the rules for them
```

add:

```markdown
├── widgets.md          the guide to the widgets crate, a chapter per family
```

In `docs/architecture.md`, after:

```markdown
├── tmux/               stock and full tmux server configurations
```

add:

```markdown
├── width-samples.json  every text the probe measures, for tests and scripts
```

In `docs/architecture.md`, after:

```markdown
| `vt100` | Optional emulator-backed mouse surfaces, enabled only by the mouse crate's `vt100` feature. |
```

add:

```markdown
| `unicode-normalization` | Tests only: the Unicode data the widgets crate's table of accents is compared with. |
```

In `docs/architecture.md`, before:

```markdown
## Public READMEs and crate docs
```

add:

```markdown
## avandar-tui-widgets

The [widgets building block](widgets.md) has one family so far. `style` is the
shared home of theme roles, cell width, wrapping, fitting and the list of
measured glyphs. The charts, document and pty crates depend on this crate for
`style` alone, so it imports nothing from the rest of the crate, and without
features the crate stays at three dependencies. Both are checked, by
`tests/style_isolation.rs` and `./scripts/ci/check-features.sh`.

`style/portable.rs` holds the rules for text that terminals measure
differently, and turns a line into the clusters it draws, each with its source.
Measuring, wrapping and cutting all start from those clusters, so they cannot
disagree on what is drawn. The rules and the glyph list rest on the answers in
`rig/expected/`, and `tests/measured_glyphs.rs` compares them.

The umbrella has the crate as `widgets`.

| Dependency | Widgets crate use |
| --- | --- |
| `ratatui` | Lines, styles, buffers and widgets, with default features disabled. |
| `crossterm` | The key events its parts take. |
| `unicode-segmentation` | Grapheme clusters, the unit of measuring, wrapping and editing. |
| `unicode-normalization`, `serde_json` | Tests only. |

```

What was measured. The width of the first person comes from
`widths.samples.family_first_person` of each file in `rig/expected`, and the
row of the glyphs from the samples of the category `toolkit_glyph`. Both are
true once every step of Task 1 has passed.

In `docs/terminals.md`, replace:

```markdown
| All 17 toolkit glyphs (ellipsis, middle dot, chevron, pointer triangle, box drawing, block eighths, braille, private-use icon) | 1 | 1 | 1 | 1 | 1 | 1 |
| Plain emoji (`😀`) | 2 | 2 | 2 | 2 | 2 | 2 |
| Family joined with ZWJ (`👨‍👩‍👧`) | 2 | 2 | 6 | 8 | 2 | 2 |
```

with:

```markdown
| Every toolkit glyph (ellipsis, middle dot, chevron, triangles, bullet, dash, light and heavy box drawing, block eighths both ways, braille, private-use icon) | 1 | 1 | 1 | 1 | 1 | 1 |
| Plain emoji (`😀`) | 2 | 2 | 2 | 2 | 2 | 2 |
| Family joined with ZWJ (`👨‍👩‍👧`) / its first person (`👨`) | 2 / 2 | 2 / 2 | 6 / 2 | 8 / 2 | 2 / 2 | 2 / 2 |
```

In `docs/terminals.md`, replace:

```markdown
1. **Every one of the 17 toolkit-drawn glyphs measured `1` cell across all 13
   configurations**: ellipsis (`…`), middle dot (`·`), chevron (`›`), pointer
   triangle (`▸`), box drawing (`─`, `│`, `┌`, `├`, `└`), block eighths (`▏`,
   `▍`, `▌`, `▊`, `█`), braille (`⠁`, `⣿`), and private-use icon (`\uE0B0`).
```

with:

```markdown
1. **Every toolkit-drawn glyph measured `1` cell across all 13
   configurations**: markers (`…`, `·`, `›`, `▸`, `▾`, `•`, and the dash
   `U+2014`), light box drawing (`─`, `│`, `┌`, `┐`, `└`, `┘`, `├`, `┤`, `┬`,
   `┴`, `┼`), heavy box drawing (`━`, `┃`, `┏`, `┓`, `┗`, `┛`), horizontal
   eighths (`▏` to `▉`), vertical eighths (`▁` to `▇`), the full block (`█`),
   braille (`⠁`, `⣿`), and a private-use icon (`\uE0B0`). The list is the
   `toolkit_glyph` samples of `rig/width-samples.json`.
```

In `docs/terminals.md`, replace:

```markdown
   cells through Windows ConPTY (`conhost.exe`). M4's portable-text
   normalization accounts for combining marks alongside emoji sequences.
```

with:

```markdown
   cells through Windows ConPTY (`conhost.exe`). Portable text joins a letter
   and its marks where one character for them exists.
```

In `docs/terminals.md`, replace:

```markdown
ZWJ sequence starting with a one-cell character is cut to that character
(`white_flag_base=1`), and zero-width clusters are removed. The text width
section of [`specs/architecture.md`](specs/architecture.md) has the policy.
```

with:

```markdown
ZWJ sequence is cut to its first character (`white_flag_base=1`, and a family to
its first person, `family_first_person=2`), and zero-width clusters are removed.
The rules are in the [width chapter of the widgets guide](widgets.md#width).
```

In `docs/terminals.md`, replace:

```markdown
forms, cell size, and all 33 character-width samples. Its normalized answers
live in `rig/expected/*.json`, and it stays as a diagnostic anyone can run
when an app misbehaves in their terminal.
```

with:

```markdown
forms, cell size, and the width of every sample in `rig/width-samples.json`. Its
normalized answers live in `rig/expected/*.json`, and it stays as a diagnostic
anyone can run when an app misbehaves in their terminal.
```

- [ ] **Step 2: Run every check**

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo +1.88.0 clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps
just lint-targets
./scripts/ci/check-features.sh
node --test scripts/ci/test/*.test.mjs
npm --prefix rig/xterm test
```

Expected: no warning about this crate's code and no failure. CI's Linux job
lints with Rust 1.88, the other two with stable. The feature check prints the
`cargo tree` command it ran for the widgets crate. The crate has 10 doc tests.
Fix what they report, then run all of them again.

- [ ] **Step 3: Run the terminal layers**

Steps 9 to 13 of Task 1 are layers 3 to 7 of this slice, because nothing else
here writes to a terminal. Repeat them if integrating a newer base changes
the rig or any input to the measurements.

Expected: all thirteen comparisons have passed on the files that are committed.

- [ ] **Step 4: Delete this plan and commit**

```sh
git rm docs/plans/m4-style.md
git add README.md docs crates/avandar-tui-widgets
git commit -m "docs(widgets): describe the crate and what was measured"
```

- [ ] **Step 5: Push the branch and read CI**

```sh
git push -u origin HEAD
run=$(until gh run list --commit "$(git rev-parse HEAD)" --event push --limit 1 --json databaseId --jq '.[0].databaseId' | grep .; do sleep 2; done)
gh run watch "$run" --exit-status
```

Expected: every job succeeds on Linux, macOS and Windows, and the Windows job
compared `xterm-windows.json`.

The slice is ready to land: a reviewed branch is fast-forwarded into `main`.

**Needs a person, and holds nothing here:** whether the colors of the palettes
read well is judged before a release, on the checklist in
[testing](../testing.md).
