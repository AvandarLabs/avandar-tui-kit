# `m4-style-corrections` Implementation Plan

**Goal:** Make selection visible on near-black backgrounds (ATK-35) and
give every drawn grapheme one source range in linear work (ATK-37).

**Architecture:** Keep the public style API. Apply the dark floor in
`Theme::from_background`. Rewrite a whole logical line with character-level
source offsets before deciding its drawn graphemes, styles, breaks and cuts.

**Tech Stack:** Rust 1.88, ratatui 0.30, unicode-segmentation 1. No new dependency.

**Repository:** `AvandarLabs/avandar-tui-kit`, from `main`.

**Specs:** [Style](../specs/avandar-tui-widgets.md#style),
[From cells to text](../specs/avandar-tui-document.md#from-cells-to-text)
and [M4](../specs/roadmap.md#m4-widgets-style), decisions PX70 and PX71.

## Before you start

Run the [toolkit checks](README.md#toolkit-checks) and read
[the guide](../widgets.md). This needs only `m4-style`. It must land before
`m9a-document-view`, `m4-dif-theme`, `m4-huckleberry-width` and `m11-pick`.
Do not change the widget root, the corpus visibility, any probe or expected
answer, the layout chapter or app code. ATK-36 stays separate.

```sh
test ! -e docs/plans/m4-style.md || exit 1
cargo test --locked -p avandar-tui-widgets -p style-alone
```

Require both crates and the measured glyph tests to pass. Paths beginning
with `style/` below are relative to `crates/avandar-tui-widgets/src/`.
Tests there must compile under `rig/style-alone` too.

### Task 1. Check the selection band and apply the dark floor

- [ ] In `style/theme/tests.rs` add this regression. Use the two RGB colors
  after conversion and rounding. Test all 343 combinations with each
  channel from 0 through 6, including grays.

```rust
#[test]
fn near_black_bands_meet_contrast() {
    for index in 0_u16..343 {
        let [r, g, b] = [index / 49, index / 7 % 7, index % 7]
            .map(|value| u8::try_from(value).unwrap());
        let background = Color::Rgb(r, g, b);
        let theme = Theme::from_background(Some(background), false);
        let Some(Color::Rgb(red, green, blue)) = theme.style(Role::Selected).bg else {
            panic!("expected an RGB selection");
        };
        let ratio = (super::relative_luminance(red, green, blue) + 0.05)
            / (super::relative_luminance(r, g, b) + 0.05);
        let minimum = if index == 0 { 1.30 } else { 1.25 };
        assert!(ratio >= minimum, "{background:?} gave {ratio}");
    }
}
```

- [ ] Run `cargo test --locked -p avandar-tui-widgets near_black_bands_meet_contrast`.
  Expect the ratio assertion to fail on black. Keep the existing white,
  ordinary dark, 0.179 boundary, reverse-video, override and disabled-color tests.
- [ ] In `style/theme.rs`, keep palette choice and the early returns.
  Import `Oklab` from `super::oklab`. Change only how the background of
  `Selected` is computed. Use the existing signed step and preserve chroma.

```rust
let color = if palette == Palette::Dark {
    Oklab::from_color(color).map_or(color, |lab| {
        let lightness = (lab.lightness + step).clamp(0.25, 1.0);
        Oklab { lightness, ..lab }.to_color()
    })
} else {
    shift_lightness(color, step)
};
let band = Style::new().bg(color);
```

- [ ] Run `cargo test --locked -p avandar-tui-widgets -p style-alone --lib style::theme`.
  Require both runs green. Update the selection paragraph in `docs/widgets.md`.
  In the judgments table in `docs/testing.md` replace only the palette cell
  with "The light and the dark palette read well on their background, and the
  unknown palette on both. A selected row without a marker is seen at a glance
  on pure black (#000000) and on pure white". Keep the release judgment at
  release time. Commit the theme, tests and those two guide edits together.

### Task 2. Pin the drawing and source contracts before changing the pipeline

- [ ] In `style/wrap/tests.rs` add the example below. Check the source map
  separately from the symbols. Bytes 7..15 originally form a pair. A
  boundary at byte 11 is valid for this map.

```rust
#[test]
fn drawn_flag_owns_one_range() {
    use crate::style::{truncate_line, truncate_to_width};
    let text = "\u{1F1FA}\u{200B}\u{1F1F8}\u{1F1E8}x";
    let flag = "\u{1F1FA}\u{1F1F8}";
    for line in [
        Line::from(text),
        Line::from(vec![text[..7].red(), text[7..].blue()]),
    ] {
        let rows = wrap_line_to_rows(&line, 4);
        let row = &rows[0];
        assert_eq!(row.source_at(0), 0..11);
        assert_eq!(row.source_at(1), 0..11);
        assert_eq!(row.column_of(7), 0);
        assert_eq!(row.source_at(2), 11..15);
        assert_eq!(row.column_of(11), 2);
        assert_eq!(row.line().to_string(), format!("{flag}\u{1F1E8}x"));
        assert_eq!(truncate_to_width(text, 3), format!("{flag}…"));
        assert_eq!(truncate_line(&line, 3).to_string(), format!("{flag}…"));
    }
}
```

- [ ] At width 2 keep the flag whole. With the split, check the flag is red
  and the remaining indicator blue. Include a prepended U+0600 and examples
  that create a cluster through deletion. Keep the overwide character on
  either side of dropped space, unpaired joiner, Indic, accent and family
  examples and every `style/corpus.rs` line and pair.
- [ ] Add `portable_rows_match_the_seeded_reference` under `style/wrap/tests.rs`
  or a child test module there. For a small independent oracle, apply the
  existing P1 to P6 rules to the complete joined text. Segment the result
  anew after each changing pass. Keep this slow form in tests only.

```rust
fn reference_symbols(text: &str) -> String {
    use crate::style::portable::cluster_to_portable;
    let mut symbols = text.to_owned();
    loop {
        let rewritten: String = symbols.graphemes(true)
            .map(cluster_to_portable).collect();
        if rewritten == symbols {
            return symbols;
        }
        symbols = rewritten;
    }
}
```

  Start with seed `0x37_u64`. For each choice advance with
  `seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1)` and use
  the high 32 bits modulo the number of choices. Generate at least 4,096
  short lines of 1 to 16 pieces from the corpus plus U+0600, U+FF9E, U+1112,
  U+1F1E8, U+1F1F8, U+200B, U+200D, U+0644 and U+0627. Build raw spans to
  preserve controls. Test one span and alternating styles per character.
  Include the seed, case and width on failure.

  Compare plain and styled rewriting with the oracle and check idempotence and
  borrowing of unchanged strings. For widths 1 through 7 compare the cuts,
  breaks and source maps of both span layouts. Use `check_rows` plus a separate
  walk over the **drawn** string's graphemes. Advance by `cell_width` per
  grapheme. Every cell within it maps to the same nonempty range and adjacent
  graphemes have disjoint ranges. Check UTF-8 boundaries, `column_of`, row
  width, empty rows, skipped breaks and exact coverage through `next_start`.
  Test width 0 separately. Changing span style may change color only.
- [ ] Run `cargo test --locked -p avandar-tui-widgets --lib style::wrap`.
  Require a failing range or symbol assertion on the flag, plus the failing
  three-cell cut checked independently. Keep the first differential case.
- [ ] In the same test module check the independent source mapping for
  red U+0644 U+0627 then blue X at width 3, with one and two red spans.
  Require `source_at` to return `0..2`, `2..4` and `4..5` and `column_of`
  to map bytes 0, 2 and 4 to 0, 1 and 2. The three callers test the actual
  buffer separately.

### Task 3. Build ranges from the final graphemes

- [ ] In `style/portable.rs`, replace `join_to_last` and the seam flag with
  a forward pass over the joined input. Keep an ordered mapping of emitted
  characters to original bytes, separate from the first contributing
  character used for color. For a copied run use its byte offset and length.
  Preserve per-character offsets even inside an unchanged source grapheme.
  For example, the two indicators at 7 and 11 must remain separable.
  For a replacement carry the complete consumed source. Attach removed
  bytes to the preceding output, or the first for leading removals.
- [ ] Re-segment emitted text as a whole. For each final grapheme take the
  first contributing style offset and the contiguous union of source bytes.
  For the mapping step use this shape inside the module, keeping offsets
  in the original input across later rewrites.

```rust
struct Origin {
    output_start: usize,
    source: std::ops::Range<usize>,
    style_offset: usize,
}

fn source_of(origins: &[Origin]) -> std::ops::Range<usize> {
    origins[0].source.start..origins[origins.len() - 1].source.end
}
```

  Consume a nonempty slice for each grapheme with a moving cursor over
  `output_start`. When deletion, composition or a width exclusion changes
  neighbors, settle the newly adjacent runs to the oracle's stable form.
  Keep discarded overwide starts available to the whitespace break rule.
  An all-invisible row still owns the entire input. Do not group adjacent
  drawn graphemes into a larger unbreakable unit.
- [ ] Bound total work. Append to reusable storage and move forward through
  source and span boundaries. Avoid copying, measuring or segmenting a
  growing prefix at every join. Use a monotone span cursor in `to_spans`
  for a line with one span per character. If using repeated whole-line
  passes, establish an input-independent bound first. Otherwise revisit
  only changed runs and account for rescans. Exercise nested combinations
  of removals, joiners and changing indicator parity. A pass cap that
  returns unstable text fails the contract.
- [ ] In `style/width.rs` retain the printable and unchanged borrowing paths.
  Have `line_to_portable`, `style/wrap.rs` and both paths in `style/fit.rs`
  consume the same final segmentation. Keep `cell_width` a raw measure.
  Test ellipsis style, full-width and indented wrapping, and range recovery
  across a dropped break. Run the Task 2 commands again and then the two
  baseline suites. Require all cases green. Commit the pipeline and tests.
- [ ] In a local release-mode timing test with `std::hint::black_box`, measure
  `text_to_portable`, `line_to_portable`, `wrap_line_to_rows` at 80 and both
  truncators at 80 for 24, 48, 96 and 192 KiB per family. Repeat U+FF9E,
  U+1112, U+0600 and regional indicators, each interleaved with U+200B,
  and repeat without the separators and with alternating spans. Compare
  medians for each doubling. Record bytes inspected or copied, maximum
  rewrite rounds and timings outside the tests. Require an explanation of
  linear growth and investigate any sustained near-quadrupling. No elapsed
  time assertions. Remove timing-only instrumentation before committing.

### Task 4. Publish the contract in the guides and verify

- [ ] Update `docs/widgets.md` on mapping, first contributing style and copying.
  In the portable-text paragraph of `docs/architecture.md` distinguish raw
  measurement from measuring the final rewritten clusters used for wrapping
  and cutting. Leave the family table and layout guide to `m10-layout`.
  Check the document spec's copy examples use original graphemes only at
  the outer selection boundaries. Keep the shared specs for later slices.
- [ ] Run in order, requiring every command to pass. No terminal protocol,
  glyph list or probe baseline changes. Recheck those measurements from disk.

```sh
cargo test --locked -p avandar-tui-widgets --test measured_glyphs
cargo test --locked -p style-alone
cargo +1.88.0 test --locked -p avandar-tui-widgets
just check
just lint-targets
./scripts/ci/check-features.sh
git diff --check
```

- [ ] Confirm the three named regressions ran, keep the measured results
  with the tracker evidence, delete only this plan and commit.

```sh
git rm docs/plans/m4-style-corrections.md
git add docs/architecture.md docs/widgets.md
git commit -m "docs(widgets): explain drawn clusters and source ranges"
```
