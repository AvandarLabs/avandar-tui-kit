# `m3-term-labs` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `avandar-tui-term` joins the umbrella and may be published, because its own parts now make the capability probe and every scenario passes in all thirteen configurations.

**Architecture:** The probe becomes an example of the crate. It keeps its questions, its options and its output, and what was its own guard, color parser and event burst is now the crate's `guard`, `colors` and `input`. `rig/probe` leaves the workspace, and `rig/checks` reads the probe's width samples where they are now.

**Tech Stack:** Rust 1.88, edition 2024, crossterm 0.29, ratatui 0.30. The harness uses Node 22 or later and Playwright. Use Python 3.10 or later with the current iTerm2 driver.

**Repository:** `AvandarLabs/avandar-tui-kit`, from `main`.

**Specs:** `avandar-tui-term`: [what becomes of `rig/probe`](../specs/avandar-tui-term.md#what-becomes-of-rigprobe), [which slice proves what](../specs/avandar-tui-term.md#which-slice-proves-what), [dependencies and features](../specs/avandar-tui-term.md#dependencies-and-features), [test plan](../specs/avandar-tui-term.md#test-plan). [Roadmap, Slices](../specs/roadmap.md#slices).

---

## Before you start

**Hard gate (MS-3).** Require the complete landed input slice before
any labs work. The rig prerequisite at `5f0eda3` alone cannot clear
this gate. Obtain the input landing, the clean pre-Task 14 proof
revision, the drag check's revision and every actual drag fix from the input
record. Run the
[toolkit checks](README.md#toolkit-checks), including the lab setup
and Python check. Then inspect the actual intervening changes.

```sh
test ! -e docs/plans/m3-term-input.md || exit 1
# 4fcee1c is the strict drag check. DRAG_FIXES lists each drag repair, if any.
for revision in 4fcee1c ${DRAG_FIXES:-}; do
  git merge-base --is-ancestor "$revision" "${PROOF_REV:?missing original proof}" || exit 1
done
git merge-base --is-ancestor "$PROOF_REV" "${INPUT_LANDING:?missing input landing}" || exit 1
git merge-base --is-ancestor "$INPUT_LANDING" HEAD || exit 1
git diff --exit-code "$PROOF_REV" HEAD -- rig/expected || exit 1
git diff "$PROOF_REV" HEAD -- rig crates/avandar-tui-term Cargo.toml Cargo.lock
node --test "rig/orca/test/*.test.mjs" || exit 1
python3 -B -m unittest discover -s rig/iterm2/tests -p 'test_*.py' || exit 1
cargo test --locked -p rig-checks -p rig-probe || exit 1
```

Check the [completion bar](../tmux-color-answers.md#completion-bar).
Require the strict plain and full tmux drag check and 20 consecutive complete
VM passes in each mode with the press, held motion and release at the
expected cells in one step. Check the diagnosis and repair of the
separate VM background loss. The full series may count for both only
on the same clean revision with every check intact. ATK-32 stays open. On the
original probe require five bounded four-way releases after independent
gates, proof of simultaneous probe work and 20 serial full tmux VM
runs. Check every launch, report, status and exit, all 40 unchanged
comparisons and positive OSC 11 replies, and two matched OSC 4 replies
before and one after each VM clipboard write in all three forms.

Require ATK-68, both negative ATK-72 cases, the frame and clipboard
checks and consecutive guest launches with isolated preferences (ATK-74).
Preserve the pinned original probe, diagnostics, private traces and
regressions. Carry any probe-side fixes and tests to the example or
replacement modules before deletion. Repeat affected proof after a
relevant change. A recurrence stops work immediately for preservation,
reproduction and repair before a new series. ATK-30 and ATK-72 may
remain under investigation through migration. The roadmap must verify their closure, and ATK-32's, before acceptance or any first release, whichever comes
first. Start Task 0 only after this check. ATK-69 must pass before
Task 1 Step 3 removes `publish = false`.

`m3-term-input` has landed, and with it every scenario of `term_lab`:

```sh
cargo test --locked -p avandar-tui-term --all-features || exit 1
ls crates/avandar-tui-term/src/input crates/avandar-tui-term/src/clipboard
```

Compare unit and documentation results with the landed input totals on
this platform. Require the lost-query and late-answer tests to pass
separately, plus both module listings.

`m4-style` has landed. The umbrella has its crate, and `rig/expected` has an answer for each of its glyphs:

```sh
grep -n '^widgets = ' crates/avandar-tui-kit/Cargo.toml
cargo test --locked -p style-alone || exit 1
cargo test --locked -p avandar-tui-widgets --test measured_glyphs || exit 1
cargo test --locked -p rig-checks --test expected_baselines
```

Expect the umbrella feature and all three suites passing. Repeat these
checks after removing `rig/probe` and updating the lockfile. Retain
`rig/style-alone` and the complete landed catalog and normalization rules.

The harness can run here:

```sh
npm --prefix rig/xterm test
```

Expected: no failing test.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| Only `rig/checks` depends on the probe crate | `git grep -l -e 'rig-probe' -e 'rig_probe' -e 'rig/probe' -- '*.toml' '*.rs' '*.mjs' '*.yml'` finds the two rig crates, root manifest, xterm descriptor and build test, and Orca's `run_lab.test.mjs` | Update any further consumer before removal |
| `InputReader` has `request_background`, `take_late_background` and `discard_pending`, and `InputSettings::paste_burst` can be `None` | `grep -n 'pub .*fn ' crates/avandar-tui-term/src/input/reader.rs` | Use the names it has now, in `background.rs` and `interactive.rs` of the probe |
| The umbrella's `mouse` feature is only `["dep:ratatui-mouse"]` | `grep -n '^mouse = ' crates/avandar-tui-kit/Cargo.toml` | Keep what is there and add `"avandar-tui-term?/mouse"` |
| `Theme::from_background` and `Theme::palette` exist in `avandar-tui-widgets` | `grep -rn 'pub .*fn from_background\|pub .*fn palette' crates/avandar-tui-widgets/src` | Use the names it has now, in `palette_agreement.rs` only |

## Interfaces

### Consumes

- From `avandar-tui-term`: `environment::{TerminalEnvironment, TerminalStreams}`, `screen::{ScreenChoice, TerminalOutput}`, `keyboard::{push_keyboard_flags, pop_keyboard_flags}`, `guard::{TerminalGuard, TerminalSettings, TerminalStep}`, `panic::install_panic_hook`, `input::{InputReader, InputSettings, EventSource, CrosstermEvents}`, `colors::{BackgroundColor, BackgroundSettings, BACKGROUND_QUERY}`, `clipboard::{build_osc52, Osc52Form}`.
- From `ratatui-mouse`: `ENABLE_MOUSE_REPORTING`, `DISABLE_MOUSE_REPORTING`.
- From `avandar-tui-widgets`, in a test of the umbrella: `Theme::from_background`, `Theme::palette`, `Palette`.

### Produces

The umbrella's feature `term`:

```rust
#[cfg(feature = "term")]
pub use avandar_tui_term as term;
```

```toml
mouse = ["dep:ratatui-mouse", "avandar-tui-term?/mouse"]
term = ["dep:avandar-tui-term"]
```

What other slices build on:

| Place | What it is for |
| --- | --- |
| `avandar-tui-term.workspace = true` | A crate of the workspace that needs the terminal |
| `crates/avandar-tui-term/examples/capability_probe/widths.rs` | The width samples. A new glyph gets one there and in `rig/width-samples.json`. |
| `cargo run -p avandar-tui-term --features mouse --example capability_probe` | What a terminal answers, for anyone who has a problem in theirs |

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `crates/avandar-tui-kit/tests/term.rs` | Create | The umbrella has the crate, and `mouse` reaches its guard |
| `crates/avandar-tui-kit/tests/palette_agreement.rs` | Create | Two crates call the same backgrounds dark |
| `crates/avandar-tui-kit/Cargo.toml`, `crates/avandar-tui-kit/src/lib.rs` | Change | The feature `term` and its glue with `mouse` |
| `Cargo.toml`, `Cargo.lock` | Change | The crate as a dependency of others, and no `rig/probe` |
| `crates/avandar-tui-term/Cargo.toml` | Change after Task 0 | Publishable, and the example |
| `crates/avandar-tui-term/src/guard/{operations,recording,session,settings}.rs`, `src/guard/tests/recovery.rs` in that crate | Change | Per-guard Windows console mode and retry (ATK-69) |
| `examples/term_lab/`, `rig/xterm/src/labs/term_lab/`, `rig/xterm/test/unit/term_lab/`, `docs/term.md`, `docs/specs/avandar-tui-term.md` | Extend | Windows console proof, documentation and limits |
| `examples/capability_probe/{parsers,event_json,json_log,probe_args}.rs`, `examples/capability_probe/raw_queries/demand_reader.rs` | Move from `rig/probe` | Parsers of raw answers, the output's lines, the options, and a reader with a time limit |
| `examples/capability_probe/{section_json,probe_sections}.rs`, their `tests.rs` | Move from `rig/probe` and change | What each section records, and the sections |
| `examples/capability_probe/widths.rs` | Create | The width samples, without their tests |
| `examples/capability_probe/{main,raw_queries,guards,background,interactive}.rs` | Create | The program, questions to the terminal, the two guards of a run, the color, and the event loop |
| `rig/probe/` | Delete | |
| `rig/width-samples.json`, `rig/expected/*.json`, `crates/avandar-tui-widgets/src/style/glyph.rs` | Extend after migration | Two measured dashboard markers only |
| `rig/checks/tests/width_samples.rs` | Create | The samples are a valid catalog, the same one as in `rig/width-samples.json` |
| `rig/checks/Cargo.toml`, `rig/checks/src/cmd_shim.rs`, `rig/checks/tests/{expected_baselines,m0_docs_invariants,windows_runner_cli}.rs` | Change | The probe's new place |
| `rig/xterm/src/labs/capability_probe.mjs`, `rig/xterm/test/mouse.test.mjs`, `rig/orca/test/run_lab.test.mjs` | Change | The package the probe is built from |
| `README.md`, `crates/avandar-tui-term/README.md`, `docs/architecture.md`, `docs/terminals.md`, `docs/testing.md`, `docs/widgets.md` | Change | The crate in the umbrella, and where the probe is |

`examples/` is inside `crates/avandar-tui-term/`.

## Rules for this slice

[`CLAUDE.md`](../../CLAUDE.md), [`docs/rules/rust.md`](../rules/rust.md) and [`docs/rules/tui.md`](../rules/tui.md) hold. Beyond them:

- **Keep the catalog and baselines unchanged through Task 5.** Record
  every comparison before Task 6 adds just two width results per file.
- **The probe keeps its command line and its records.** Two things nothing reads are gone: the record of a color has no `channels`, and what a guard writes is no `write` record any more.
- **Raw answers stay in the example.** crossterm hides them from an app, and no app needs them.
- **`git mv` for every file that moves**, so that its history stays with it.
- **`Cargo.lock` is never edited by hand.** The next `cargo` command changes it. Each task says which lines its diff may have.

## Tasks

### Task 0: Restore the Windows console mode each guard found (ATK-69)

Keep the crate unpublished and outside the umbrella throughout this task.
Complete it before changing the manifest, including on the early release path.

- [ ] **Step 1. Capture the failure on Windows.**

In `examples/term_lab`, extend the Windows path of the existing `mouse`
scenario with a paired-guard check **in one process**, using the current
`terminal_state/windows.rs` reader. Record each complete `every_setting`
value from the console, independently of the guard report. Run the pair
before that process has used mouse capture. Preserve the ordinary
scenario and its final line-settings and mouse checks.

| Initial input mode | First guard | Second guard | Expected after each restore |
| --- | --- | --- | --- |
| Echo and line input on | Raw and mouse | Mouse only | All entry bits of that guard |
| Caller already raw | Raw and mouse | Mouse only | All entry bits, with echo and line input still off |

Use separate fresh processes for the two starting modes. Save the
caller's original mode around the test and restore it even on error.
Extend `rig/xterm/src/labs/term_lab/checks.mjs` and its unit tests in
`rig/xterm/test/unit/term_lab/checks.test.mjs`. For each start, require
two ordered comparisons on Windows. Reject a missing second record,
a changed bit outside echo and line input and a mismatched retry.
Verify the assertions fail on spoiled evidence, then check actual
console values in the Windows job using the approved branch CI path.
Retain the failing comparison for the second guard before fixing it.

- [ ] **Step 2. Exercise a late retry.**

Add failure injection to the recorded operations used by
`src/guard/tests/recovery.rs`. Start from each mode above. Refuse the
first mouse undo, let the other steps finish, then restore again.
Assert the error and the pending step, the final mode word and that
a third restore writes nothing. Repeat for a failing app leave after
raw cleanup, and for a mouse-only guard. Run the focused tests and
confirm the failing mode comparison before changing the implementation.

```sh
node --test "rig/xterm/test/unit/term_lab/*.test.mjs"
cargo test --locked -p avandar-tui-term --all-features guard::tests::recovery
```

- [ ] **Step 3. Save the mode at entry and keep it through cleanup.**

Use the safe `crossterm_winapi` console operations in
`src/guard/operations.rs`. Read the full word before the first change
to the input mode, including raw mode. Keep it on the guard through
rollback, drop and a failed restore. Restore the saved word after the
last step that can write the input mode. A failed write stays due.
Keep `Session::rearm_raw_mode_before` in `src/guard/session.rs` effective
on late mouse and app retries. A caller already raw must stay raw.
Only a fresh entry or resume after a complete restore may take a new
snapshot. Keep Unix behavior and builds without the mouse feature.

Prove the retry in the Windows lab too. Use a failing first leave
that writes the mode it saw on the successful retry. Compare all bits
after the second restore against those before entry. Update the limit
on `TerminalStep::Mouse` in `src/guard/settings.rs`, in `docs/term.md`
and in the terminal spec once proved.

- [ ] **Step 4. Require the Windows evidence on this revision.**

```sh
cargo test --locked -p avandar-tui-term --all-features || exit 1
cargo check --locked -p avandar-tui-term --no-default-features --target x86_64-pc-windows-msvc || exit 1
just lint-targets || exit 1
npm --prefix rig/xterm test || exit 1
grep -Fx 'publish = false' crates/avandar-tui-term/Cargo.toml || exit 1
git add crates/avandar-tui-term rig/xterm/src/labs/term_lab rig/xterm/test/unit/term_lab docs/term.md docs/specs/avandar-tui-term.md
git diff --cached --check || exit 1
git commit -m "fix(term): restore the Windows console input mode captured by each guard" || exit 1
export ATK69_FIX="$(git rev-parse HEAD)"
```

Use the same branch CI procedure as Task 5 Step 4. Set `RUN` to the
run for this exact commit, then check it.

```sh
test "$(gh run view "$RUN" --json headSha --jq .headSha)" = "$ATK69_FIX" || exit 1
gh run watch "$RUN" --exit-status || exit 1
just windows --run-id "$RUN" --output-dir "target/windows-ci/$ATK69_FIX" || exit 1
```

Require matching full mode words for both pairs and the late retry in
the Windows event logs. Save the failing and passing revisions, job,
comparisons and regression names with ATK-69. Hold Task 1 on any gap.
Repeat these checks during the full Task 5 matrix. ATK-69 remains a
prerequisite of ATK-2 after this slice lands.

### Task 1: The terminal in the umbrella

**Files:**

- Modify: `Cargo.toml`, `crates/avandar-tui-kit/Cargo.toml`, `crates/avandar-tui-kit/src/lib.rs`, `crates/avandar-tui-term/Cargo.toml`
- Test: `crates/avandar-tui-kit/tests/term.rs`, `crates/avandar-tui-kit/tests/palette_agreement.rs`

- [ ] **Step 1: The failing tests**

Create `crates/avandar-tui-kit/tests/term.rs`:

```rust
//! The umbrella's `term` feature has the terminal, and `mouse` reaches its guard.
#![cfg(feature = "term")]

use avandar_tui_kit::term::guard::{TerminalGuard, TerminalSettings, TerminalStep};

#[test]
fn umbrella_term_reexport_is_usable() {
    let guard = TerminalGuard::inactive();

    assert!(!guard.is_active());
    assert!(TerminalSettings::full_screen().has_step(TerminalStep::AlternateScreen));
}

/// Fails to compile when `mouse` does not turn on the feature of the term crate.
#[cfg(feature = "mouse")]
#[test]
fn with_mouse_the_guard_has_a_mouse_step() {
    let settings = TerminalSettings::full_screen().with_step(TerminalStep::Mouse);

    assert!(settings.has_step(TerminalStep::Mouse));
}
```

Create `crates/avandar-tui-kit/tests/palette_agreement.rs`:

```rust
//! Two crates decide whether a background is dark, and neither knows the other.
//! An app that uses both must not get two answers.
#![cfg(all(feature = "term", feature = "widgets"))]

use avandar_tui_kit::term::colors::BackgroundColor;
use avandar_tui_kit::widgets::{Palette, Theme};

fn assert_agreement(red: u8, green: u8, blue: u8) -> bool {
    let background = BackgroundColor { red, green, blue };
    let theme = Theme::from_background(Some(background.into()), false);
    let expected_palette = if background.is_dark() {
        Palette::Dark
    } else {
        Palette::Light
    };
    assert_eq!(theme.palette(), expected_palette, "{background:?}");
    background.is_dark()
}

#[test]
fn both_crates_call_the_same_backgrounds_dark() {
    // Every fifteenth value of each channel, from black to white.
    let channel = || (0..=u8::MAX).step_by(15);
    let mut num_dark = 0;
    let mut num_colors = 0;
    for red in channel() {
        for green in channel() {
            for blue in channel() {
                num_colors += 1;
                num_dark += usize::from(assert_agreement(red, green, blue));
            }
        }
    }
    assert_eq!(num_colors, 18 * 18 * 18);
    assert!(
        (1..num_colors).contains(&num_dark),
        "both kinds: {num_dark}"
    );
}

#[test]
fn both_crates_change_from_dark_to_light_at_the_same_gray() {
    let grays: Vec<bool> = (0..=u8::MAX)
        .map(|gray| assert_agreement(gray, gray, gray))
        .collect();
    assert_eq!(
        grays.windows(2).filter(|pair| pair[0] != pair[1]).count(),
        1
    );
}
```

- [ ] **Step 2: See them fail**

Run: `cargo test -p avandar-tui-kit --features term,widgets,mouse`

Expected: FAIL with ``the package 'avandar-tui-kit' does not contain this feature: term``.

- [ ] **Step 3: Let the crate be published, and name it once for the workspace**

Require Task 0's Windows results and
`git merge-base --is-ancestor "${ATK69_FIX:?missing Windows proof}" HEAD`
before this edit. Stop if the fix is missing or its proof no longer applies.

In `crates/avandar-tui-term/Cargo.toml`, delete:

```toml
# Not publishable until its whole matrix has passed in every terminal.
publish = false
```

In `Cargo.toml`, after:

```toml
avandar-tui-widgets = { path = "crates/avandar-tui-widgets", version = "0.1.0" }
```

add:

```toml
avandar-tui-term = { path = "crates/avandar-tui-term", version = "0.1.0" }
```

- [ ] **Step 4: The feature**

`avandar-tui-term?/mouse` turns the guard's mouse step on only in an app that has both.

In `crates/avandar-tui-kit/Cargo.toml`, replace:

```toml
mouse = ["dep:ratatui-mouse"]
```

with:

```toml
mouse = ["dep:ratatui-mouse", "avandar-tui-term?/mouse"]
term = ["dep:avandar-tui-term"]
```

In `crates/avandar-tui-kit/Cargo.toml`, before:

```toml
avandar-tui-widgets = { workspace = true, optional = true }
```

add:

```toml
avandar-tui-term = { workspace = true, optional = true }
```

In `crates/avandar-tui-kit/src/lib.rs`, before:

```rust
/// Theme roles, text width, wrapping and fitting.
```

add:

```rust
/// Borrowing the terminal and giving it back, input, the background color and
/// the clipboard. With `mouse`, the guard has a mouse step.
#[cfg(feature = "term")]
pub use avandar_tui_term as term;

```

- [ ] **Step 5: See them pass**

Run: `cargo test -p avandar-tui-kit --features term,widgets,mouse`

Expected: PASS, 6 tests and one documentation test. In `Cargo.lock` the umbrella depends on `avandar-tui-term`, and nothing else changes.

- [ ] **Step 6: Commit**

```sh
git add Cargo.toml Cargo.lock crates/avandar-tui-kit crates/avandar-tui-term
git commit -m "feat(kit): add the terminal behind the term feature"
```

### Task 2: The width samples where the probe will be

**Files:**

- Create: `crates/avandar-tui-term/examples/capability_probe/widths.rs`
- Modify: `rig/checks/Cargo.toml`
- Test: `rig/checks/tests/width_samples.rs`, `rig/checks/tests/expected_baselines.rs`

The catalog is data that three readers share: the probe, the tests over `rig/expected`, and the scripts, which read `rig/width-samples.json`. Its tests move to `rig/checks`, because a published crate has no `rig/` beside it.

- [ ] **Step 1: The failing tests**

Create `rig/checks/tests/width_samples.rs`:

```rust
//! The texts the capability probe measures: a valid catalog, and the same one
//! that the scripts read.

use std::collections::HashSet;

use rig_checks::repository_root;
use widths::{WIDTH_SAMPLES, WidthSample};

#[path = "../../../crates/avandar-tui-term/examples/capability_probe/widths.rs"]
mod widths;

const ALLOWED_CATEGORIES: &[&str] = &[
    "ascii_and_accents",
    "east_asian",
    "toolkit_glyph",
    "emoji_consistent",
    "emoji_split",
    "portable_rewrite",
];

fn find_sample(sample_name: &str) -> WidthSample {
    WIDTH_SAMPLES
        .iter()
        .copied()
        .find(|entry| entry.name == sample_name)
        .unwrap_or_else(|| panic!("missing width sample: {sample_name}"))
}

#[test]
fn width_samples_have_unique_snake_case_names_and_known_categories() {
    let mut seen_names = HashSet::new();
    for entry in WIDTH_SAMPLES {
        assert!(!entry.name.is_empty() && !entry.text.is_empty());
        assert!(
            entry
                .name
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_'),
            "expected snake_case width sample name, got {}",
            entry.name
        );
        assert!(
            ALLOWED_CATEGORIES.contains(&entry.category),
            "unexpected width sample category {} for {}",
            entry.category,
            entry.name
        );
        assert!(
            seen_names.insert(entry.name),
            "duplicate width sample name: {}",
            entry.name
        );
    }
    for required_category in ALLOWED_CATEGORIES {
        assert!(
            WIDTH_SAMPLES
                .iter()
                .any(|entry| entry.category == *required_category),
            "missing samples for category {required_category}"
        );
    }
}

#[test]
fn portable_rewrites_strip_variation_selectors_zwj_and_skin_tone_modifiers() {
    for entry in WIDTH_SAMPLES
        .iter()
        .filter(|entry| entry.category == "portable_rewrite")
    {
        assert_eq!(
            entry.text.chars().count(),
            1,
            "portable rewrite {} must be a single base scalar",
            entry.name
        );
        assert!(
            !entry
                .text
                .chars()
                .any(|character| matches!(character, '\u{FE0F}' | '\u{200D}')),
            "portable rewrite {} must omit VS16 and ZWJ",
            entry.name
        );
    }
    assert!(find_sample("heart_vs16").text.contains('\u{FE0F}'));
    assert!(find_sample("family_zwj").text.contains('\u{200D}'));
    assert_eq!(find_sample("combining_acute").text.chars().count(), 2);
}

#[test]
fn toolkit_glyph_samples_are_single_bmp_scalars_without_control_bytes() {
    let toolkit_samples: Vec<_> = WIDTH_SAMPLES
        .iter()
        .filter(|entry| entry.category == "toolkit_glyph")
        .collect();
    assert_ne!(toolkit_samples.len(), 0);
    for entry in toolkit_samples {
        let mut characters = entry.text.chars();
        let scalar = characters.next().expect("non-empty glyph");
        assert_eq!(characters.next(), None, "{} must be 1 scalar", entry.name);
        assert!(!scalar.is_control());
        assert!(
            u32::from(scalar) <= 0xFFFF,
            "{} must stay in BMP",
            entry.name
        );
    }
}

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
    let json_path = repository_root().join("rig/width-samples.json");
    let json_text = std::fs::read_to_string(json_path).expect("read rig/width-samples.json");
    assert_eq!(json_text.lines().collect::<Vec<_>>(), expected_lines);
}
```

In `rig/checks/tests/expected_baselines.rs`, replace:

```rust
use rig_probe::widths::WIDTH_SAMPLES;
```

with:

```rust
use widths::WIDTH_SAMPLES;

/// The width samples every recorded answer holds one value for.
#[path = "../../../crates/avandar-tui-term/examples/capability_probe/widths.rs"]
mod widths;
```

- [ ] **Step 2: See them fail**

Run: `cargo test -p rig-checks --test width_samples --test expected_baselines`

Expected: FAIL to compile, with `couldn't find file` for `capability_probe/widths.rs` in both tests.

- [ ] **Step 3: The samples**

Create `crates/avandar-tui-term/examples/capability_probe/widths.rs`.
Take the actual sample entries from the landed `rig/probe/src/widths.rs`.
The listing assumes every candidate passed `m4-style`. Preserve any
substitutions or omissions and the order in `rig/width-samples.json`.

```rust
//! Unicode, portable-text, and toolkit-glyph width sample catalog for terminal probing.

/// Named character or grapheme sample measured by the terminal width probe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WidthSample {
    /// Unique snake-case identifier recorded in probe JSONL logs.
    pub name: &'static str,
    /// Sample group (`ascii_and_accents`, `east_asian`, `toolkit_glyph`, `emoji_consistent`, `emoji_split`, or `portable_rewrite`).
    pub category: &'static str,
    /// UTF-8 sample text written between two cursor-position queries.
    pub text: &'static str,
}

const fn sample(name: &'static str, category: &'static str, text: &'static str) -> WidthSample {
    WidthSample {
        name,
        category,
        text,
    }
}

/// Complete ordered catalog of width samples probed across every target terminal configuration.
pub const WIDTH_SAMPLES: &[WidthSample] = &[
    sample("ascii_a", "ascii_and_accents", "A"),
    sample("precomposed_acute", "ascii_and_accents", "\u{00E9}"),
    sample("combining_acute", "ascii_and_accents", "e\u{0301}"),
    sample("cjk_han", "east_asian", "\u{6F22}"),
    sample("hangul_syllable", "east_asian", "\u{D55C}"),
    sample("fullwidth_latin_a", "east_asian", "\u{FF21}"),
    sample("ellipsis", "toolkit_glyph", "\u{2026}"),
    sample("middle_dot", "toolkit_glyph", "\u{00B7}"),
    sample("chevron", "toolkit_glyph", "\u{203A}"),
    sample("pointer_triangle", "toolkit_glyph", "\u{25B8}"),
    sample("box_horizontal", "toolkit_glyph", "\u{2500}"),
    sample("box_vertical", "toolkit_glyph", "\u{2502}"),
    sample("box_top_left", "toolkit_glyph", "\u{250C}"),
    sample("box_tee_right", "toolkit_glyph", "\u{251C}"),
    sample("box_bottom_left", "toolkit_glyph", "\u{2514}"),
    sample("block_eighth_1", "toolkit_glyph", "\u{258F}"),
    sample("block_eighth_3", "toolkit_glyph", "\u{258D}"),
    sample("block_eighth_4", "toolkit_glyph", "\u{258C}"),
    sample("block_eighth_6", "toolkit_glyph", "\u{258A}"),
    sample("block_full", "toolkit_glyph", "\u{2588}"),
    sample("braille_dot_1", "toolkit_glyph", "\u{2801}"),
    sample("braille_full", "toolkit_glyph", "\u{28FF}"),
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
    sample("plain_emoji", "emoji_consistent", "\u{1F600}"),
    sample(
        "family_zwj",
        "emoji_consistent",
        "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}",
    ),
    sample("family_first_person", "portable_rewrite", "\u{1F468}"),
    sample("regional_flag_us", "emoji_consistent", "\u{1F1FA}\u{1F1F8}"),
    sample("heart_vs16", "emoji_split", "\u{2764}\u{FE0F}"),
    sample("heart_plain", "portable_rewrite", "\u{2764}"),
    sample("thumbs_up_skin_tone", "emoji_split", "\u{1F44D}\u{1F3FD}"),
    sample("thumbs_up_plain", "portable_rewrite", "\u{1F44D}"),
    sample(
        "rainbow_flag",
        "emoji_split",
        "\u{1F3F3}\u{FE0F}\u{200D}\u{1F308}",
    ),
    sample("white_flag_base", "portable_rewrite", "\u{1F3F3}"),
    sample("zwsp", "emoji_split", "\u{200B}"),
];
```

In `rig/checks/Cargo.toml`, delete:

```toml
[dev-dependencies]
# The width samples every recorded answer holds one value for.
rig-probe = { path = "../probe" }

```

- [ ] **Step 4: See them pass**

Run: `cargo test -p rig-checks --test width_samples --test expected_baselines`

Expected: PASS, 4 tests in each. In `Cargo.lock` `rig-checks` has no dependencies any more.

- [ ] **Step 5: Commit**

```sh
git add Cargo.lock crates/avandar-tui-term rig/checks
git commit -m "test(rig): check the width samples in their new place"
```

### Task 3: The probe, made of the crate's own parts

**Files:**

- Create: in `crates/avandar-tui-term/examples/capability_probe/`: `main.rs`, `raw_queries.rs`, `guards.rs`, `background.rs`, `interactive.rs`
- Modify: in `crates/avandar-tui-term/examples/capability_probe/`: `parsers.rs`, `event_json.rs`, `json_log.rs`, `probe_args.rs`, `section_json.rs`, `probe_sections.rs`, `raw_queries/demand_reader.rs`
- Modify: `Cargo.toml`, `crates/avandar-tui-term/Cargo.toml`, `rig/xterm/src/labs/capability_probe.mjs`
- Move from `rig/probe/src/`: `parsers.rs`, `event_json.rs`, `json_log.rs`, `probe_args.rs`, `section_json/mod.rs`, `section_json/tests.rs`, `probe_sections/mod.rs`, `probe_sections/tests.rs`, `terminal_io/demand_reader.rs`
- Delete: the rest of `rig/probe/`
- Test: `rig/xterm/test/mouse.test.mjs`, `rig/orca/test/run_lab.test.mjs`, and in `crates/avandar-tui-term/examples/capability_probe/`: `section_json/tests.rs`, `probe_sections/tests.rs`

- [ ] **Step 1: The failing test of what the harness builds**

In `rig/xterm/test/mouse.test.mjs`, replace:

```js
    'build', '--manifest-path', '/repo/Cargo.toml', '-p', 'rig-probe', '--example', 'capability_probe',
```

with:

```js
    'build', '--manifest-path', '/repo/Cargo.toml', '-p', 'avandar-tui-term',
    '--example', 'capability_probe', '--features', 'mouse',
```

In `rig/orca/test/run_lab.test.mjs`, replace:

```js
  assert.equal(JSON.parse(runCopy(describeScript, 'capability_probe')).package, 'rig-probe');
```

with:

```js
  const probe = JSON.parse(runCopy(describeScript, 'capability_probe'));
  assert.equal(probe.package, 'avandar-tui-term');
  assert.deepEqual(probe.features, ['mouse']);
```

- [ ] **Step 2: See both fail**

Run `node --test rig/xterm/test/mouse.test.mjs rig/orca/test/run_lab.test.mjs`.

Expect two failures. The build arguments and the description from a copy
without installed packages still name `rig-probe`.

- [ ] **Step 3: The lab file names the new package**

In `rig/xterm/src/labs/capability_probe.mjs`, replace:

```js
  package: 'rig-probe',
  features: [],
```

with:

```js
  package: 'avandar-tui-term',
  features: ['mouse'],
```

Run `node --test rig/xterm/test/mouse.test.mjs rig/orca/test/run_lab.test.mjs`.

Require both suites to pass, including the build arguments and package-free lookup.

Run: `just xterm capability_probe`

Expected: FAIL with ``no example target named `capability_probe` in `avandar-tui-term` package``.

- [ ] **Step 4: Move what stays, with its tests**

Move `rig/probe/src/parsers.rs` to `crates/avandar-tui-term/examples/capability_probe/parsers.rs`.

Move `rig/probe/src/event_json.rs` to `crates/avandar-tui-term/examples/capability_probe/event_json.rs`.

Move `rig/probe/src/json_log.rs` to `crates/avandar-tui-term/examples/capability_probe/json_log.rs`.

In `crates/avandar-tui-term/examples/capability_probe/json_log.rs`, replace:

```rust
pub(crate) fn push_lowercase_hex_byte(output: &mut String, byte: u8) {
```

with:

```rust
pub fn push_lowercase_hex_byte(output: &mut String, byte: u8) {
```

In `crates/avandar-tui-term/examples/capability_probe/json_log.rs`, replace:

```rust
            "rig-probe-json-log-{}-{test_id}",
```

with:

```rust
            "capability-probe-json-log-{}-{test_id}",
```

Move `rig/probe/src/probe_args.rs` to `crates/avandar-tui-term/examples/capability_probe/probe_args.rs`.

In `crates/avandar-tui-term/examples/capability_probe/probe_args.rs`, replace:

```rust
pub enum Osc52Form {
```

with:

```rust
pub enum ClipboardForm {
```

In `crates/avandar-tui-term/examples/capability_probe/probe_args.rs`, replace:

```rust
impl Osc52Form {
```

with:

```rust
impl ClipboardForm {
```

In `crates/avandar-tui-term/examples/capability_probe/probe_args.rs`, replace:

```rust
    pub osc52_form: Osc52Form,
```

with:

```rust
    pub osc52_form: ClipboardForm,
```

In `crates/avandar-tui-term/examples/capability_probe/probe_args.rs`, replace:

```rust
    osc52_form: Option<Osc52Form>,
```

with:

```rust
    osc52_form: Option<ClipboardForm>,
```

In `crates/avandar-tui-term/examples/capability_probe/probe_args.rs`, replace:

```rust
                    Osc52Form::parse(&raw_form)?,
```

with:

```rust
                    ClipboardForm::parse(&raw_form)?,
```

In `crates/avandar-tui-term/examples/capability_probe/probe_args.rs`, replace:

```rust
        osc52_form: partial.osc52_form.unwrap_or(Osc52Form::Auto),
```

with:

```rust
        osc52_form: partial.osc52_form.unwrap_or(ClipboardForm::Auto),
```

In `crates/avandar-tui-term/examples/capability_probe/probe_args.rs`, replace:

```rust
                osc52_form: Osc52Form::Auto,
```

with:

```rust
                osc52_form: ClipboardForm::Auto,
```

In `crates/avandar-tui-term/examples/capability_probe/probe_args.rs`, replace:

```rust
                osc52_form: Osc52Form::Tmux,
```

with:

```rust
                osc52_form: ClipboardForm::Tmux,
```

In `crates/avandar-tui-term/examples/capability_probe/probe_args.rs`, replace:

```rust
            ("auto", Osc52Form::Auto),
            ("plain", Osc52Form::Plain),
            ("tmux", Osc52Form::Tmux),
            ("both", Osc52Form::Both),
```

with:

```rust
            ("auto", ClipboardForm::Auto),
            ("plain", ClipboardForm::Plain),
            ("tmux", ClipboardForm::Tmux),
            ("both", ClipboardForm::Both),
```

Move `rig/probe/src/terminal_io/demand_reader.rs` to `crates/avandar-tui-term/examples/capability_probe/raw_queries/demand_reader.rs`.

In `crates/avandar-tui-term/examples/capability_probe/raw_queries/demand_reader.rs`, replace:

```rust
/// Safety timeout (in milliseconds) when waiting for a `DA1` fence reply (`CSI ? ... c`).
pub const DA1_FENCE_TIMEOUT_MS: u64 = 2_000;

/// Raw bytes collected up to a `DA1` fence or until the fence timeout elapsed.
#[derive(Debug, Clone, PartialEq, Eq)]
```

with:

```rust
/// Raw bytes collected up to a `DA1` fence or until the fence timeout elapsed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
```

Move `rig/probe/src/section_json/mod.rs` to `crates/avandar-tui-term/examples/capability_probe/section_json.rs`.

Move `rig/probe/src/section_json/tests.rs` to `crates/avandar-tui-term/examples/capability_probe/section_json/tests.rs`.

In `crates/avandar-tui-term/examples/capability_probe/section_json/tests.rs`, replace:

```rust
    let snapshot = EnvironmentSnapshot {
        os: "macos",
        arch: "aarch64",
        term: Some("xterm-256color".to_owned()),
        term_program: Some("Orca".to_owned()),
        term_program_version: Some("1.4.0".to_owned()),
        is_tmux: false,
        is_ssh: false,
        has_no_color: true,
        orca_version: Some("1.4.0".to_owned()),
        is_stdin_tty: true,
        is_stdout_tty: true,
    };
    let identity_line = format_identity_section(&snapshot, true, Some("xterm.js(6.0.0)"), false);
    assert!(identity_line.contains(r#""section":"identity""#));
    assert!(identity_line.contains(r#""xtversion":"xterm.js(6.0.0)""#));
```

with:

```rust
    let mut environment = TerminalEnvironment::from_lookup(|name| match name {
        "TERM" => Some("xterm-256color".into()),
        "NO_COLOR" => Some("1".into()),
        _ => None,
    });
    environment.streams.is_stdin_terminal = true;
    let identity_line = format_identity_section(
        &environment,
        true,
        Some("1.4.0"),
        Some("xterm.js(6.0.0)"),
        false,
    );
    assert!(identity_line.contains(r#""section":"identity""#));
    assert!(identity_line.contains(r#""xtversion":"xterm.js(6.0.0)""#));
    assert!(identity_line.contains(r#""term":"xterm-256color","term_program":null"#));
    assert!(identity_line.contains(r#""has_no_color":true,"orca_version":"1.4.0""#));
    assert!(identity_line.contains(r#""is_stdin_tty":true,"is_stdout_tty":false}"#));
```

In `crates/avandar-tui-term/examples/capability_probe/section_json/tests.rs`, replace:

```rust
    let color_reply = ColorReply {
        r: 26,
        g: 27,
        b: 38,
        channels: ["1a1a".to_owned(), "1b1b".to_owned(), "2626".to_owned()],
        luminance: 0.012_345,
        is_dark: true,
    };
    let color_line =
        format_background_color_section("background_color", "initial", 14, Some(&color_reply));
    assert!(color_line.contains(r#""answered":true,"phase":"initial","elapsed_ms":14"#));
```

with:

```rust
    let color = BackgroundColor {
        red: 26,
        green: 27,
        blue: 38,
    };
    let color_line =
        format_background_color_section("background_color", "initial", 14, Some(color));
    assert!(color_line.contains(r#""answered":true,"phase":"initial","elapsed_ms":14"#));
    assert!(color_line.contains(r#""r":26,"g":27,"b":38,"luminance":0.011"#));
```

Move `rig/probe/src/probe_sections/mod.rs` to `crates/avandar-tui-term/examples/capability_probe/probe_sections.rs`.

Move `rig/probe/src/probe_sections/tests.rs` to `crates/avandar-tui-term/examples/capability_probe/probe_sections/tests.rs`.

In `crates/avandar-tui-term/examples/capability_probe/probe_sections/tests.rs`, replace:

```rust
use crate::terminal_io::DemandByteReader;
```

with:

```rust
use crate::raw_queries::DemandByteReader;
```

In `crates/avandar-tui-term/examples/capability_probe/probe_sections/tests.rs`, replace:

```rust
        "rig-probe-sections-{}-{id}.jsonl",
```

with:

```rust
        "capability-probe-sections-{}-{id}.jsonl",
```

In `crates/avandar-tui-term/examples/capability_probe/probe_sections/tests.rs`, replace:

```rust
}

#[test]
fn kitty_keyboard_pops_stack_even_when_pushed_query_fence_times_out() {
```

with:

```rust
}

/// Not on Windows, where the console has no keyboard flags to push.
#[cfg(unix)]
#[test]
fn kitty_keyboard_pops_stack_even_when_pushed_query_fence_times_out() {
```

In `crates/avandar-tui-term/examples/capability_probe/probe_sections/tests.rs`, replace:

```rust
    let mut session = RawQuerySession::for_test(reader);
    let guard = TerminalSessionGuard::acquire(false).expect("detached guard");

    run_kitty_keyboard_section(&mut session, &guard, &mut log)
        .expect("kitty section must recover cleanly");
```

with:

```rust
    let mut session = RawQuerySession::for_test(Some(reader));

    run_kitty_keyboard_section(&mut session, &mut log).expect("kitty section must recover cleanly");
```

In `crates/avandar-tui-term/examples/capability_probe/probe_sections/tests.rs`, replace:

```rust
    assert!(logged.contains("\"hex\":\"1b5b3c75"));
```

with:

```rust
    assert!(logged.contains("\"hex\":\"1b5b3c3175"));
```

In `crates/avandar-tui-term/examples/capability_probe/probe_sections/tests.rs`, replace:

```rust
    });
    let mut session = RawQuerySession::for_test(reader);

```

with:

```rust
    });
    let mut session = RawQuerySession::for_test(Some(reader));

```

In `crates/avandar-tui-term/examples/capability_probe/probe_sections/tests.rs`, replace:

```rust
    let mut non_raw_session = RawQuerySession::detached_for_test();
```

with:

```rust
    let mut non_raw_session = RawQuerySession::for_test(None);
```

In `crates/avandar-tui-term/examples/capability_probe/probe_sections/tests.rs`, replace:

```rust
    let mut initial_timeout_session = RawQuerySession::for_test(empty_reader);
```

with:

```rust
    let mut initial_timeout_session = RawQuerySession::for_test(Some(empty_reader));
```

In `crates/avandar-tui-term/examples/capability_probe/probe_sections/tests.rs`, replace:

```rust
    let mut timeout_session = RawQuerySession::for_test(reader);
```

with:

```rust
    let mut timeout_session = RawQuerySession::for_test(Some(reader));
```

In `crates/avandar-tui-term/examples/capability_probe/probe_sections/tests.rs`, replace:

```rust
fn run_osc52_case(token: Option<&str>, form: Osc52Form, is_tmux: bool) -> String {
    let log_path = temp_log_path();
    let mut log = JsonLog::create(&log_path).expect("log must create");
    let mut session = RawQuerySession::detached_for_test();
```

with:

```rust
fn run_osc52_case(token: Option<&str>, form: ClipboardForm, is_tmux: bool) -> String {
    let log_path = temp_log_path();
    let mut log = JsonLog::create(&log_path).expect("log must create");
    let mut session = RawQuerySession::for_test(None);
```

In `crates/avandar-tui-term/examples/capability_probe/probe_sections/tests.rs`, replace:

```rust
    let unconfigured = run_osc52_case(None, Osc52Form::Both, true);
```

with:

```rust
    let unconfigured = run_osc52_case(None, ClipboardForm::Both, true);
```

In `crates/avandar-tui-term/examples/capability_probe/probe_sections/tests.rs`, replace:

```rust
        (Osc52Form::Auto, false, true, false),
        (Osc52Form::Auto, true, true, true),
        (Osc52Form::Plain, true, true, false),
        (Osc52Form::Tmux, false, false, true),
        (Osc52Form::Both, false, true, true),
```

with:

```rust
        (ClipboardForm::Auto, false, true, false),
        (ClipboardForm::Auto, true, true, true),
        (ClipboardForm::Plain, true, true, false),
        (ClipboardForm::Tmux, false, false, true),
        (ClipboardForm::Both, false, true, true),
```

- [ ] **Step 5: Remove the rest of the old crate**

Delete `rig/probe/Cargo.toml`.

Delete `rig/probe/examples/capability_probe.rs`.

Delete `rig/probe/src/armed_color.rs`.

Delete `rig/probe/src/color_reply/luminance.rs`.

Delete `rig/probe/src/color_reply/mod.rs`.

Delete `rig/probe/src/color_reply/tests.rs`.

Delete `rig/probe/src/environment.rs`.

Delete `rig/probe/src/lib.rs`.

Delete `rig/probe/src/probe_runner.rs`.

Delete `rig/probe/src/sequences.rs`.

Delete `rig/probe/src/session_guard.rs`.

Delete `rig/probe/src/terminal_io/event_burst.rs`.

Delete `rig/probe/src/terminal_io/mod.rs`.

Delete `rig/probe/src/widths.rs`.

In `Cargo.toml`, replace:

```toml
members = ["crates/*", "rig/checks", "rig/probe", "rig/style-alone"]
```

with:

```toml
members = ["crates/*", "rig/checks", "rig/style-alone"]
```

In `crates/avandar-tui-term/Cargo.toml`, replace:

```toml
[[example]]
```

with:

```toml
[[example]]
name = "capability_probe"
required-features = ["mouse"]
# Its parsers have unit tests, which run with the crate's.
test = true

[[example]]
```

- [ ] **Step 6: The program, and see it fail**

Create `crates/avandar-tui-term/examples/capability_probe/main.rs`:

```rust
//! Diagnostic: what this terminal answers, and what it delivers.
//!
//! ```sh
//! cargo run -p avandar-tui-term --features mouse --example capability_probe -- \
//!   --batch --log probe.jsonl
//! ```
//!
//! asks the terminal about its modes, colors and widths, and writes the answers
//! as JSON lines. Without `--batch` it then records every event until Ctrl+C.
//! F12 panics on purpose, to show that the terminal is given back.

mod background;
mod event_json;
mod guards;
mod interactive;
mod json_log;
mod parsers;
mod probe_args;
mod probe_sections;
mod raw_queries;
mod section_json;
mod widths;

use std::error::Error;
use std::process::ExitCode;

use avandar_tui_term::environment::TerminalEnvironment;
use avandar_tui_term::panic::install_panic_hook;

use json_log::JsonLog;
use probe_args::{ProbeArgs, parse_probe_args};
use probe_sections::run_raw_sections;
use raw_queries::RawQuerySession;
use section_json::format_summary_record;

/// What can fail while probing.
type ProbeResult<T> = Result<T, Box<dyn Error>>;

fn main() -> ExitCode {
    let args = match parse_probe_args(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(usage_error) => {
            eprintln!("capability_probe argument error: {usage_error}");
            return ExitCode::from(2);
        }
    };
    install_panic_hook();
    if let Err(error) = run_probe(&args) {
        eprintln!("capability_probe failed: {}", describe_error(&*error));
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn run_probe(args: &ProbeArgs) -> ProbeResult<()> {
    let mut log = JsonLog::create(&args.log_path)?;
    let environment = TerminalEnvironment::detect();
    let mut session = RawQuerySession::open(environment.streams);
    let mut guard = guards::enter_for_questions(session.has_terminal())?;
    run_raw_sections(&mut session, &environment, args, &mut log)?;
    // The raw reader is gone before crossterm reads its first event.
    let mut output = session.into_output();
    let mut reader = interactive::create_event_reader();
    if args.is_batch {
        background::run_whole_section(&mut reader, output.as_mut(), &mut log)?;
        log.write_line(&build_summary("batch"))?;
        log.mark_ready()?;
        return Ok(guard.restore()?);
    }
    let Some(output) = &mut output else {
        return Err(
            "interactive capability_probe requires a TTY; pass --batch for detached runs".into(),
        );
    };
    guard.restore()?;
    let mut guard = guards::enter_for_input(args.is_push_kitty)?;
    let awaited = background::run_first_section(&mut reader, output, &mut log)?;
    log.write_line(&build_summary("interactive"))?;
    log.mark_ready()?;
    interactive::run_event_loop(&mut reader, awaited, &mut log)?;
    Ok(guard.restore()?)
}

fn build_summary(mode: &str) -> String {
    format_summary_record(
        mode,
        interactive::EXIT_CHORD_DESCRIPTION,
        interactive::PANIC_KEY_DESCRIPTION,
    )
}

/// An error and everything that caused it, in one sentence.
fn describe_error(error: &(dyn Error + 'static)) -> String {
    error.source().map_or_else(
        || error.to_string(),
        |source| format!("{error}: {}", describe_error(source)),
    )
}
```

Run: `cargo test -p avandar-tui-term --all-features --example capability_probe`

Expected: FAIL to compile, with ``file not found for module `background` `` and the same for `guards`, `interactive` and `raw_queries`. Every other error is about `section_json` or `probe_sections`, which Step 9 changes. In `Cargo.lock` the package `rig-probe` is gone.

- [ ] **Step 7: Questions to the terminal**

Create `crates/avandar-tui-term/examples/capability_probe/raw_queries.rs`:

```rust
//! Questions to the terminal, and its answers as raw bytes.
//!
//! An app never needs this. crossterm hides these answers, so the probe reads
//! them itself, before crossterm reads its first event.

mod demand_reader;

use std::fs::File;
use std::io::{self, Write};
use std::time::Duration;

use avandar_tui_term::environment::TerminalStreams;
use avandar_tui_term::screen::{ScreenChoice, TerminalOutput};

pub use self::demand_reader::{DemandByteReader, FencedReply};
use crate::json_log::JsonLog;
use crate::parsers::parse_cursor_position;
use crate::section_json::format_write_record;
use crate::widths::WidthSample;

/// Asks what kind of terminal this is. Every terminal answers, so the answer
/// says that whatever came before it is complete.
const DEVICE_ATTRIBUTES_QUERY: &[u8] = b"\x1b[c";

/// How long that answer may take.
const FENCE_TIMEOUT: Duration = Duration::from_secs(2);

/// Asks where the cursor is.
const CURSOR_POSITION_QUERY: &[u8] = b"\x1b[6n";

/// Back to the first column of an empty line.
const CLEAR_LINE: &[u8] = b"\r\x1b[2K";

/// The bytes that turn a private mode of the terminal on or off.
pub fn build_mode_switch(mode: u16, is_on: bool) -> Vec<u8> {
    format!("\x1b[?{mode}{}", if is_on { 'h' } else { 'l' }).into_bytes()
}

/// The bytes that ask whether a private mode is on.
pub fn build_mode_query(mode: u16) -> Vec<u8> {
    format!("\x1b[?{mode}$p").into_bytes()
}

/// The terminal, written to and read from without crossterm.
#[derive(Debug)]
pub struct RawQuerySession {
    output: Option<TerminalOutput>,
    reader: Option<DemandByteReader>,
    has_fence_timed_out: bool,
}

impl RawQuerySession {
    /// Opens the terminal. A run with neither stream on one leaves alone the
    /// terminal it was started from, and every section is empty.
    pub fn open(streams: TerminalStreams) -> Self {
        let has_terminal = streams.is_stdin_terminal || streams.is_stdout_terminal;
        let output = has_terminal
            .then(|| TerminalOutput::open(ScreenChoice::ControllingTerminal).ok())
            .flatten();
        let reader = output.as_ref().and_then(|_| open_reader());
        Self {
            output,
            reader,
            has_fence_timed_out: false,
        }
    }

    /// Whether there is a terminal at all.
    pub const fn has_terminal(&self) -> bool {
        self.output.is_some()
    }

    /// Whether a question can be asked: raw answers can be read here, and the
    /// terminal has answered so far.
    pub const fn can_ask(&self) -> bool {
        self.reader.is_some() && !self.has_fence_timed_out
    }

    /// Whether the terminal once gave no answer in time. Nothing more is asked.
    pub const fn has_fence_timed_out(&self) -> bool {
        self.has_fence_timed_out
    }

    /// Writes `bytes` and records them.
    pub fn write_raw(&mut self, label: &str, bytes: &[u8], log: &mut JsonLog) -> io::Result<()> {
        log.write_line(&format_write_record(label, bytes))?;
        self.output.as_mut().map_or(Ok(()), |output| {
            output.write_all(bytes)?;
            output.flush()
        })
    }

    /// Writes `question` and returns everything the terminal answers.
    pub fn query_fenced(
        &mut self,
        label: &str,
        question: &[u8],
        log: &mut JsonLog,
    ) -> io::Result<FencedReply> {
        if !self.can_ask() {
            return Ok(FencedReply {
                bytes: Vec::new(),
                has_timed_out: self.has_fence_timed_out,
            });
        }
        self.write_raw(label, &[question, DEVICE_ATTRIBUTES_QUERY].concat(), log)?;
        let reply = self.reader.as_mut().map_or_else(
            || Ok(FencedReply::default()),
            |reader| reader.read_until_da1(FENCE_TIMEOUT),
        )?;
        self.has_fence_timed_out = reply.has_timed_out;
        Ok(reply)
    }

    /// How many columns the terminal gives `sample`, and whether it answered in
    /// time. Clears the line again.
    pub fn measure_sample_width(
        &mut self,
        sample: &WidthSample,
        log: &mut JsonLog,
    ) -> io::Result<(Option<u16>, bool)> {
        if self.reader.is_none() && self.has_terminal() {
            return Ok((Some(self.measure_with_console(sample, log)?), false));
        }
        if !self.can_ask() {
            return Ok((None, self.has_fence_timed_out));
        }
        let question = [CLEAR_LINE, sample.text.as_bytes(), CURSOR_POSITION_QUERY].concat();
        let reply = self.query_fenced(&format!("widths:{}", sample.name), &question, log)?;
        self.write_raw("widths:clear", CLEAR_LINE, log)?;
        // The first column is 1.
        let cells = parse_cursor_position(&reply.bytes).map(|cursor| cursor.column - 1);
        Ok((cells.filter(|_| !reply.has_timed_out), reply.has_timed_out))
    }

    /// The same where only the console knows where the cursor is: on Windows.
    fn measure_with_console(&mut self, sample: &WidthSample, log: &mut JsonLog) -> io::Result<u16> {
        let label = format!("widths:{}", sample.name);
        self.write_raw(&format!("{label}:reset"), CLEAR_LINE, log)?;
        let (start_column, _) = crossterm::cursor::position()?;
        self.write_raw(&format!("{label}:sample"), sample.text.as_bytes(), log)?;
        let (end_column, _) = crossterm::cursor::position()?;
        self.write_raw("widths:clear", CLEAR_LINE, log)?;
        Ok(end_column.saturating_sub(start_column))
    }

    /// Stops reading, so that crossterm can, and returns the terminal.
    pub fn into_output(self) -> Option<TerminalOutput> {
        self.output
    }

    /// A session whose answers come from `reader` and whose bytes go nowhere.
    #[cfg(test)]
    pub const fn for_test(reader: Option<DemandByteReader>) -> Self {
        Self {
            output: None,
            reader,
            has_fence_timed_out: false,
        }
    }
}

/// Reads the terminal's own bytes. The Windows console delivers none.
fn open_reader() -> Option<DemandByteReader> {
    if cfg!(windows) {
        return None;
    }
    File::open("/dev/tty").ok().map(DemandByteReader::spawn)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_private_mode_is_switched_and_asked_about_by_its_number() {
        assert_eq!(build_mode_switch(2004, true), b"\x1b[?2004h");
        assert_eq!(build_mode_switch(1004, false), b"\x1b[?1004l");
        assert_eq!(build_mode_query(1002), b"\x1b[?1002$p");
    }

    #[test]
    fn a_session_without_a_terminal_asks_nothing_and_still_records_what_it_writes() {
        let mut session = RawQuerySession::open(TerminalStreams::default());
        assert!(!session.has_terminal() && !session.can_ask());

        let log_path =
            std::env::temp_dir().join(format!("capability-probe-{}.jsonl", std::process::id()));
        let mut log = JsonLog::create(&log_path).expect("create the log");
        let reply = session
            .query_fenced("question", b"?", &mut log)
            .expect("no question");
        assert_eq!(reply, FencedReply::default());
        session
            .write_raw("bytes", b"ab", &mut log)
            .expect("only record");
        let logged = std::fs::read_to_string(&log_path).expect("read the log");
        std::fs::remove_file(&log_path).expect("remove the log");
        assert_eq!(
            logged,
            "{\"kind\":\"write\",\"label\":\"bytes\",\"hex\":\"6162\"}\n"
        );
    }
}
```

- [ ] **Step 8: Two guards**

While the sections ask, only raw mode is on, and leaving resets every mode a section may have left on. After that the probe holds what an app with a mouse holds.

Create `crates/avandar-tui-term/examples/capability_probe/guards.rs`:

```rust
//! The two guards of a run: one while the terminal is asked, one for the input.

use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, Ordering};

use avandar_tui_term::error::TermError;
use avandar_tui_term::guard::{TerminalGuard, TerminalSettings, TerminalStep};
use avandar_tui_term::keyboard::pop_keyboard_flags;
use avandar_tui_term::screen::ScreenChoice;
use ratatui_mouse::DISABLE_MOUSE_REPORTING;

use crate::raw_queries::build_mode_switch;

/// The modes the sections turn on and off besides the mouse's.
pub const PROBED_MODES: [(u16, &str); 3] = [
    (2004, "bracketed_paste"),
    (1004, "focus_events"),
    (2026, "synchronized_output"),
];

/// Whether a section has pushed keyboard flags and not taken them off yet.
static HAS_PUSHED_KEYBOARD_FLAGS: AtomicBool = AtomicBool::new(false);

/// Says whether the terminal's stack holds flags that a section pushed. Say so
/// before pushing: a panic right after it then takes them off.
pub fn set_keyboard_flags_pushed(is_pushed: bool) {
    HAS_PUSHED_KEYBOARD_FLAGS.store(is_pushed, Ordering::Release);
}

/// Raw mode, and at the end a reset of every mode a section may have left on.
pub fn enter_for_questions(has_terminal: bool) -> Result<TerminalGuard, TermError> {
    if !has_terminal {
        return Ok(TerminalGuard::inactive());
    }
    let settings = TerminalSettings::inline_prompt()
        .without_step(TerminalStep::Paste)
        .with_app_step(|_| Ok(()), reset_probed_modes);
    TerminalGuard::enter(ScreenChoice::ControllingTerminal, &settings)
}

/// What an app with a mouse holds, with the keyboard flags when asked for.
pub fn enter_for_input(should_push_keyboard_flags: bool) -> Result<TerminalGuard, TermError> {
    let mut settings = TerminalSettings::inline_prompt()
        .with_step(TerminalStep::Focus)
        .with_step(TerminalStep::Mouse);
    if should_push_keyboard_flags {
        settings = settings.with_step(TerminalStep::KeyboardFlags);
    }
    TerminalGuard::enter(ScreenChoice::ControllingTerminal, &settings)
}

fn reset_probed_modes(mut writer: &mut dyn Write) -> io::Result<()> {
    if HAS_PUSHED_KEYBOARD_FLAGS.swap(false, Ordering::AcqRel) {
        pop_keyboard_flags(&mut writer).map_err(io::Error::other)?;
    }
    writer.write_all(DISABLE_MOUSE_REPORTING)?;
    for (mode, _) in PROBED_MODES {
        writer.write_all(&build_mode_switch(mode, false))?;
    }
    writer.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reset_covers_every_probed_mode_and_pops_flags_only_once() {
        let mut bytes = Vec::new();
        reset_probed_modes(&mut bytes).expect("reset without flags");
        let text = String::from_utf8(bytes).expect("UTF-8");
        assert!(text.starts_with("\x1b[?9l\x1b[?1000l"), "{text:?}");
        assert!(text.ends_with("\x1b[?2004l\x1b[?1004l\x1b[?2026l"));
        assert!(!text.contains("\x1b[<"));

        if cfg!(unix) {
            set_keyboard_flags_pushed(true);
            for has_flags in [true, false] {
                let mut bytes = Vec::new();
                reset_probed_modes(&mut bytes).expect("reset with flags");
                assert_eq!(bytes.starts_with(b"\x1b[<"), has_flags);
            }
        }
    }
}
```

- [ ] **Step 9: The sections over the crate's parts**

In `crates/avandar-tui-term/examples/capability_probe/section_json.rs`, replace:

```rust
use crate::color_reply::ColorReply;
use crate::environment::EnvironmentSnapshot;
```

with:

```rust
use avandar_tui_term::colors::BackgroundColor;
use avandar_tui_term::environment::TerminalEnvironment;

```

In `crates/avandar-tui-term/examples/capability_probe/section_json.rs`, replace:

```rust
    snapshot: &EnvironmentSnapshot,
    is_tty_available: bool,
```

with:

```rust
    environment: &TerminalEnvironment,
    is_tty_available: bool,
    orca_version: Option<&str>,
```

In `crates/avandar-tui-term/examples/capability_probe/section_json.rs`, replace:

```rust
        escape_json_string(snapshot.os),
        escape_json_string(snapshot.arch),
        json_optional_str(snapshot.term.as_deref()),
        json_optional_str(snapshot.term_program.as_deref()),
        json_optional_str(snapshot.term_program_version.as_deref()),
        snapshot.is_tmux,
        snapshot.is_ssh,
        snapshot.has_no_color,
        json_optional_str(snapshot.orca_version.as_deref()),
        snapshot.is_stdin_tty,
        snapshot.is_stdout_tty
```

with:

```rust
        escape_json_string(std::env::consts::OS),
        escape_json_string(std::env::consts::ARCH),
        json_optional_str(environment.term.as_deref()),
        json_optional_str(environment.term_program.as_deref()),
        json_optional_str(environment.term_program_version.as_deref()),
        environment.is_tmux,
        environment.is_ssh,
        environment.is_color_disabled,
        json_optional_str(orca_version),
        environment.streams.is_stdin_terminal,
        environment.streams.is_stdout_terminal
```

In `crates/avandar-tui-term/examples/capability_probe/section_json.rs`, replace:

```rust
    reply: Option<&ColorReply>,
```

with:

```rust
    color: Option<BackgroundColor>,
```

In `crates/avandar-tui-term/examples/capability_probe/section_json.rs`, replace:

```rust
    let Some(color_reply) = reply else {
```

with:

```rust
    let Some(color) = color else {
```

In `crates/avandar-tui-term/examples/capability_probe/section_json.rs`, replace:

```rust
                "\"channels\":null,\"luminance\":null,\"is_dark\":null}}"
```

with:

```rust
                "\"luminance\":null,\"is_dark\":null}}"
```

In `crates/avandar-tui-term/examples/capability_probe/section_json.rs`, replace:

```rust
            "\"channels\":[\"{}\",\"{}\",\"{}\"],\"luminance\":{:.6},\"is_dark\":{}}}"
```

with:

```rust
            "\"luminance\":{:.6},\"is_dark\":{}}}"
```

In `crates/avandar-tui-term/examples/capability_probe/section_json.rs`, replace:

```rust
        color_reply.r,
        color_reply.g,
        color_reply.b,
        escape_json_string(&color_reply.channels[0]),
        escape_json_string(&color_reply.channels[1]),
        escape_json_string(&color_reply.channels[2]),
        color_reply.luminance,
        color_reply.is_dark
```

with:

```rust
        color.red,
        color.green,
        color.blue,
        color.luminance(),
        color.is_dark()
```

In `crates/avandar-tui-term/examples/capability_probe/probe_sections.rs`, replace:

```rust
//! Deterministic capability probe section execution (`identity` through `background_color`).
```

with:

```rust
//! What the terminal answers when asked, one section at a time.
```

In `crates/avandar-tui-term/examples/capability_probe/probe_sections.rs`, replace:

```rust
use crate::armed_color::{ArmedColorListener, run_background_color_section};
use crate::environment::{EnvironmentSnapshot, read_process_environment};
```

with:

```rust
use avandar_tui_term::clipboard::{Osc52Form, build_osc52};
use avandar_tui_term::environment::TerminalEnvironment;
use avandar_tui_term::keyboard::{DEFAULT_KEYBOARD_FLAGS, pop_keyboard_flags, push_keyboard_flags};
use ratatui_mouse::{DISABLE_MOUSE_REPORTING, ENABLE_MOUSE_REPORTING};

use crate::ProbeResult;
use crate::guards::{PROBED_MODES, set_keyboard_flags_pushed};
```

In `crates/avandar-tui-term/examples/capability_probe/probe_sections.rs`, replace:

```rust
use crate::probe_args::{Osc52Form, ProbeArgs};
```

with:

```rust
use crate::probe_args::{ClipboardForm, ProbeArgs};
use crate::raw_queries::{RawQuerySession, build_mode_query, build_mode_switch};
```

In `crates/avandar-tui-term/examples/capability_probe/probe_sections.rs`, replace:

```rust
use crate::sequences::{
    BRACKETED_PASTE_OFF, BRACKETED_PASTE_ON, CELL_SIZE_PIXELS_QUERY, FOCUS_EVENTS_OFF,
    FOCUS_EVENTS_ON, KITTY_KEYBOARD_POP, KITTY_KEYBOARD_PUSH_DISAMBIGUATE, KITTY_KEYBOARD_QUERY,
    MOUSE_SETUP_M1, MOUSE_TEARDOWN_M5, SYNC_OUTPUT_OFF, SYNC_OUTPUT_ON, XTVERSION_QUERY,
    build_decrpm_query, build_osc52_plain, build_osc52_tmux,
};
use crate::terminal_io::{RawQuerySession, TerminalSessionGuard, TerminalWriter};
use crate::widths::WIDTH_SAMPLES;
```

with:

```rust
use crate::widths::WIDTH_SAMPLES;

/// Asks for the terminal's name and version.
const VERSION_QUERY: &[u8] = b"\x1b[>0q";

/// Asks for the keyboard flags that are on.
const KEYBOARD_FLAGS_QUERY: &[u8] = b"\x1b[?u";

/// Asks for the size of a cell in pixels.
const CELL_SIZE_QUERY: &[u8] = b"\x1b[16t";
```

In `crates/avandar-tui-term/examples/capability_probe/probe_sections.rs`, replace:

```rust
    log: &mut JsonLog,
) -> io::Result<EnvironmentSnapshot> {
    let snapshot = read_process_environment();
    let reply = session.query_fenced("identity:xtversion", XTVERSION_QUERY, log)?;
    let xtversion = parse_xtversion_reply(&reply.bytes);
    let json_line = format_identity_section(
        &snapshot,
        session.is_tty_available(),
```

with:

```rust
    environment: &TerminalEnvironment,
    log: &mut JsonLog,
) -> io::Result<()> {
    let reply = session.query_fenced("identity:xtversion", VERSION_QUERY, log)?;
    let xtversion = parse_xtversion_reply(&reply.bytes);
    let orca_version = std::env::var("ORCA_VERSION")
        .ok()
        .filter(|version| !version.is_empty());
    let json_line = format_identity_section(
        environment,
        session.has_terminal(),
        orca_version.as_deref(),
```

In `crates/avandar-tui-term/examples/capability_probe/probe_sections.rs`, replace:

```rust
    log.write_line(&json_line)?;
    Ok(snapshot)
```

with:

```rust
    log.write_line(&json_line)
```

In `crates/avandar-tui-term/examples/capability_probe/probe_sections.rs`, replace:

```rust
fn run_mouse_modes_section(session: &mut RawQuerySession, log: &mut JsonLog) -> io::Result<()> {
    if !session.is_raw_query_supported() || session.has_fence_timed_out() {
```

with:

```rust
fn run_mouse_modes_section(session: &mut RawQuerySession, log: &mut JsonLog) -> io::Result<()> {
    if !session.can_ask() {
```

In `crates/avandar-tui-term/examples/capability_probe/probe_sections.rs`, replace:

```rust
        .flat_map(build_decrpm_query)
```

with:

```rust
        .flat_map(build_mode_query)
```

In `crates/avandar-tui-term/examples/capability_probe/probe_sections.rs`, replace:

```rust
    session.write_raw("mouse_modes:setup_m1", MOUSE_SETUP_M1, log)?;
    let after_m1_reply = session.query_fenced("mouse_modes:after_m1_decrpm", &decrpm_batch, log)?;
    // Always write `MOUSE_TEARDOWN_M5` via `write_raw` once `MOUSE_SETUP_M1` has been emitted.
    session.write_raw("mouse_modes:teardown_m5", MOUSE_TEARDOWN_M5, log)?;
```

with:

```rust
    session.write_raw("mouse_modes:setup_m1", ENABLE_MOUSE_REPORTING, log)?;
    let after_m1_reply = session.query_fenced("mouse_modes:after_m1_decrpm", &decrpm_batch, log)?;
    // Written whether or not the terminal answered: it is on.
    session.write_raw("mouse_modes:teardown_m5", DISABLE_MOUSE_REPORTING, log)?;
```

In `crates/avandar-tui-term/examples/capability_probe/probe_sections.rs`, replace:

```rust
    guard: &TerminalSessionGuard,
    log: &mut JsonLog,
) -> io::Result<(Option<u16>, Option<u16>, bool)> {
    // Mark Kitty pushed on the guard before writing `>1u` so any panic/error pops the stack,
    // and emit `<u` via `write_raw` so a timeout on `pushed_query` never skips popping.
    guard.set_kitty_pushed(true);
    session.write_raw("kitty_keyboard:push", KITTY_KEYBOARD_PUSH_DISAMBIGUATE, log)?;
    let pushed_reply =
        session.query_fenced("kitty_keyboard:pushed_query", KITTY_KEYBOARD_QUERY, log)?;
    session.write_raw("kitty_keyboard:pop", KITTY_KEYBOARD_POP, log)?;
    guard.set_kitty_pushed(false);
    let popped_reply =
        session.query_fenced("kitty_keyboard:popped_query", KITTY_KEYBOARD_QUERY, log)?;
```

with:

```rust
    log: &mut JsonLog,
) -> ProbeResult<(Option<u16>, Option<u16>, bool)> {
    let mut push_bytes = Vec::new();
    push_keyboard_flags(&mut push_bytes, DEFAULT_KEYBOARD_FLAGS)?;
    let mut pop_bytes = Vec::new();
    pop_keyboard_flags(&mut pop_bytes)?;
    // Before the bytes, so that the guard takes the flags off after a failure.
    set_keyboard_flags_pushed(true);
    session.write_raw("kitty_keyboard:push", &push_bytes, log)?;
    let pushed_reply =
        session.query_fenced("kitty_keyboard:pushed_query", KEYBOARD_FLAGS_QUERY, log)?;
    session.write_raw("kitty_keyboard:pop", &pop_bytes, log)?;
    set_keyboard_flags_pushed(false);
    let popped_reply =
        session.query_fenced("kitty_keyboard:popped_query", KEYBOARD_FLAGS_QUERY, log)?;
```

In `crates/avandar-tui-term/examples/capability_probe/probe_sections.rs`, replace:

```rust
fn run_kitty_keyboard_section(
    session: &mut RawQuerySession,
    guard: &TerminalSessionGuard,
    log: &mut JsonLog,
) -> io::Result<()> {
    if !session.is_raw_query_supported() || session.has_fence_timed_out() {
        return log.write_line(&format_kitty_section(
            None,
            None,
            None,
            session.has_fence_timed_out(),
        ));
    }
    let initial_reply =
        session.query_fenced("kitty_keyboard:initial_query", KITTY_KEYBOARD_QUERY, log)?;
```

with:

```rust
fn run_kitty_keyboard_section(session: &mut RawQuerySession, log: &mut JsonLog) -> ProbeResult<()> {
    if !session.can_ask() {
        let has_timed_out = session.has_fence_timed_out();
        return Ok(log.write_line(&format_kitty_section(None, None, None, has_timed_out))?);
    }
    let initial_reply =
        session.query_fenced("kitty_keyboard:initial_query", KEYBOARD_FLAGS_QUERY, log)?;
```

In `crates/avandar-tui-term/examples/capability_probe/probe_sections.rs`, replace:

```rust
        return log.write_line(&format_kitty_section(initial_flags, None, None, true));
    }
    let (pushed_flags, popped_flags, has_timed_out) =
        push_and_pop_kitty_flags(session, guard, log)?;
    log.write_line(&format_kitty_section(
        initial_flags,
        pushed_flags,
        popped_flags,
        has_timed_out,
    ))
```

with:

```rust
        let json_line = format_kitty_section(initial_flags, None, None, true);
        return Ok(log.write_line(&json_line)?);
    }
    let (pushed_flags, popped_flags, has_timed_out) = push_and_pop_kitty_flags(session, log)?;
    let json_line = format_kitty_section(initial_flags, pushed_flags, popped_flags, has_timed_out);
    Ok(log.write_line(&json_line)?)
```

In `crates/avandar-tui-term/examples/capability_probe/probe_sections.rs`, replace:

```rust
    enable_bytes: &[u8],
    disable_bytes: &[u8],
    log: &mut JsonLog,
) -> io::Result<(SingleModeProbe, bool)> {
    if !session.is_raw_query_supported() || session.has_fence_timed_out() {
```

with:

```rust
    log: &mut JsonLog,
) -> io::Result<(SingleModeProbe, bool)> {
    if !session.can_ask() {
```

In `crates/avandar-tui-term/examples/capability_probe/probe_sections.rs`, replace:

```rust
    let decrpm = build_decrpm_query(mode);
    session.write_raw(&format!("modes:{name}:enable"), enable_bytes, log)?;
    let enable_reply =
        session.query_fenced(&format!("modes:{name}:enable_decrpm"), &decrpm, log)?;
    // Always write `disable_bytes` via `write_raw` so a fence timeout on `enable_decrpm` never
    // leaves bracketed paste, focus reporting, or synchronized output enabled.
    session.write_raw(&format!("modes:{name}:disable"), disable_bytes, log)?;
```

with:

```rust
    let decrpm = build_mode_query(mode);
    let enable_bytes = build_mode_switch(mode, true);
    session.write_raw(&format!("modes:{name}:enable"), &enable_bytes, log)?;
    let enable_reply =
        session.query_fenced(&format!("modes:{name}:enable_decrpm"), &decrpm, log)?;
    // Written whether or not the terminal answered: it is on.
    let disable_bytes = build_mode_switch(mode, false);
    session.write_raw(&format!("modes:{name}:disable"), &disable_bytes, log)?;
```

In `crates/avandar-tui-term/examples/capability_probe/probe_sections.rs`, replace:

```rust
    let specs: [(u16, &'static str, &[u8], &[u8]); 3] = [
        (
            2004,
            "bracketed_paste",
            BRACKETED_PASTE_ON,
            BRACKETED_PASTE_OFF,
        ),
        (1004, "focus_events", FOCUS_EVENTS_ON, FOCUS_EVENTS_OFF),
        (2026, "synchronized_output", SYNC_OUTPUT_ON, SYNC_OUTPUT_OFF),
    ];
    let mut entries = Vec::with_capacity(specs.len());
    let mut has_any_timed_out = false;
    for (mode, name, enable_bytes, disable_bytes) in specs {
        let (entry, has_timed_out) =
            probe_single_mode(session, mode, name, enable_bytes, disable_bytes, log)?;
```

with:

```rust
    let mut entries = Vec::with_capacity(PROBED_MODES.len());
    let mut has_any_timed_out = false;
    for (mode, name) in PROBED_MODES {
        let (entry, has_timed_out) = probe_single_mode(session, mode, name, log)?;
```

In `crates/avandar-tui-term/examples/capability_probe/probe_sections.rs`, replace:

```rust
    let reply = session.query_fenced("cell_size:query", CELL_SIZE_PIXELS_QUERY, log)?;
```

with:

```rust
    let reply = session.query_fenced("cell_size:query", CELL_SIZE_QUERY, log)?;
```

In `crates/avandar-tui-term/examples/capability_probe/probe_sections.rs`, replace:

```rust
        Osc52Form::Auto => (true, is_tmux),
        Osc52Form::Plain => (true, false),
        Osc52Form::Tmux => (false, true),
        Osc52Form::Both => (true, true),
    };
    if should_send_plain {
        let plain_bytes = build_osc52_plain(token.as_bytes());
```

with:

```rust
        ClipboardForm::Auto => (true, is_tmux),
        ClipboardForm::Plain => (true, false),
        ClipboardForm::Tmux => (false, true),
        ClipboardForm::Both => (true, true),
    };
    if should_send_plain {
        let plain_bytes = build_osc52(token, Osc52Form::Plain);
```

In `crates/avandar-tui-term/examples/capability_probe/probe_sections.rs`, replace:

```rust
        let tmux_bytes = build_osc52_tmux(token.as_bytes());
```

with:

```rust
        let tmux_bytes = build_osc52(token, Osc52Form::TmuxPassthrough);
```

In `crates/avandar-tui-term/examples/capability_probe/probe_sections.rs`, replace:

```rust
/// Runs all deterministic capability probe sections (`identity` through `background_color`).
///
/// # Errors
///
/// Returns an [`io::Error`] if terminal I/O or JSONL logging fails.
pub fn run_all_probe_sections(
    mut session: RawQuerySession,
    guard: &TerminalSessionGuard,
    args: &ProbeArgs,
    log: &mut JsonLog,
) -> io::Result<(TerminalWriter, ArmedColorListener)> {
    let environment_snapshot = run_identity_section(&mut session, log)?;
    run_mouse_modes_section(&mut session, log)?;
    run_kitty_keyboard_section(&mut session, guard, log)?;
    run_modes_section(&mut session, log)?;
    run_cell_size_section(&mut session, log)?;
    run_widths_section(&mut session, log)?;
    run_osc52_section(&mut session, args, environment_snapshot.is_tmux, log)?;

    // Drop the demand-driven raw reader before `crossterm::event` opens `/dev/tty`.
    let mut writer = session.into_writer();
    let color_listener = run_background_color_section(&mut writer, args.is_batch, log)?;
    Ok((writer, color_listener))
```

with:

```rust
/// Runs every section that reads raw answers.
pub fn run_raw_sections(
    session: &mut RawQuerySession,
    environment: &TerminalEnvironment,
    args: &ProbeArgs,
    log: &mut JsonLog,
) -> ProbeResult<()> {
    run_identity_section(session, environment, log)?;
    run_mouse_modes_section(session, log)?;
    run_kitty_keyboard_section(session, log)?;
    run_modes_section(session, log)?;
    run_cell_size_section(session, log)?;
    run_widths_section(session, log)?;
    Ok(run_osc52_section(session, args, environment.is_tmux, log)?)
```

- [ ] **Step 10: The color and the event loop**

The reader leaves bursts as keys here: the probe records what the terminal delivers, and `rig/expected` has the ten keys of a paste on Windows.

Create `crates/avandar-tui-term/examples/capability_probe/background.rs`:

```rust
//! The question about the background color, and an answer that comes late.

use std::time::{Duration, Instant};

use avandar_tui_term::colors::{BACKGROUND_QUERY, BackgroundColor, BackgroundSettings};
use avandar_tui_term::input::{EventSource, InputReader};
use avandar_tui_term::screen::TerminalOutput;

use crate::ProbeResult;
use crate::json_log::JsonLog;
use crate::section_json::{format_background_color_section, format_write_record};

/// How often the event loop looks for an answer that is still awaited.
const LATE_ANSWER_CHECK: Duration = Duration::from_millis(50);

/// When the question was asked, and until when an answer may still come.
#[derive(Debug, Clone, Copy)]
pub struct AwaitedAnswer {
    asked_at: Instant,
    due_until: Option<Instant>,
}

impl AwaitedAnswer {
    /// How long the event loop may wait before it looks for the answer.
    pub fn limit_wait(&self, wait: Duration) -> Duration {
        match self.due_until {
            Some(due_until) if Instant::now() < due_until => wait.min(LATE_ANSWER_CHECK),
            _ => wait,
        }
    }

    /// Writes down an answer that came after the first section was written.
    pub fn record_late_answer(
        &mut self,
        color: BackgroundColor,
        log: &mut JsonLog,
    ) -> ProbeResult<()> {
        self.due_until = None;
        Ok(log.write_line(&format_background_color_section(
            "background_color_late",
            "late",
            elapsed_ms(self.asked_at),
            Some(color),
        ))?)
    }
}

/// Asks, and waits for as long as an answer may take. For a run without input.
pub fn run_whole_section<S: EventSource>(
    reader: &mut InputReader<S>,
    output: Option<&mut TerminalOutput>,
    log: &mut JsonLog,
) -> ProbeResult<()> {
    let Some(output) = output else {
        let line = format_background_color_section("background_color", "skipped_no_tty", 0, None);
        return Ok(log.write_line(&line)?);
    };
    let first_wait = BackgroundSettings::default().wait;
    let mut settings = BackgroundSettings::default();
    settings.wait = settings.listen_window;
    let asked_at = Instant::now();
    let color = ask(reader, output, &settings, log)?;
    let phase = match color {
        Some(_) if asked_at.elapsed() <= first_wait => "initial",
        Some(_) => "late",
        None => "timeout",
    };
    record_section(phase, asked_at, color, log)
}

/// Asks, and waits no longer than an app would. A later answer is still awaited.
pub fn run_first_section<S: EventSource>(
    reader: &mut InputReader<S>,
    output: &mut TerminalOutput,
    log: &mut JsonLog,
) -> ProbeResult<AwaitedAnswer> {
    let settings = BackgroundSettings::default();
    let asked_at = Instant::now();
    let color = ask(reader, output, &settings, log)?;
    let phase = if color.is_some() {
        "initial"
    } else {
        "armed_pending"
    };
    record_section(phase, asked_at, color, log)?;
    Ok(AwaitedAnswer {
        asked_at,
        due_until: color.is_none().then(|| asked_at + settings.listen_window),
    })
}

fn ask<S: EventSource>(
    reader: &mut InputReader<S>,
    output: &mut TerminalOutput,
    settings: &BackgroundSettings,
    log: &mut JsonLog,
) -> ProbeResult<Option<BackgroundColor>> {
    // What the raw queries left behind is no input.
    reader.discard_pending(|_| false)?;
    log.write_line(&format_write_record(
        "background_color:osc11_query",
        BACKGROUND_QUERY,
    ))?;
    Ok(reader.request_background(output, settings)?)
}

fn record_section(
    phase: &str,
    asked_at: Instant,
    color: Option<BackgroundColor>,
    log: &mut JsonLog,
) -> ProbeResult<()> {
    let elapsed_ms = elapsed_ms(asked_at);
    let line = format_background_color_section("background_color", phase, elapsed_ms, color);
    Ok(log.write_line(&line)?)
}

fn elapsed_ms(asked_at: Instant) -> u64 {
    u64::try_from(asked_at.elapsed().as_millis()).unwrap_or(u64::MAX)
}
```

Create `crates/avandar-tui-term/examples/capability_probe/interactive.rs`:

```rust
//! The event loop: what the terminal delivers, until Ctrl+C.

use std::time::Duration;

use avandar_tui_term::input::{CrosstermEvents, EventSource, InputReader, InputSettings};
use crossterm::event::{Event, KeyCode, KeyEventKind, KeyModifiers};

use crate::ProbeResult;
use crate::background::AwaitedAnswer;
use crate::event_json::format_event_record;
use crate::json_log::JsonLog;

/// The keys that end the program.
pub const EXIT_CHORD_DESCRIPTION: &str = "Ctrl+C";

/// The key that makes it panic.
pub const PANIC_KEY_DESCRIPTION: &str = "F12";

/// How long the loop waits for an event before it goes round again.
const EVENT_WAIT: Duration = Duration::from_secs(60);

/// What an event asks the program to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LoopControl {
    /// Go on.
    Continue,
    /// End, and give the terminal back.
    CleanExit,
    /// Panic, to show that the terminal is given back then too.
    TriggerPanic,
}

/// The toolkit's reader with bursts left as keys: the probe records what the
/// terminal delivers, and not what an app makes of it.
pub fn create_event_reader() -> InputReader {
    create_event_reader_over(CrosstermEvents)
}

fn create_event_reader_over<S: EventSource>(source: S) -> InputReader<S> {
    let mut settings = InputSettings::default();
    settings.paste_burst = None;
    InputReader::with_source(source, settings)
}

/// Records every event, and an awaited color, until Ctrl+C.
///
/// # Panics
///
/// On purpose, when F12 is pressed.
pub fn run_event_loop<S: EventSource>(
    reader: &mut InputReader<S>,
    mut awaited: AwaitedAnswer,
    log: &mut JsonLog,
) -> ProbeResult<()> {
    loop {
        let events = read_burst(reader, awaited.limit_wait(EVENT_WAIT))?;
        if let Some(color) = reader.take_late_background() {
            awaited.record_late_answer(color, log)?;
        }
        let num_leading_presses = count_leading_presses(&events);
        for event in &events {
            log.write_line(&format_event_record(event, num_leading_presses))?;
            match classify_event(event) {
                LoopControl::Continue => {}
                LoopControl::CleanExit => return Ok(()),
                LoopControl::TriggerPanic => panic!("capability_probe triggered test panic"),
            }
        }
    }
}

/// The next event within `wait`, with everything that is already there.
fn read_burst<S: EventSource>(
    reader: &mut InputReader<S>,
    wait: Duration,
) -> ProbeResult<Vec<Event>> {
    let mut events = Vec::new();
    let mut next_wait = wait;
    while let Some(event) = reader.next_event(next_wait)? {
        events.push(event);
        next_wait = Duration::ZERO;
    }
    Ok(events)
}

/// How many keys were pressed before anything else. The Windows console sends a
/// release after each, which does not end the row.
fn count_leading_presses(events: &[Event]) -> usize {
    events
        .iter()
        .map_while(|event| match event {
            Event::Key(key) if key.kind == KeyEventKind::Press => Some(1),
            Event::Key(key) if key.kind == KeyEventKind::Release => Some(0),
            _ => None,
        })
        .sum()
}

fn classify_event(event: &Event) -> LoopControl {
    match event {
        Event::Key(key) if key.kind != KeyEventKind::Press => LoopControl::Continue,
        Event::Key(key)
            if matches!(key.code, KeyCode::Char('c' | 'C'))
                && key.modifiers.contains(KeyModifiers::CONTROL) =>
        {
            LoopControl::CleanExit
        }
        Event::Key(key) if key.code == KeyCode::F(12) && key.modifiers.is_empty() => {
            LoopControl::TriggerPanic
        }
        _ => LoopControl::Continue,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::io;

    use crossterm::event::KeyEvent;

    use super::*;

    /// Events that are all there from the start.
    struct ReadyEvents(VecDeque<Event>);

    impl EventSource for ReadyEvents {
        fn poll(&mut self, _wait: Duration) -> io::Result<bool> {
            Ok(!self.0.is_empty())
        }

        fn read(&mut self) -> io::Result<Event> {
            self.0
                .pop_front()
                .ok_or_else(|| io::Error::other("no event"))
        }
    }

    fn key(code: KeyCode, modifiers: KeyModifiers, kind: KeyEventKind) -> Event {
        Event::Key(KeyEvent::new_with_kind(code, modifiers, kind))
    }

    fn typed(character: char, kind: KeyEventKind) -> Event {
        key(KeyCode::Char(character), KeyModifiers::NONE, kind)
    }

    #[test]
    fn a_burst_stays_keys_and_counts_the_presses_before_anything_else() {
        let mut events = Vec::new();
        for character in "pasted text".chars() {
            events.push(typed(character, KeyEventKind::Press));
            events.push(typed(character, KeyEventKind::Release));
        }
        events.push(Event::FocusLost);
        events.push(typed('x', KeyEventKind::Press));
        let mut reader = create_event_reader_over(ReadyEvents(events.clone().into()));

        let burst = read_burst(&mut reader, Duration::ZERO).expect("read a burst");
        assert_eq!(burst, events);
        assert_eq!(count_leading_presses(&burst), 11);
        assert_eq!(count_leading_presses(&burst[22..]), 0);
        let rest = read_burst(&mut reader, Duration::ZERO).expect("nothing is left");
        assert_eq!(rest, []);
    }

    #[test]
    fn only_a_press_of_ctrl_c_ends_and_only_plain_f12_panics() {
        let ctrl_c = |kind| key(KeyCode::Char('c'), KeyModifiers::CONTROL, kind);
        let f12 = |modifiers| key(KeyCode::F(12), modifiers, KeyEventKind::Press);
        let cases = [
            (ctrl_c(KeyEventKind::Press), LoopControl::CleanExit),
            (ctrl_c(KeyEventKind::Release), LoopControl::Continue),
            (f12(KeyModifiers::NONE), LoopControl::TriggerPanic),
            (f12(KeyModifiers::SHIFT), LoopControl::Continue),
            (typed('q', KeyEventKind::Press), LoopControl::Continue),
            (Event::FocusLost, LoopControl::Continue),
        ];
        for (event, control) in cases {
            assert_eq!(classify_event(&event), control, "{event:?}");
        }
    }
}
```

- [ ] **Step 11: See its tests pass**

Run: `cargo test -p avandar-tui-term --all-features --example capability_probe`

Expected: PASS, including the 38 listed tests and any migrated regressions.

- [ ] **Step 12: See it get the recorded answers**

```sh
set -eo pipefail
compare_probe_report() { node rig/xterm/src/expected_compare.mjs - "rig/expected/$1.json"; }
just xterm capability_probe | compare_probe_report xterm-macos
just xterm-tmux stock capability_probe | compare_probe_report xterm-tmux-stock-macos
just xterm-tmux full capability_probe | compare_probe_report xterm-tmux-full-macos
```

Expected: PASS, three times, with no difference. On Linux the files end in `-linux`.

Run: `cargo clippy -p avandar-tui-term --all-targets --all-features --target x86_64-pc-windows-msvc -- -D warnings`

Expected: PASS. How the console answers is proved on CI, in Task 5.

- [ ] **Step 13: Commit**

```sh
git add -A Cargo.toml Cargo.lock crates/avandar-tui-term rig/probe rig/xterm rig/orca/test/run_lab.test.mjs
git commit -m "refactor(rig): make the capability probe of the toolkit's own parts"
```

### Task 4: The checks that named the old place

**Files:**

- Modify: `rig/checks/src/cmd_shim.rs`
- Test: `rig/checks/tests/m0_docs_invariants.rs`, `rig/checks/tests/windows_runner_cli.rs`

- [ ] **Step 1: See them fail**

Run: `cargo test -p rig-checks --no-fail-fast`

Expected: FAIL, one test: `rig_sleep_ban_and_touched_docs_em_dash_and_local_path_bans_hold`, with `failed to stat` and the path `rig/probe/examples`. The other files name the old crate only in made-up data.

- [ ] **Step 2: Name the new place**

In `rig/checks/tests/m0_docs_invariants.rs`, replace:

```rust
const RIG_SLEEP_SCAN_TARGETS: &str = "rig/iterm2 rig/linux rig/orca rig/probe/examples \
    rig/probe/src rig/checks/src rig/tmux rig/windows rig/xterm/src rig/xterm/web rig/xterm/run.sh \
    rig/xterm/run-tmux.sh";
```

with:

```rust
const RIG_SLEEP_SCAN_TARGETS: &str = "rig/iterm2 rig/linux rig/orca rig/checks/src rig/tmux rig/windows \
    rig/xterm/src rig/xterm/web rig/xterm/run.sh rig/xterm/run-tmux.sh \
    crates/avandar-tui-term/examples/capability_probe";
```

In `rig/checks/tests/m0_docs_invariants.rs`, replace:

```rust
    let built_pieces = "rig/probe rig/xterm rig/tmux rig/iterm2 rig/linux rig/expected";
```

with:

```rust
    let built_pieces = "capability_probe rig/xterm rig/tmux rig/iterm2 rig/linux rig/expected";
```

In `rig/checks/tests/windows_runner_cli.rs`, replace:

```rust
              {{"name":"rig-probe","manifest_path":"{root_text}/rig/probe/Cargo.toml","publish":[],"features":{{"default":[],"internal":[]}}}}
```

with:

```rust
              {{"name":"rig-checks","manifest_path":"{root_text}/rig/checks/Cargo.toml","publish":[],"features":{{"default":[],"internal":[]}}}}
```

In `rig/checks/src/cmd_shim.rs`, replace:

```rust
                "rig-probe-cmd-shim-{}-{test_id}",
```

with:

```rust
                "rig-checks-cmd-shim-{}-{test_id}",
```

- [ ] **Step 3: See them pass**

Run: `cargo test -p rig-checks --no-fail-fast`

Expected: PASS, including all four new sample tests, the source scan and the nested Orca suite.

- [ ] **Step 4: Commit**

```sh
git add rig/checks
git commit -m "test(rig): look for the probe in the crate it belongs to"
```

### Task 5: Prove the migration

**Files:**

- Modify: `README.md`, `crates/avandar-tui-term/README.md`, `docs/architecture.md`, `docs/terminals.md`, `docs/testing.md`, `docs/widgets.md`
- Delete: `docs/plans/m3-term-labs.md`

- [ ] **Step 1: Docs**

The crate in the umbrella:

In `README.md`, after:

```markdown
| [`ratatui-mouse`](crates/ratatui-mouse/README.md) | `mouse` | Mouse reporting, hit areas, text selection, and mouse input for embedded panes |
```

add:

```markdown
| [`avandar-tui-term`](crates/avandar-tui-term/README.md) | `term` | Borrowing the terminal and giving it back after an exit, an error or a panic, whole pastes, the background color, and the clipboard |
```

In `crates/avandar-tui-term/README.md`, replace:

```markdown
`ratatui-mouse`. macOS, Linux and Windows are supported.
```

with:

```markdown
`ratatui-mouse`. macOS, Linux and Windows are supported. The `avandar-tui-kit`
umbrella has this crate as `avandar_tui_kit::term`, behind its `term` feature.
```

In `docs/architecture.md`, delete:

```markdown
├── probe/              unpublished capability_probe crate (moves to avandar-tui-term in M3)
```

In `docs/architecture.md`, replace:

```markdown
It is not published and not in the umbrella until its laboratory has passed in
every configuration of [`terminals.md`](terminals.md).
```

with:

```markdown
The umbrella has the crate as `term`, and its `mouse` feature turns on the
guard's mouse step. Another example, `capability_probe`, is a program anyone can
run to see what their terminal answers and delivers. It gives the recorded
answers of [`terminals.md`](terminals.md), and it is made of this crate's own
parts, apart from the raw answers that crossterm hides from an app.
```

Where the probe is. `docs/decisions.md`, `docs/milestones.md` and the walkthroughs keep the old place, because they say what was true then:

In `docs/terminals.md`, replace:

```markdown
`capability_probe` (in `rig/probe` during Milestone 0, moving to
`avandar-tui-term` in Milestone 3), run inside a terminal, reports what that
configuration does: identity, the mouse modes it accepts and how setup and
teardown leave them, mouse buttons and modifiers, Option/Alt and modified
`Enter`, the kitty keyboard protocol, bracketed paste, focus events,
```

with:

```markdown
`capability_probe`, an example of `avandar-tui-term`, run inside a terminal,
reports what that configuration does: identity, the mouse modes it accepts and
how setup and teardown leave them, mouse buttons and modifiers, Option/Alt and
modified `Enter`, the kitty keyboard protocol, bracketed paste, focus events,
```

In `docs/terminals.md`, replace:

```markdown
anyone can run when an app misbehaves in their terminal.
```

with:

````markdown
anyone can run when an app misbehaves in their terminal:

```sh
cargo run -p avandar-tui-term --features mouse --example capability_probe -- --batch --log probe.jsonl
```

Without `--batch` it goes on and records every key, paste, click and change of
focus until Ctrl+C.
````

In `docs/testing.md`, replace:

```markdown
| `rig/probe` (`capability_probe`, VT reply parsers) | Built and verified across all 13 configurations |
```

with:

```markdown
| `capability_probe` (an example of `avandar-tui-term`, with the parsers of raw answers) | Built and verified across all 13 configurations |
```

In `docs/widgets.md`, replace:

```markdown
1. Add a sample to `WIDTH_SAMPLES` in `rig/probe/src/widths.rs` and to
   `rig/width-samples.json`.
```

with:

```markdown
1. Add a sample to `WIDTH_SAMPLES` in the
   [capability probe](../crates/avandar-tui-term/examples/capability_probe/widths.rs)
   and to `rig/width-samples.json`.
```

```sh
git add README.md docs crates/avandar-tui-term/README.md
git commit -m "docs: say where the capability probe is and what the umbrella has"
```

- [ ] **Step 2: Mechanical checks**

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps
just lint-targets
./scripts/ci/check-features.sh
npm --prefix rig/xterm test
node --test "rig/orca/test/*.test.mjs"
python3 -B -m unittest discover -s rig/iterm2/tests -p 'test_*.py'
cargo test --locked -p rig-checks
cargo test --locked -p avandar-tui-term --features mouse --example capability_probe
```

Expected: every command exits 0, and `check-features.sh` names the umbrella with `term` alone. CI's Linux job lints with Rust 1.88, so run the second command once more as `cargo +1.88.0 clippy` with the same arguments. Fix what they report, then run all of them again.

The crate is published with the others from now on:

```sh
cargo +stable publish --workspace --dry-run
```

Expected: exit 0, with `avandar-tui-term` among the packages it verified. Nothing is uploaded.

- [ ] **Step 3: Terminal layers: every lab in all thirteen configurations**

Keep this migration separate from the input proof. Compare
`capability_probe` with the unchanged files below and run each applicable
`term_lab` and `mouse_lab` scenario. Verify the Windows ATK-69 cases in
CI. Require every comparison before the new width measurements in Task 6.
Stop on a recurrence even when a runner exits successfully.

| Files in `rig/expected` | Commands |
| --- | --- |
| `xterm-macos`, `xterm-tmux-stock-macos`, `xterm-tmux-full-macos` | Block A |
| `xterm-linux`, `xterm-tmux-stock-linux`, `xterm-tmux-full-linux` | Block B |
| `xterm-windows` | CI, in Step 4 |
| `orca`, `orca-tmux` | Block C |
| `iterm2`, `iterm2-tmux-stock`, `iterm2-tmux-full`, `iterm2-tmux-cc` | Block D |

Block A, layers 3 and 4 on a Mac. Block B, the same in the Linux floor container:

```sh
node rig/xterm/src/run_labs.mjs --log-dir target/labs
node rig/xterm/src/run_labs.mjs --tmux stock --log-dir target/labs-tmux-stock
node rig/xterm/src/run_labs.mjs --tmux full --log-dir target/labs-tmux-full
```

```sh
./rig/linux/run.sh node rig/xterm/src/run_labs.mjs --log-dir target/linux-labs
./rig/linux/run.sh node rig/xterm/src/run_labs.mjs --tmux stock --log-dir target/linux-labs-tmux-stock
./rig/linux/run.sh node rig/xterm/src/run_labs.mjs --tmux full --log-dir target/linux-labs-tmux-full
```

Require all six commands to exit 0, with a check mark for each applicable lab and a successful baseline comparison for the probe. Check each `skipped` line against the descriptor.

Block C, layer 5, on a Mac where Orca is open:

```sh
set -eo pipefail
compare_probe_report() { node rig/xterm/src/expected_compare.mjs - "rig/expected/$1.json"; }
just orca capability_probe | compare_probe_report orca
just orca --tmux stock capability_probe | compare_probe_report orca-tmux
just orca --tmux full capability_probe | compare_probe_report orca-tmux
just orca term_lab
just orca --tmux stock term_lab
just orca --tmux full term_lab
just orca mouse_lab keyboard -- --query-modes
```

Passes when the three comparisons report no difference and the other commands exit 0. No terminal it opened is left.

Block D, layer 6, on the machine with the `tuikit-macos` virtual machine:

```sh
set -eo pipefail
compare_probe_report() { node rig/xterm/src/expected_compare.mjs - "rig/expected/$1.json"; }
just iterm2 capability_probe | compare_probe_report iterm2
just iterm2 --tmux stock capability_probe | compare_probe_report iterm2-tmux-stock
just iterm2 --tmux full capability_probe | compare_probe_report iterm2-tmux-full
just iterm2 --tmux cc-full capability_probe | compare_probe_report iterm2-tmux-cc
for mode in none stock full cc-stock cc-full; do
  arguments=(); [ "$mode" = none ] || arguments=(--tmux "$mode")
  just iterm2 term_lab "${arguments[@]}"
done
just iterm2 mouse_lab
just iterm2 --tmux stock mouse_lab
just iterm2 --tmux full mouse_lab
```

Passes when the four comparisons report no difference and the other commands exit 0.

A probe that differs from its file is wrong, not the file. `expected_compare.mjs` names the field, and the section of that name in `probe_sections.rs` asks for it.

- [ ] **Step 4: Keep the migration proof, including Windows**

Retain this plan. Save the revision, the catalog, the thirteen baseline
files and the comparison logs separately from the next task. Set
`BASE` to the reviewed revision before this slice. Use the approved CI path
for this branch. Select the run for this exact revision.

```sh
git diff --exit-code "${BASE:?set the reviewed base}" HEAD -- rig/expected rig/width-samples.json || exit 1
export MIGRATION="$(git rev-parse HEAD)"
gh run list --workflow ci.yml --commit "$MIGRATION" --json databaseId,headSha,status
```

Set `RUN` to its ID. Require all jobs to succeed and the Windows job to
show the moved probe matched `xterm-windows.json`. Check the paired
Windows guards and late retry again against the Task 0 evidence.

```sh
test "$(gh run view "$RUN" --json headSha --jq .headSha)" = "$MIGRATION" &&
  gh run watch "$RUN" --exit-status &&
  just windows --run-id "$RUN" --output-dir "target/windows-ci/$MIGRATION"
```

Do not start Task 6 until that proof and every unchanged comparison in
Step 3 are available. A new measurement cannot replace this evidence.

### Task 6: Measure the two dashboard markers

- [ ] **Step 1: Collect the two new widths separately**

Keep the migration revision reachable. First use a measurement commit
that adds only these samples at the end of the moved probe's
`run_widths_section` loop. Keep the normalizer, expected files, shared
catalog, widget list and all assertions intact for this run. This lets
the Windows job reach the real probe before checking in any widths.

In `examples/capability_probe/probe_sections.rs` replace
`for sample in WIDTH_SAMPLES {` with the following, retaining the body.

```rust
    let markers = [
        crate::widths::WidthSample {
            name: "black_down_triangle",
            category: "toolkit_glyph",
            text: "\u{25BC}",
        },
        crate::widths::WidthSample {
            name: "white_bullet",
            category: "toolkit_glyph",
            text: "\u{25E6}",
        },
    ];
    for sample in WIDTH_SAMPLES.iter().chain(&markers) {
```

```sh
cargo fmt --all --check
git add crates/avandar-tui-term/examples/capability_probe/probe_sections.rs
git commit -m "test(term): measure the two dashboard markers"
export MEASUREMENT="$(git rev-parse HEAD)"
```

Run each Task 5 Step 3 probe separately and collect the raw reports
in a fresh directory for this revision. For Blocks C and D insert `tee`
before each comparison. For Blocks A and B keep the new
`capability_probe/report.json` for each mode. Check the failing output
of each command before starting the next configuration. The old comparator must report
exactly two added keys under `widths.samples`. Record this as a failing
comparison. Any other difference stops the run. Collect Windows on the
same revision through CI. Set `RUN` to its new ID and download
its report even when the comparison fails.

```sh
test "$(gh run view "$RUN" --json headSha --jq .headSha)" = "$MEASUREMENT" &&
  gh run download "$RUN" -n windows-event-logs -D "target/windows-ci/$MEASUREMENT" || exit 1
node rig/xterm/src/expected_compare.mjs \
  "target/windows-ci/$MEASUREMENT/labs/capability_probe/report.json" \
  rig/expected/xterm-windows.json
```

Require both new values to be exactly 1 in each actual report, including
both Orca tmux modes. Keep all reports. A missing reading blocks this
task. If either marker takes another width, stop for a decision. Keep
the printed markers and legend intact.

- [ ] **Step 2: Record only proven answers**

Restore the ordinary loop. Append these same entries to `WIDTH_SAMPLES`
in `examples/capability_probe/widths.rs`.

```rust
    sample("black_down_triangle", "toolkit_glyph", "\u{25BC}"),
    sample("white_bullet", "toolkit_glyph", "\u{25E6}"),
```

Append the matching objects to `rig/width-samples.json`.

```json
[
  { "name": "black_down_triangle", "category": "toolkit_glyph", "code_points": ["25BC"] },
  { "name": "white_bullet", "category": "toolkit_glyph", "code_points": ["25E6"] }
]
```

Append the two observed widths under `widths.samples` in each of the
thirteen expected files. Compare every saved report with its file again
using `expected_compare.mjs`. Require zero differences. Verify no prior
answer or sample moved or changed.

```sh
git diff "$MIGRATION" -- rig/width-samples.json rig/expected
cargo test --locked -p rig-checks --test width_samples --test expected_baselines
cargo test --locked -p avandar-tui-widgets --test measured_glyphs
```

The rig tests must pass. The widget test must fail on an unlisted
one-cell marker. Add only `'▼'` and `'◦'` to the punctuation and markers
in `crates/avandar-tui-widgets/src/style/glyph.rs`. Rerun both test
commands and require success.

- [ ] **Step 3: Verify the final catalog and finish**

```sh
git add crates/avandar-tui-term/examples/capability_probe \
  crates/avandar-tui-widgets/src/style/glyph.rs rig/width-samples.json rig/expected
git commit -m "feat(widgets): list the two measured dashboard markers"
```

Repeat Task 5 Steps 2 to 4 on the final revision, comparing to the
extended answers. In place of the unchanged-file check verify the only
additions since `MIGRATION` are those two samples and their results.
Keep the original revision and evidence separate. Require all thirteen
comparisons and CI to pass. Only then remove the plan and require CI
on the final branch head before landing.

```sh
git rm docs/plans/m3-term-labs.md
git commit -m "docs: remove the finished m3-term-labs plan"
```
