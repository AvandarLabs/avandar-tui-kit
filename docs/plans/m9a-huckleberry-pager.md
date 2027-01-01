# `m9a-huckleberry-pager` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Everything huckleberry-cli's shell draws for a command travels as
styled ratatui lines, and its pager is the toolkit's document.

**Architecture:** A host's frames, steps and output carry
`Vec<Line<'static>>`. The summary and the pager make such lines themselves.
Prompts, listings and receipts still paint text with escape codes, and one
function turns that into lines where it is handed over. The pager is a
`DocumentState` without a cursor, behind the app's own one-handed keys.

**Tech Stack:** Rust edition 2024, ratatui 0.30, and `avandar-tui-kit` with
features `charts`, `document`, `tasks`, `term`, `tokio` and `widgets`, from one
commit.

**Repository:** `jpsyx/huckleberry-cli`, from the branch `feat/toolkit`. Every
path is relative to that repository.

**Specs:** [roadmap, M9.a](../specs/roadmap.md#m9a-avandar-tui-document-viewing-and-opening),
[the view](../specs/avandar-tui-document.md#the-view) and
[the adoption](../specs/avandar-tui-document.md#huckleberry-cli-m9a-huckleberry-pager).

---

## Before you start

| Needs | Command | Expected |
| --- | --- | --- |
| `m6-huckleberry-tasks`, on `feat/toolkit` | `git fetch origin && git show origin/feat/toolkit:src/tui/job.rs \| grep -c "InputQueue<Input, Vec<String>>"` | `1` |
| `m9a-document-open`, on the toolkit's `main` | `curl -fsSL https://raw.githubusercontent.com/AvandarLabs/avandar-tui-kit/main/crates/avandar-tui-kit/Cargo.toml \| grep -E "^document ="` | One line |
| The app passes at its base | `git switch -c feat/toolkit-pager origin/feat/toolkit && cargo test --locked` | 1,477 tests pass |
| The build from before the change | `cargo build && mkdir -p "$BEFORE" && cp target/debug/huckleberry-cli "$BEFORE/"`, after `export BEFORE="$(mktemp -d)"` | The copy is there, outside this repository |

If this is the first update to include ATK-56 or ATK-63, review each
changed curve before any app edits.
After saving `BEFORE` and before Task 1, run the
[chart pin check](README.md#checking-a-new-chart-pin). Keep `TOOLKIT_REV`
and the new `BEFORE` for the rest of this plan. Finish must still report
`0 different` against the build with only the pin changed.

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `document` has the items under [Consumes](#consumes) at its root | `cargo doc -p avandar-tui-document --no-deps` in the toolkit, then its index page | Import from the module that holds it. A missing item is a toolkit change: stop and say so. |
| `src/theme.rs` has `painted_style`, `paint_styled`, `paint_line` and `shared` | `grep -nE "pub (const )?fn (painted_style\|paint_styled\|paint_line\|shared)" src/theme.rs` | They come with `m4-huckleberry-theme`: use the names that are there. |
| The charts of the summary already give lines | `grep -n "to_lines" src/render/summary/*.rs src/render/summary/comparison.rs` | They come with the M5 slices: finish those first. |
| `tests/support/piped_output.py` exists | `ls tests/support` | It belongs to `m4-huckleberry-width`: finish that first. |

## Interfaces

### Consumes

```rust
// avandar_tui_kit::document
impl Document {
    pub fn from_text(text: impl Into<String>) -> Self;
}

#[non_exhaustive]
pub struct DocumentSettings { pub has_cursor: bool, pub text_overflow: LineOverflow, pub preformatted_overflow: LineOverflow }

pub enum DocumentMotion { Up(u16), Down(u16), /* and more */ }

impl DocumentState {
    pub fn new(document: Document, settings: DocumentSettings) -> Self;
    pub fn lay_out(&mut self, size: Size, theme: &Theme);
    pub fn to_lines(&self, size: Size, theme: &Theme) -> Vec<Line<'static>>;
    pub fn apply(&mut self, motion: DocumentMotion) -> DocumentOutcome;
    pub fn handle_key(&mut self, key: &KeyEvent) -> DocumentOutcome;
}

// avandar_tui_kit::widgets::style
pub fn line_to_portable(line: &Line<'_>) -> Line<'static>;
pub fn truncate_line(line: &Line<'_>, width: usize) -> Line<'static>;
pub fn truncate_to_width(text: &str, width: usize) -> Cow<'_, str>;
```

### Produces

```rust
// src/theme.rs
pub fn painted_to_lines(painted: &[String]) -> Vec<Line<'static>>;
pub fn painted_to_line(painted: &str) -> Line<'static>;
impl Theme {
    pub fn line(self, tone: Tone, text: impl Into<String>) -> Line<'static>;
}

// src/prompt/host.rs
pub enum Request { Frame(Vec<Line<'static>>), Step(Vec<Line<'static>>), Show(Vec<Line<'static>>) }
pub fn frame(lines: Vec<Line<'static>>) -> Result<Input>;
pub fn step(lines: Vec<Line<'static>>) -> bool;
pub fn show(lines: Vec<Line<'static>>);

// src/prompt/pager.rs
pub fn page(lines: &[String], theme: Theme) -> Result<()>;

// src/tui/job.rs
pub fn window(output: &[Line<'static>], question: Option<&[Line<'static>]>, height: usize) -> Vec<Line<'static>>;
impl Job {
    pub fn visible(&self, height: usize) -> Vec<Line<'static>>;
}

// src/render/summary/view.rs
impl View<'_> {
    pub fn lines(&self, state: &mut State, size: (u16, u16), theme: Theme) -> Vec<Line<'static>>;
    pub fn table_lines(&self, state: &mut State, size: (u16, u16), theme: Theme) -> Vec<Line<'static>>;
    pub fn comparison_lines(&self, day: Date, column: usize, size: (u16, u16), theme: Theme) -> Vec<Line<'static>>;
}
```

`Forms::render`, `render::print` and `render::note` keep their signatures. Gone:
`tui::draw::painted`, `theme::painted_style`, `host::page` and
`host::show_line`. `theme::paint_styled` is private now.

## Files

No file is deleted: what goes leaves files that stay.

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `Cargo.toml`, `Cargo.lock` | change | The feature `document`, and the toolkit's current commit |
| `src/theme/painted.rs` | create | Painted text as lines: the one reader of escape codes |
| `src/theme.rs` | change | `Theme::line`, and the reader's two functions |
| `src/prompt/host.rs` | change | What a host is asked for, as lines |
| `src/prompt/pager.rs`, `src/prompt/mod.rs` | create, change | A text to read: the document and the app's keys |
| `src/prompt/text.rs`, `src/prompt/select/terminal.rs`, `src/prompt/flow/runner.rs`, `src/prompt/dial/terminal.rs`, `src/listing/mod.rs`, `src/render/mod.rs` | change | Handing painted text over as lines |
| `src/interactive/mod.rs` | change | The help, in the new pager |
| `src/tui/job.rs`, `src/tui/draw/flow.rs` | change | A command's output and question, as lines |
| `src/render/summary/chart.rs`, `src/render/summary/comparison.rs`, `src/render/summary/view.rs` | change | The summary, made of lines |
| `src/summary.rs`, `src/tui/summary.rs`, `src/tui/draw/summary.rs`, `src/tui/draw/mod.rs`, `src/commands/views.rs` | change | The hosts of the summary, and the printed comparison |
| The tests beside them, `tests/form_journeys.rs`, `tests/form_viewers.rs` | change | Reading text out of lines |
| `docs/architecture.md`, `docs/tui.md`, `docs/nomenclature.md`, `docs/decisions.md` | change | What travels to a host, and the pager |

What this slice covers of [the inventory](../inventory/huckleberry-cli.md):

| Entry | Where it goes |
| --- | --- |
| Help browser and pager | The pager is `DocumentState`. The menu of commands stays until `m11-huckleberry-menus`. |
| Prompt host bridge | Stays here. It carries lines now. |
| ANSI-to-ratatui bridge | One module, until the last painter of text is replaced in `m12-huckleberry-prepared` |
| Input queue with last-frame retention | Its frames are lines |
| Panel inside the shell for a running command | Stays here, and draws the lines as they come |

## Rules for this slice

- **What is printed does not change**, on a terminal and in a pipe. The
  comparison of `h summary --curve` is painted where it is printed.
- **What the shell draws does not change either**, but for three things about
  the pager. Another width keeps the line at the top in view, where today it
  keeps a row number. A line break inside a detail stays one, where today it is
  a space. The row of keys ends in an ellipsis where it does not fit, and only
  there.
- **One reader of escape codes.** No screen, and nothing else, reads one. A tab
  in hosted output becomes a space there, as it did where it was drawn.
- **The app's keys come before the document's.** Left goes back, a letter
  scrolls, and an arrow scrolls whatever is held down with it.
- A test that draws a running command takes `host::one_at_a_time()`: drawing
  one sets the size that hosted prompts lay out to, for the whole process.

---

### Task 1: Lines for a host

**Files:**

- Create: `src/theme/painted.rs`
- Change: `src/theme.rs`, `src/prompt/host.rs`, `src/prompt/text.rs`,
  `src/prompt/select/terminal.rs`, `src/prompt/flow/runner.rs`,
  `src/prompt/dial/terminal.rs`, `src/listing/mod.rs`, `src/render/mod.rs`,
  `src/render/summary/view.rs`, `src/summary.rs`, `src/tui/job.rs`,
  `src/tui/draw/flow.rs`, `src/tui/draw/summary.rs`, `src/tui/draw/mod.rs`
- Test: `src/prompt/tests.rs`, `src/interactive/operation.rs`,
  `src/interactive/operation/summary_tests.rs`,
  `src/commands/prepared/tests/lifecycle.rs`,
  `src/commands/prepared/tests/pump.rs`,
  `src/commands/prepared/tests/setup.rs`,
  `src/commands/prepared/tests/sleep.rs`,
  `src/commands/prepared/tests/support.rs`, `src/commands/pump/tests.rs`,
  `src/render/summary/view_tests.rs`,
  `src/render/summary/comparison/tests.rs`, `tests/form_journeys.rs`,
  `tests/form_viewers.rs`

- [ ] **Step 1: Write the failing tests**

In `src/prompt/host.rs`, replace:

```rust
    use crate::theme::Theme;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

with:

```rust
    use crate::theme::{Theme, Tone};
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use ratatui::text::Span;
```

In `src/prompt/host.rs`, replace:

```rust
            lines.iter().any(|line| line.contains("Pick one")),
```

with:

```rust
            lines
                .iter()
                .any(|line| line.to_string().contains("Pick one")),
```

In `src/prompt/host.rs`, replace:

```rust
            lines.iter().any(|line| line.contains("Second")),
```

with:

```rust
            lines.iter().any(|line| line.to_string().contains("Second")),
```

In `src/prompt/host.rs`, replace:

```rust
            assert_eq!(lines, [expected]);
```

with:

```rust
            assert_eq!(lines, [Line::from(expected)]);
            reply.send(Reply::Shown).expect("the writer is listening");
        }
        printing.join().expect("printing ends");
        remove();
    }

    #[test]
    fn a_host_gets_styles_and_never_an_escape_code() {
        let _serial = one_at_a_time();
        let channel = install();
        let theme = Theme::dark(true);
        let printing = std::thread::spawn(move || {
            crate::render::print(&[theme.success("Saved")]);
            crate::render::note(&theme.muted("in ml"));
        });
        for (text, tone) in [("Saved", Tone::Success), ("in ml", Tone::Muted)] {
            let (request, reply) = channel.requests.recv().expect("output");
            let Request::Show(lines) = request else {
                panic!("output does not wait for a key");
            };
            let styled = Span::styled(text, theme.style(tone));
            assert_eq!(lines, [Line::from(styled)]);
```

- [ ] **Step 2: Run them**

Run: `cargo test --lib prompt::host`

Expected: FAIL. It does not compile: `cannot find type 'Line' in this scope`,
because a host is still handed text.

- [ ] **Step 3: Read painted text in one place**

Create `src/theme/painted.rs`:

```rust
//! Painted text as lines of widgets.
//!
//! Everything a host draws travels as ratatui lines. Prompts, lists and
//! receipts still paint their text with escape codes, because that is what a
//! terminal takes when there is no shell. This is the one place that reads
//! those codes back, on the way to a host, so no screen has to.

use avandar_tui_kit::widgets::style::line_to_portable;
use ratatui::style::Style;
use ratatui::text::{Line, Span};

use super::sgr::sgr_to_style;

/// Painted lines, each as [`painted_to_line`] reads it.
#[must_use]
pub fn painted_to_lines(painted: &[String]) -> Vec<Line<'static>> {
    painted.iter().map(|line| painted_to_line(line)).collect()
}

/// One painted line, with a span for each escape sequence in it. The text
/// comes out in the form every terminal gives the same width.
#[must_use]
pub fn painted_to_line(painted: &str) -> Line<'static> {
    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut rest = painted;
    let mut style = Style::new();
    while let Some(escape) = rest.find('\u{1b}') {
        push(&mut spans, &rest[..escape], style);
        let Some(end) = rest[escape..].find('m') else {
            rest = "";
            break;
        };
        // `\x1b[` is two characters, and the body runs to the `m`.
        style = sgr_to_style(&rest[escape + 2..escape + end]);
        rest = &rest[escape + end + 1..];
    }
    push(&mut spans, rest, style);
    line_to_portable(&Line::from(spans))
}

fn push(spans: &mut Vec<Span<'static>>, text: &str, style: Style) {
    if !text.is_empty() {
        spans.push(Span::styled(text.to_owned(), style));
    }
}

#[cfg(test)]
mod tests {
    use ratatui::style::Modifier;

    use super::*;
    use crate::theme::{Theme, Tone};

    #[test]
    fn a_painted_line_keeps_the_colour_of_each_part() {
        let theme = Theme::dark(true);
        let painted = format!("{}  {}", theme.accent("Last fed"), theme.value("36m ago"));
        let line = painted_to_line(&painted);
        let texts: Vec<&str> = line.spans.iter().map(|span| &*span.content).collect();
        assert_eq!(texts, ["Last fed", "  ", "36m ago"]);
        assert_eq!(line.spans[0].style, theme.style(Tone::Accent));
        assert_eq!(line.spans[1].style, Style::new());
        assert_eq!(line.spans[2].style, theme.style(Tone::Value));
    }

    #[test]
    fn a_line_with_no_colour_in_it_is_one_plain_span() {
        let line = painted_to_line("nothing logged");
        assert_eq!(line, Line::from(Span::raw("nothing logged")));
        assert_eq!(painted_to_line(""), Line::default());
    }

    #[test]
    fn a_bold_role_is_still_bold() {
        let line = painted_to_line(&Theme::dark(true).heading("Wren"));
        assert!(line.spans[0].style.add_modifier.contains(Modifier::BOLD));
    }

    #[test]
    fn a_picture_comes_out_in_its_plain_form() {
        let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
        let line = painted_to_line(&Theme::dark(true).value(family));
        assert_eq!(line.spans[0].content, "\u{1F468}");
    }

    #[test]
    fn a_line_painted_again_is_the_line_it_was() {
        let theme = Theme::dark(true);
        let painted = [theme.heading("Wren"), String::new(), theme.muted("a word")];
        let lines = painted_to_lines(&painted);
        let again: Vec<String> = lines.iter().map(|line| theme.paint_line(line)).collect();
        assert_eq!(again, painted);
    }
}
```

In `src/theme.rs`, replace:

```rust
mod sgr;
```

with:

```rust
mod painted;
mod sgr;

pub use painted::{painted_to_line, painted_to_lines};
```

In `src/theme.rs`, delete:

```rust
/// The style that the body of an escape sequence in a painted line asks for.
#[must_use]
pub fn painted_style(body: &str) -> Style {
    sgr::sgr_to_style(body)
}

```

In `src/theme.rs`, replace:

```rust
                let line = crate::tui::draw::painted(&theme.paint(tone, "hello"));
```

with:

```rust
                let line = painted_to_line(&theme.paint(tone, "hello"));
```

- [ ] **Step 4: Hand lines to the host**

In `src/prompt/host.rs`, replace:

```rust
use crossterm::event::KeyEvent;
```

with:

```rust
use crossterm::event::KeyEvent;
use ratatui::text::Line;
```

In `src/prompt/host.rs`, replace:

```rust
    Frame(Vec<String>),
    /// Draw these lines and carry on without waiting: one frame of an
    /// animation, which is a picture rather than a question.
    Step(Vec<String>),
    /// Show these lines as output, and carry on without waiting.
    Show(Vec<String>),
```

with:

```rust
    Frame(Vec<Line<'static>>),
    /// Draw these lines and carry on without waiting: one frame of an
    /// animation, which is a picture rather than a question.
    Step(Vec<Line<'static>>),
    /// Show these lines as output, and carry on without waiting.
    Show(Vec<Line<'static>>),
```

In `src/prompt/host.rs`, replace:

```rust
pub fn frame(lines: Vec<String>) -> Result<Input> {
```

with:

```rust
pub fn frame(lines: Vec<Line<'static>>) -> Result<Input> {
```

In `src/prompt/host.rs`, replace:

```rust
        let Input::Key(key) = frame(shown)? else {
```

with:

```rust
        let Input::Key(key) = frame(crate::theme::painted_to_lines(&shown))? else {
```

In `src/prompt/host.rs`, replace:

```rust
pub fn step(lines: Vec<String>) -> bool {
```

with:

```rust
pub fn step(lines: Vec<Line<'static>>) -> bool {
```

In `src/prompt/host.rs`, replace:

```rust
pub fn show(lines: Vec<String>) {
    let _ = send(Request::Show(lines));
}

/// Shows one line, when that is all there is.
pub fn show_line(line: &str) {
    show(vec![line.to_owned()]);
```

with:

```rust
pub fn show(lines: Vec<Line<'static>>) {
    let _ = send(Request::Show(lines));
```

In `src/render/mod.rs`, replace:

```rust

/// Writes lines to stdout, which is where data goes.
```

with:

```rust

use crate::theme::{painted_to_line, painted_to_lines};

/// Writes lines to stdout, which is where data goes.
```

In `src/render/mod.rs`, replace:

```rust
        crate::prompt::host::show(lines.to_vec());
```

with:

```rust
        crate::prompt::host::show(painted_to_lines(lines));
```

In `src/render/mod.rs`, replace:

```rust
        crate::prompt::host::show_line(line);
```

with:

```rust
        crate::prompt::host::show(vec![painted_to_line(line)]);
```

In `src/prompt/text.rs`, replace:

```rust
use crate::theme::Theme;
```

with:

```rust
use crate::theme::{Theme, painted_to_lines};
```

In `src/prompt/text.rs`, replace:

```rust
        match crate::prompt::host::frame(lines)? {
```

with:

```rust
        match crate::prompt::host::frame(painted_to_lines(&lines))? {
```

In `src/prompt/select/terminal.rs`, replace:

```rust
    theme::Theme,
```

with:

```rust
    theme::{Theme, painted_to_lines},
```

In `src/prompt/select/terminal.rs`, replace:

```rust
        let crate::prompt::host::Input::Key(key) = crate::prompt::host::frame(lines)? else {
```

with:

```rust
        let input = crate::prompt::host::frame(painted_to_lines(&lines))?;
        let crate::prompt::host::Input::Key(key) = input else {
```

In `src/prompt/flow/runner.rs`, replace:

```rust
    theme::Theme,
```

with:

```rust
    theme::{Theme, painted_to_lines},
```

In `src/prompt/flow/runner.rs`, replace:

```rust
        let input = host::frame(form.render(now_seconds(), size, theme))?;
```

with:

```rust
        let lines = form.render(now_seconds(), size, theme);
        let input = host::frame(painted_to_lines(&lines))?;
```

In `src/prompt/dial/terminal.rs`, replace:

```rust
use crate::theme::Theme;
```

with:

```rust
use crate::theme::{Theme, painted_to_lines};
```

In `src/prompt/dial/terminal.rs`, replace:

```rust
        let host::Input::Key(key) = host::frame(draw::render(label, &dial, width, theme))? else {
```

with:

```rust
        let lines = painted_to_lines(&draw::render(label, &dial, width, theme));
        let host::Input::Key(key) = host::frame(lines)? else {
```

In `src/prompt/dial/terminal.rs`, replace:

```rust
                    if host::step(draw::render(label, &passing, width, theme)) {
```

with:

```rust
                    let lines = painted_to_lines(&draw::render(label, &passing, width, theme));
                    if host::step(lines) {
```

In `src/prompt/dial/terminal.rs`, replace:

```rust
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

with:

```rust
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use ratatui::text::Line;
```

In `src/prompt/dial/terminal.rs`, replace:

```rust
    fn middle(lines: &[String]) -> String {
        lines
            .iter()
```

with:

```rust
    fn middle(lines: &[Line<'_>]) -> String {
        lines
            .iter()
            .map(ToString::to_string)
```

In `src/listing/mod.rs`, replace:

```rust
use crate::theme::{Theme, Tone};
```

with:

```rust
use crate::theme::{Theme, Tone, painted_to_lines};
```

In `src/listing/mod.rs`, replace:

```rust
                .collect();
            let key = match crate::prompt::host::frame(drawn)? {
```

with:

```rust
                .collect::<Vec<_>>();
            let key = match crate::prompt::host::frame(painted_to_lines(&drawn))? {
```

In `src/listing/mod.rs`, replace:

```rust
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

with:

```rust
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        use ratatui::text::Text;
```

In `src/listing/mod.rs`, replace:

```rust
                    frames.push(lines.join("\n"));
```

with:

```rust
                    frames.push(Text::from(lines).to_string());
```

In `src/listing/mod.rs`, replace:

```rust
                    output.push_str(&lines.join("\n"));
```

with:

```rust
                    output.push_str(&Text::from(lines).to_string());
```

- [ ] **Step 5: Keep them in the panel**

In `src/tui/job.rs`, replace:

```rust
use avandar_tui_kit::tasks::InputQueue;
```

with:

```rust
use avandar_tui_kit::tasks::InputQueue;
use ratatui::text::Line;
```

In `src/tui/job.rs`, replace:

```rust
use crate::theme::Theme;
```

with:

```rust
use crate::theme::{Theme, painted_to_lines};
```

In `src/tui/job.rs`, replace:

```rust
pub fn window(output: &[String], question: Option<&[String]>, height: usize) -> Vec<String> {
```

with:

```rust
pub fn window(
    output: &[Line<'static>],
    question: Option<&[Line<'static>]>,
    height: usize,
) -> Vec<Line<'static>> {
```

In `src/tui/job.rs`, replace:

```rust
                lines.push(String::new());
```

with:

```rust
                lines.push(Line::default());
```

In `src/tui/job.rs`, replace:

```rust
        None if lines.is_empty() => lines.push(String::new()),
```

with:

```rust
        None if lines.is_empty() => lines.push(Line::default()),
```

In `src/tui/job.rs`, replace:

```rust
    exchange: InputQueue<Input, Vec<String>>,
```

with:

```rust
    exchange: InputQueue<Input, Vec<Line<'static>>>,
```

In `src/tui/job.rs`, replace:

```rust
    output: Vec<String>,
```

with:

```rust
    output: Vec<Line<'static>>,
```

In `src/tui/job.rs`, replace:

```rust
    pub fn idle(title: &str, output: &[String]) -> Self {
```

with:

```rust
    pub fn idle(title: &str, output: &[Line<'static>]) -> Self {
```

In `src/tui/job.rs`, replace:

```rust
        if forms.phase() == Phase::Collecting {
            self.exchange.show(forms.render(now, size, self.theme));
```

with:

```rust
        let theme = self.theme;
        let draw = |forms: &Forms| painted_to_lines(&forms.render(now, size, theme));
        if forms.phase() == Phase::Collecting {
            self.exchange.show(draw(forms));
```

In `src/tui/job.rs`, replace:

```rust
        } else if forms.phase() == Phase::Collecting {
            self.exchange.show(forms.render(now, size, self.theme));
```

with:

```rust
        } else if forms.phase() == Phase::Collecting {
            self.exchange.show(draw(forms));
```

In `src/tui/job.rs`, replace:

```rust
    pub fn visible(&self, height: usize) -> Vec<String> {
```

with:

```rust
    pub fn visible(&self, height: usize) -> Vec<Line<'static>> {
```

In `src/tui/job.rs`, replace:

```rust
    fn lines(texts: &[&str]) -> Vec<String> {
        texts.iter().map(|text| (*text).to_owned()).collect()
```

with:

```rust
    fn lines(texts: &[&'static str]) -> Vec<Line<'static>> {
        texts.iter().copied().map(Line::from).collect()
```

In `src/tui/job.rs`, replace:

```rust
        assert_eq!(shown, ["a receipt", "", "Ready?", "> 1. Continue"]);
```

with:

```rust
        assert_eq!(shown, lines(&["a receipt", "", "Ready?", "> 1. Continue"]));
```

In `src/tui/job.rs`, replace:

```rust
        assert_eq!(job.visible(20), ["a receipt"], "nothing was asked yet");
```

with:

```rust
        assert_eq!(
            job.visible(20),
            lines(&["a receipt"]),
            "nothing was asked yet"
        );
```

In `src/tui/job.rs`, replace:

```rust
        assert_eq!(job.visible(20), ["a receipt", "", "When?", "> 30"]);
        job.exchange.show(Vec::new());
        assert_eq!(job.visible(20), ["a receipt"], "a frame without lines");
```

with:

```rust
        assert_eq!(job.visible(20), lines(&["a receipt", "", "When?", "> 30"]));
        job.exchange.show(Vec::new());
        assert_eq!(
            job.visible(20),
            lines(&["a receipt"]),
            "a frame without lines"
        );
```

In `src/tui/job.rs`, replace:

```rust
            ["four", "", "Ready?"],
```

with:

```rust
            lines(&["four", "", "Ready?"]),
```

In `src/tui/job.rs`, replace:

```rust
        assert_eq!(window(&[], None, 10), [""]);
```

with:

```rust
        assert_eq!(window(&[], None, 10), lines(&[""]));
```

In `src/tui/job.rs`, replace:

```rust
        assert_eq!(window(&lines(&["done"]), None, 10), ["done"]);
```

with:

```rust
        assert_eq!(window(&lines(&["done"]), None, 10), lines(&["done"]));
```

In `src/tui/draw/flow.rs`, replace:

```rust
//! What it draws comes from the prompts themselves, painted rather than
//! rewritten, so there is still one implementation of every question in this
//! tool. See [`crate::prompt::host`].
```

with:

```rust
//! What it draws are the lines of the prompts themselves, so there is still one
//! implementation of every question in this tool. See [`crate::prompt::host`].
```

In `src/tui/draw/flow.rs`, replace:

```rust
use super::{Panel, painted, panel_block};
```

with:

```rust
use super::{Panel, panel_block};
```

In `src/tui/draw/flow.rs`, replace:

```rust
    let lines = job
        .visible(usize::from(inner.height))
        .iter()
        .map(|line| painted(line))
        .collect::<Vec<_>>();
```

with:

```rust
    let lines = job.visible(usize::from(inner.height));
```

- [ ] **Step 6: Take the reader out of the drawing**

Its tests went with it. Three tests that draw a running command now take the
host's lock: the size they set reached other tests, which failed about one run
in seven.

In `src/tui/draw/mod.rs`, delete:

```rust
use ratatui::style::Style;
```

In `src/tui/draw/mod.rs`, replace:

```rust
use crate::theme::{Theme, Tone, painted_style};
```

with:

```rust
use crate::theme::{Theme, Tone};
```

In `src/tui/draw/mod.rs`, delete:

```rust
}

/// A themed line of text as widgets.
///
/// The prompts and the listings paint with escape codes, because that is what
/// stdout takes. Inside the shell those same lines are drawn as spans, so a
/// hosted question keeps its colour without a second renderer existing to
/// drift from the first. The text comes out in the form every terminal gives
/// the same width.
#[must_use]
pub fn painted(line: &str) -> Line<'static> {
    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut rest = line;
    let mut style = Style::new();
    while let Some(escape) = rest.find('\u{1b}') {
        if escape > 0 {
            push(&mut spans, &rest[..escape], style);
        }
        let Some(end) = rest[escape..].find('m') else {
            rest = "";
            break;
        };
        // `\x1b[` is two characters, and the body runs to the `m`.
        style = painted_style(&rest[escape + 2..escape + end]);
        rest = &rest[escape + end + 1..];
    }
    push(&mut spans, rest, style);
    line_to_portable(&Line::from(spans))
}

fn push(spans: &mut Vec<Span<'static>>, text: &str, style: Style) {
    if !text.is_empty() {
        spans.push(Span::styled(text.to_owned(), style));
    }
```

In `src/tui/draw/mod.rs`, replace:

```rust
    fn summary_stays_visible_while_a_command_uses_the_left_panel() {
```

with:

```rust
    fn summary_stays_visible_while_a_command_uses_the_left_panel() {
        // Drawing a command tells its prompts how big the panel is.
        let _serial = crate::prompt::host::one_at_a_time();
```

In `src/tui/draw/mod.rs`, replace:

```rust
    fn trouble_and_a_hosted_line_draw_a_picture_in_its_plain_form() {
```

with:

```rust
    fn trouble_draws_a_picture_in_its_plain_form() {
```

In `src/tui/draw/mod.rs`, delete:

```rust
        let line = painted(&crate::theme::Theme::dark(true).value(FAMILY));
        assert_eq!(line.spans[0].content, "\u{1F468}");
```

In `src/tui/draw/mod.rs`, replace:

```rust
    fn a_themed_line_keeps_its_colour_when_it_is_drawn_as_widgets() {
        let themed = crate::theme::Theme::dark(true);
        let line = format!("{}  {}", themed.accent("Last fed"), themed.value("36m ago"));
        let drawn = painted(&line);
        let texts: Vec<&str> = drawn
            .spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect();
        assert_eq!(texts, ["Last fed", "  ", "36m ago"]);
        assert_eq!(drawn.spans[0].style, themed.style(Tone::Accent));
        assert_eq!(drawn.spans[2].style, themed.style(Tone::Value));
    }

    #[test]
    fn a_line_with_no_colour_in_it_draws_as_one_plain_span() {
        let drawn = painted("nothing logged");
        assert_eq!(drawn.spans.len(), 1);
        assert_eq!(drawn.spans[0].content.as_ref(), "nothing logged");
        assert_eq!(drawn.spans[0].style.fg, None);
    }

    #[test]
    fn a_bold_role_is_still_bold_once_it_is_a_widget() {
        let themed = crate::theme::Theme::dark(true);
        let drawn = painted(&themed.heading("Wren"));
        assert!(
            drawn.spans[0]
                .style
                .add_modifier
                .contains(ratatui::style::Modifier::BOLD),
            "the palette says this role is bold, so the widget is too"
        );
    }

    #[test]
    fn an_active_dial_keeps_its_selected_value_and_instructions_visible() {
        use crate::prompt::dial::{draw, model::Dial, wheel::Wheel};
```

with:

```rust
    fn an_active_dial_keeps_its_selected_value_and_instructions_visible() {
        use crate::prompt::dial::{draw, model::Dial, wheel::Wheel};
        // Drawing a command tells its prompts how big the panel is.
        let _serial = crate::prompt::host::one_at_a_time();
```

In `src/tui/draw/mod.rs`, replace:

```rust
        let job = crate::tui::job::Job::idle("Log sleep", &lines);
```

with:

```rust
        let drawn = crate::theme::painted_to_lines(&lines);
        let job = crate::tui::job::Job::idle("Log sleep", &drawn);
```

In `src/tui/draw/mod.rs`, replace:

```rust
        let mut app = loaded();
        let job = crate::tui::job::Job::idle("Diaper", &["wet or dirty?".to_owned()]);
```

with:

```rust
        // Drawing a command tells its prompts how big the panel is.
        let _serial = crate::prompt::host::one_at_a_time();
        let mut app = loaded();
        let job = crate::tui::job::Job::idle("Diaper", &["wet or dirty?".into()]);
```

In `src/tui/draw/summary.rs`, replace:

```rust
use super::{App, Panel, painted, panel_block};
use crate::theme::Theme;
```

with:

```rust
use super::{App, Panel, panel_block};
use crate::theme::{Theme, painted_to_lines};
```

In `src/tui/draw/summary.rs`, replace:

```rust
    );
    frame.render_widget(
        Paragraph::new(lines.iter().map(|line| painted(line)).collect::<Vec<_>>()),
        inner,
    );
```

with:

```rust
    );
    frame.render_widget(Paragraph::new(painted_to_lines(&lines)), inner);
```

In `src/tui/draw/summary.rs`, replace:

```rust
    frame.render_widget(outline, area);
    frame.render_widget(
        Paragraph::new(lines.iter().map(|line| painted(line)).collect::<Vec<_>>()),
        inner,
    );
```

with:

```rust
    frame.render_widget(outline, area);
    frame.render_widget(Paragraph::new(painted_to_lines(lines)), inner);
```

In `src/summary.rs`, replace:

```rust
    theme::Theme,
```

with:

```rust
    theme::{Theme, painted_to_lines},
```

In `src/summary.rs`, replace:

```rust
        if let host::Input::Key(key) = host::frame(lines)?
```

with:

```rust
        if let host::Input::Key(key) = host::frame(painted_to_lines(&lines))?
```

In `src/summary.rs`, replace:

```rust
                let lines: Vec<_> = lines
                    .iter()
                    .map(|line| crate::tui::draw::painted(line))
                    .collect();
                frame.render_widget(Paragraph::new(lines), area);
```

with:

```rust
                frame.render_widget(Paragraph::new(painted_to_lines(&lines)), area);
```

In `src/render/summary/view.rs`, replace:

```rust
    theme::Theme,
```

with:

```rust
    theme::{Theme, painted_to_line, painted_to_lines},
```

In `src/render/summary/view.rs`, replace:

```rust
        notes
            .iter()
            .map(|line| crate::tui::draw::painted(line))
            .collect()
```

with:

```rust
        painted_to_lines(&notes)
```

In `src/render/summary/view.rs`, replace:

```rust
    let painted = crate::tui::draw::painted(line);
```

with:

```rust
    let painted = painted_to_line(line);
```

- [ ] **Step 7: Read text out of lines in the tests**

In `src/prompt/tests.rs`, replace:

```rust
            Request::Frame(lines) => (lines, reply),
```

with:

```rust
            Request::Frame(lines) => (lines.iter().map(ToString::to_string).collect(), reply),
```

In `src/interactive/operation.rs`, replace:

```rust
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

with:

```rust
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        use ratatui::text::Text;
```

In `src/interactive/operation.rs`, replace:

```rust
                    frames.push(lines.join("\n"));
```

with:

```rust
                    frames.push(Text::from(lines).to_string());
```

In `src/interactive/operation.rs`, replace:

```rust
                    output.push_str(&lines.join("\n"));
```

with:

```rust
                    output.push_str(&Text::from(lines).to_string());
```

In `src/interactive/operation/summary_tests.rs`, replace:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

with:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::text::Text;
```

In `src/interactive/operation/summary_tests.rs`, replace:

```rust
                frames.push(lines.join("\n"));
```

with:

```rust
                frames.push(Text::from(lines).to_string());
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

with:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::text::Text;
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
        assert!(job.visible(24).join("\n").contains("unfinished"));
```

with:

```rust
        assert!(
            Text::from(job.visible(24))
                .to_string()
                .contains("unfinished")
        );
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
            job.visible(24).join("\n").contains("Ready?")
        })
        .await;
        assert!(job.visible(24).join("\n").contains("Saved exactly once"));
```

with:

```rust
            Text::from(job.visible(24)).to_string().contains("Ready?")
        })
        .await;
        assert!(
            Text::from(job.visible(24))
                .to_string()
                .contains("Saved exactly once")
        );
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
            job.finished() || job.visible(24).join("\n").contains("Ready?")
```

with:

```rust
            job.finished() || Text::from(job.visible(24)).to_string().contains("Ready?")
```

In `src/commands/prepared/tests/lifecycle.rs`, replace:

```rust
            job.visible(24)
                .join("\n")
                .contains("Prerequisite saved once")
        );
        assert!(!job.visible(24).join("\n").contains("following draft"));
```

with:

```rust
            Text::from(job.visible(24))
                .to_string()
                .contains("Prerequisite saved once")
        );
        assert!(
            !Text::from(job.visible(24))
                .to_string()
                .contains("following draft")
        );
```

In `src/commands/prepared/tests/pump.rs`, replace:

```rust
    assert!(shown.iter().any(|line| line == "duration_seconds\t600"));
```

with:

```rust
    assert!(shown.iter().any(|line| line == "duration_seconds 600"));
```

In `src/commands/prepared/tests/setup.rs`, replace:

```rust
                output.extend(lines);
```

with:

```rust
                output.extend(lines.iter().map(ToString::to_string));
```

In `src/commands/prepared/tests/sleep.rs`, replace:

```rust
use huckleberry_api::firestore::value::fields_from_json;
```

with:

```rust
use huckleberry_api::firestore::value::fields_from_json;
use ratatui::text::Text;
```

In `src/commands/prepared/tests/sleep.rs`, replace:

```rust
            panic!("job did not settle: {}", job.visible(24).join("\n"));
```

with:

```rust
            panic!("job did not settle: {}", Text::from(job.visible(24)));
```

In `src/commands/prepared/tests/sleep.rs`, replace:

```rust
            job.visible(24).join("\n").contains("Ready?")
        })
        .await;
        let shown = job.visible(24).join("\n");
```

with:

```rust
            Text::from(job.visible(24)).to_string().contains("Ready?")
        })
        .await;
        let shown = Text::from(job.visible(24)).to_string();
```

In `src/commands/prepared/tests/support.rs`, replace:

```rust
                shown.extend(lines);
```

with:

```rust
                shown.extend(lines.iter().map(ToString::to_string));
```

In `src/commands/pump/tests.rs`, replace:

```rust
                shown.extend(lines);
```

with:

```rust
                shown.extend(lines.iter().map(ToString::to_string));
```

In `src/commands/pump/tests.rs`, replace:

```rust
        shown.iter().any(|line| line == "duration_seconds\t75"),
```

with:

```rust
        shown.iter().any(|line| line == "duration_seconds 75"),
```

In `src/commands/pump/tests.rs`, replace:

```rust
        shown
            .iter()
            .any(|line| line == &format!("start\t{started}")),
```

with:

```rust
        shown.iter().any(|line| line == &format!("start {started}")),
```

In `src/commands/pump/tests.rs`, replace:

```rust
        shown.iter().any(|line| line == "duration_seconds\t1200"),
```

with:

```rust
        shown.iter().any(|line| line == "duration_seconds 1200"),
```

In `src/render/summary/view_tests.rs`, replace:

```rust
                let line = crate::tui::draw::painted(line);
```

with:

```rust
                let line = crate::theme::painted_to_line(line);
```

In `src/render/summary/comparison/tests.rs`, replace:

```rust
                .flat_map(|line| crate::tui::draw::painted(line).spans)
```

with:

```rust
                .flat_map(|line| crate::theme::painted_to_line(line).spans)
```

In `src/render/summary/comparison/tests.rs`, replace:

```rust
            assert!(crate::tui::draw::painted(line).width() <= usize::from(size.0));
```

with:

```rust
            assert!(crate::theme::painted_to_line(line).width() <= usize::from(size.0));
```

In `src/render/summary/comparison/tests.rs`, replace:

```rust
                && crate::tui::draw::painted(line)
```

with:

```rust
                && crate::theme::painted_to_line(line)
```

In `src/render/summary/comparison/tests.rs`, replace:

```rust
        let row = crate::tui::draw::painted(row.expect("floating average value"));
```

with:

```rust
        let row = crate::theme::painted_to_line(row.expect("floating average value"));
```

In `tests/form_journeys.rs`, replace:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

with:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::text::Text;
```

In `tests/form_journeys.rs`, replace:

```rust
    let shown = job.visible(40).join("\n");
```

with:

```rust
    let shown = Text::from(job.visible(40)).to_string();
```

In `tests/form_journeys.rs`, replace:

```rust
    assert!(fresh.visible(40).join("\n").contains("When?"));
```

with:

```rust
    assert!(Text::from(fresh.visible(40)).to_string().contains("When?"));
```

In `tests/form_viewers.rs`, replace:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
```

with:

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::text::Text;
```

In `tests/form_viewers.rs`, replace:

```rust
                frames.push(lines.join("\n"));
```

with:

```rust
                frames.push(Text::from(lines).to_string());
```

- [ ] **Step 8: Run the tests**

Run: `cargo test --lib && cargo test --test form_journeys --test form_viewers`

Expected: PASS, 876 tests of the app's library and then the two files.

- [ ] **Step 9: Commit**

```sh
git add src tests
git commit -m "refactor: hand a host styled lines instead of painted text"
```

### Task 2: The summary as lines

**Files:**

- Change: `src/theme.rs`, `src/render/summary/chart.rs`,
  `src/render/summary/comparison.rs`, `src/render/summary/view.rs`,
  `src/summary.rs`, `src/tui/summary.rs`, `src/tui/draw/summary.rs`,
  `src/commands/views.rs`
- Test: `src/render/summary/view_tests.rs`,
  `src/render/summary/comparison/tests.rs`

- [ ] **Step 1: Write the failing tests**

The styles are read from the lines themselves, and the text through one
function in each file.

In `src/render/summary/view_tests.rs`, replace:

```rust
    view.lines(state, size, Theme::dark(false))
```

with:

```rust
    to_text(&view.lines(state, size, Theme::dark(false)))
}

fn to_text(lines: &[Line<'_>]) -> Vec<String> {
    lines.iter().map(ToString::to_string).collect()
```

In `src/render/summary/view_tests.rs`, delete:

```rust
                let line = crate::theme::painted_to_line(line);
```

In `src/render/summary/view_tests.rs`, replace:

```rust
    let lines = view.lines(&mut State::default(), (40, 14), Theme::dark(false));
```

with:

```rust
    let lines = draw(&view, &mut State::default(), (40, 14));
```

In `src/render/summary/view_tests.rs`, replace:

```rust
        let lines = view.lines(&mut state, (80, 14), Theme::dark(false));
```

with:

```rust
        let lines = draw(&view, &mut state, (80, 14));
```

In `src/render/summary/view_tests.rs`, replace:

```rust
    let lines = chart::lines(&rows, column, Units::Oz, (80, 9), Theme::dark(false)).join("\n");
```

with:

```rust
    let lines = to_text(&chart::lines(
        &rows,
        column,
        Units::Oz,
        (80, 9),
        Theme::dark(false),
    ))
    .join("\n");
```

In `src/render/summary/view_tests.rs`, replace:

```rust
    let lines = view.lines(&mut State::default(), (80, 9), Theme::dark(false));
```

with:

```rust
    let lines = draw(&view, &mut State::default(), (80, 9));
```

In `src/render/summary/view_tests.rs`, replace:

```rust
            let lines = view.lines(&mut State::default(), (120, height), Theme::dark(false));
```

with:

```rust
            let lines = draw(&view, &mut State::default(), (120, height));
```

In `src/render/summary/view_tests.rs`, replace:

```rust
        let _ = view.lines(&mut state, (100, 24), Theme::dark(false));
        press(&mut state, KeyCode::Right);
    }
    let before = view.lines(&mut state, (100, 24), Theme::dark(false));
    press(&mut state, KeyCode::Left);
    let after = view.lines(&mut state, (100, 24), Theme::dark(false));
```

with:

```rust
        let _ = draw(&view, &mut state, (100, 24));
        press(&mut state, KeyCode::Right);
    }
    let before = draw(&view, &mut state, (100, 24));
    press(&mut state, KeyCode::Left);
    let after = draw(&view, &mut state, (100, 24));
```

In `src/render/summary/view_tests.rs`, replace:

```rust
    let lines = chart::lines(&rows, &COLUMNS[1], Units::Ml, (100, 12), Theme::dark(false));
```

with:

```rust
    let lines = to_text(&chart::lines(
        &rows,
        &COLUMNS[1],
        Units::Ml,
        (100, 12),
        Theme::dark(false),
    ));
```

In `src/render/summary/view_tests.rs`, replace:

```rust
            let lines = view.lines(&mut state, size, Theme::dark(false));
```

with:

```rust
            let lines = draw(&view, &mut state, size);
```

In `src/render/summary/view_tests.rs`, replace:

```rust
    let lines = view.lines(&mut State::default(), (100, 24), Theme::dark(false));
```

with:

```rust
    let lines = draw(&view, &mut State::default(), (100, 24));
```

In `src/render/summary/view_tests.rs`, replace:

```rust
    let lines = view.lines(&mut State::default(), (80, 5), Theme::dark(false));
```

with:

```rust
    let lines = draw(&view, &mut State::default(), (80, 5));
```

In `src/render/summary/view_tests.rs`, replace:

```rust
    let _ = view.lines(&mut state, (100, 60), Theme::dark(false));
```

with:

```rust
    let _ = draw(&view, &mut state, (100, 60));
```

In `src/render/summary/view_tests.rs`, replace:

```rust
    let drawn = view
        .lines(&mut state, (100, 10), Theme::dark(false))
        .join("\n");
```

with:

```rust
    let drawn = draw(&view, &mut state, (100, 10)).join("\n");
```

In `src/render/summary/view_tests.rs`, replace:

```rust
        let lines = view.comparison_lines(day, column, (80, 24), Theme::dark(false));
```

with:

```rust
        let lines = to_text(&view.comparison_lines(day, column, (80, 24), Theme::dark(false)));
```

In `src/render/summary/comparison/tests.rs`, replace:

```rust
use crate::domain::cumulative::{DayCurve, Marker, Point};
```

with:

```rust
use crate::domain::cumulative::{DayCurve, Marker, Point};
use ratatui::text::Text;
```

In `src/render/summary/comparison/tests.rs`, replace:

```rust

fn rendered(comparison: &Comparison) -> Vec<String> {
```

with:

```rust

/// The comparison as text, for what does not ask about color.
fn lines(
    comparison: &Comparison,
    title: &str,
    scale: f64,
    start_hour: f64,
    size: (u16, u16),
    theme: Theme,
) -> Vec<String> {
    super::lines(comparison, title, scale, start_hour, size, theme)
        .iter()
        .map(ToString::to_string)
        .collect()
}

fn rendered(comparison: &Comparison) -> Vec<String> {
```

In `src/render/summary/comparison/tests.rs`, replace:

```rust
    data.selected = Some(day(13, 9.0));
    let output = lines(
```

with:

```rust
    data.selected = Some(day(13, 9.0));
    let output = super::lines(
```

In `src/render/summary/comparison/tests.rs`, replace:

```rust
    );
    let text = output.join("\n");
    assert!(text.contains("2026-10-13 (selected day)"));
```

with:

```rust
    );
    let text = Text::from(output.clone()).to_string();
    assert!(text.contains("2026-10-13 (selected day)"));
```

In `src/render/summary/comparison/tests.rs`, replace:

```rust
                .flat_map(|line| crate::theme::painted_to_line(line).spans)
```

with:

```rust
                .flat_map(|line| &line.spans)
```

In `src/render/summary/comparison/tests.rs`, replace:

```rust
    for size in [(80, 24), (28, 10), (12, 4), (1, 1), (0, 0)] {
        let output = lines(
```

with:

```rust
    for size in [(80, 24), (28, 10), (12, 4), (1, 1), (0, 0)] {
        let output = super::lines(
```

In `src/render/summary/comparison/tests.rs`, replace:

```rust
            assert!(crate::theme::painted_to_line(line).width() <= usize::from(size.0));
```

with:

```rust
            assert!(line.width() <= usize::from(size.0));
```

In `src/render/summary/comparison/tests.rs`, replace:

```rust
                    .is_some_and(|line| line.contains("Esc/Enter close"))
```

with:

```rust
                    .is_some_and(|line| line.to_string().contains("Esc/Enter close"))
```

In `src/render/summary/comparison/tests.rs`, replace:

```rust
    for width in [28, 80] {
        let output = lines(
```

with:

```rust
    for width in [28, 80] {
        let output = super::lines(
```

In `src/render/summary/comparison/tests.rs`, replace:

```rust
            line.contains('|')
                && crate::theme::painted_to_line(line)
```

with:

```rust
            line.to_string().contains('|')
                && line
```

In `src/render/summary/comparison/tests.rs`, replace:

```rust
        let row = crate::theme::painted_to_line(row.expect("floating average value"));
        let text: String = row.spans.iter().map(|span| span.content.as_ref()).collect();
```

with:

```rust
        let row = row.expect("floating average value");
        let text = row.to_string();
```

- [ ] **Step 2: Run them**

Run: `cargo test --lib render::summary`

Expected: FAIL. It does not compile: `mismatched types`, because the summary
still gives text.

- [ ] **Step 3: Make the two graphs of lines**

In `src/theme.rs`, replace:

```rust
use ratatui::text::Line;
```

with:

```rust
use ratatui::text::{Line, Span};
```

In `src/theme.rs`, replace:

```rust

    /// A line that a part of the toolkit drew, with each span in its own
```

with:

```rust

    /// A line of one role, for a screen.
    #[must_use]
    pub fn line(self, tone: Tone, text: impl Into<String>) -> Line<'static> {
        Line::from(Span::styled(text.into(), self.style(tone)))
    }

    /// A line that a part of the toolkit drew, with each span in its own
```

In `src/theme.rs`, replace:

```rust
#[must_use]
pub fn paint_styled(style: Style, text: &str) -> String {
```

with:

```rust
fn paint_styled(style: Style, text: &str) -> String {
```

In `src/render/summary/chart.rs`, replace:

```rust
use ratatui::layout::Size;
```

with:

```rust
use ratatui::{layout::Size, text::Line};
```

In `src/render/summary/chart.rs`, replace:

```rust
) -> Vec<String> {
```

with:

```rust
) -> Vec<Line<'static>> {
```

In `src/render/summary/chart.rs`, replace:

```rust
    let mut lines = vec![theme.heading(&column.title(units))];
    match chart.fit(room) {
        ChartFit::Fits => {
            let drawn = chart.to_lines(room, &theme.shared());
            lines.extend(drawn.iter().map(|line| theme.paint_line(line)));
        }
        ChartFit::NoData => lines.push(theme.muted("No recorded values for this column")),
        _ => lines.push(theme.muted("Enlarge the panel or show fewer days for spaced bars")),
```

with:

```rust
    let mut lines = vec![theme.line(Tone::Heading, column.title(units))];
    match chart.fit(room) {
        ChartFit::Fits => lines.extend(chart.to_lines(room, &theme.shared())),
        ChartFit::NoData => {
            lines.push(theme.line(Tone::Muted, "No recorded values for this column"));
        }
        _ => lines.push(theme.line(
            Tone::Muted,
            "Enlarge the panel or show fewer days for spaced bars",
        )),
```

In `src/render/summary/chart.rs`, replace:

```rust
        lines.push(theme.paint(Tone::Average, &legend));
    }
    lines.resize(usize::from(height), String::new());
```

with:

```rust
        lines.push(theme.line(Tone::Average, legend));
    }
    lines.resize(usize::from(height), Line::default());
```

In `src/render/summary/comparison.rs`, replace:

```rust
use ratatui::layout::Size;
```

with:

```rust
use ratatui::{layout::Size, text::Line};
```

In `src/render/summary/comparison.rs`, replace:

```rust
    theme: Theme,
) -> Vec<String> {
    let (width, height) = (usize::from(size.0), usize::from(size.1));
```

with:

```rust
    theme: Theme,
) -> Vec<Line<'static>> {
    let (width, height) = (usize::from(size.0), usize::from(size.1));
```

In `src/render/summary/comparison.rs`, replace:

```rust
    let mut output = paint_wrapped(title, Tone::Heading, width, theme);
```

with:

```rust
    let mut output = wrapped(title, Tone::Heading, width, theme);
```

In `src/render/summary/comparison.rs`, replace:

```rust
    output.resize(height.saturating_sub(1), String::new());
    output.push(paint_clipped("Esc/Enter close", Tone::Muted, width, theme));
```

with:

```rust
    output.resize(height.saturating_sub(1), Line::default());
    output.push(clipped("Esc/Enter close", Tone::Muted, width, theme));
```

In `src/render/summary/comparison.rs`, replace:

```rust
    theme: Theme,
) -> Vec<String> {
    let mut output = Vec::new();
```

with:

```rust
    theme: Theme,
) -> Vec<Line<'static>> {
    let mut output = Vec::new();
```

In `src/render/summary/comparison.rs`, replace:

```rust
        .flat_map(|(tone, text)| paint_wrapped(text, *tone, width, theme))
```

with:

```rust
        .flat_map(|(tone, text)| wrapped(text, *tone, width, theme))
```

In `src/render/summary/comparison.rs`, replace:

```rust
        .flat_map(|text| paint_wrapped(text, Tone::Muted, width, theme))
```

with:

```rust
        .flat_map(|text| wrapped(text, Tone::Muted, width, theme))
```

In `src/render/summary/comparison.rs`, replace:

```rust
        output.push(paint_clipped(
```

with:

```rust
        output.push(clipped(
```

In `src/render/summary/comparison.rs`, replace:

```rust
    theme: Theme,
) -> Vec<String> {
    let to_cells = |count: usize| u16::try_from(count).unwrap_or(u16::MAX);
```

with:

```rust
    theme: Theme,
) -> Vec<Line<'static>> {
    let to_cells = |count: usize| u16::try_from(count).unwrap_or(u16::MAX);
```

In `src/render/summary/comparison.rs`, replace:

```rust
        ChartFit::Fits => {
            let drawn = plot.to_lines(room, &theme.shared());
            return drawn.iter().map(|line| theme.paint_line(line)).collect();
        }
```

with:

```rust
        ChartFit::Fits => return plot.to_lines(room, &theme.shared()),
```

In `src/render/summary/comparison.rs`, replace:

```rust
    vec![paint_clipped(message, Tone::Muted, size.0, theme)]
```

with:

```rust
    vec![clipped(message, Tone::Muted, size.0, theme)]
```

In `src/render/summary/comparison.rs`, replace:

```rust
fn paint_clipped(text: &str, tone: Tone, width: usize, theme: Theme) -> String {
    theme.paint(tone, &truncate_to_width(text, width))
}

fn paint_wrapped(text: &str, tone: Tone, width: usize, theme: Theme) -> Vec<String> {
    crate::render::format::wrap(text, width, 0)
        .iter()
        .map(|line| theme.paint(tone, line))
```

with:

```rust
fn clipped(text: &str, tone: Tone, width: usize, theme: Theme) -> Line<'static> {
    theme.line(tone, truncate_to_width(text, width))
}

fn wrapped(text: &str, tone: Tone, width: usize, theme: Theme) -> Vec<Line<'static>> {
    crate::render::format::wrap(text, width, 0)
        .into_iter()
        .map(|line| theme.line(tone, line))
```

- [ ] **Step 4: Make the view of lines**

In `src/render/summary/view.rs`, replace:

```rust
    widgets::style::{cell_width, truncate_line, wrapped_height},
```

with:

```rust
    widgets::style::{cell_width, line_to_portable, truncate_line, wrapped_height},
```

In `src/render/summary/view.rs`, replace:

```rust
    theme::{Theme, painted_to_line, painted_to_lines},
```

with:

```rust
    theme::{Theme, Tone, painted_to_lines},
```

In `src/render/summary/view.rs`, replace:

```rust
    ) -> Vec<String> {
```

with:

```rust
    ) -> Vec<Line<'static>> {
```

In `src/render/summary/view.rs`, replace:

```rust
    pub fn lines(&self, state: &mut State, size: (u16, u16), theme: Theme) -> Vec<String> {
```

with:

```rust
    pub fn lines(&self, state: &mut State, size: (u16, u16), theme: Theme) -> Vec<Line<'static>> {
```

In `src/render/summary/view.rs`, replace:

```rust
    pub fn table_lines(&self, state: &mut State, size: (u16, u16), theme: Theme) -> Vec<String> {
```

with:

```rust
    pub fn table_lines(
        &self,
        state: &mut State,
        size: (u16, u16),
        theme: Theme,
    ) -> Vec<Line<'static>> {
```

In `src/render/summary/view.rs`, replace:

```rust
        let drawn = table
            .browse(&state.table)
            .to_lines(table_size, &theme.shared());
        lines.extend(drawn.iter().map(|line| theme.paint_line(line)));
        if split.num_chart_rows > 0 {
            lines.extend((0..split.num_gap_rows).map(|_| String::new()));
```

with:

```rust
        lines.extend(
            table
                .browse(&state.table)
                .to_lines(table_size, &theme.shared()),
        );
        if split.num_chart_rows > 0 {
            lines.extend((0..split.num_gap_rows).map(|_| Line::default()));
```

In `src/render/summary/view.rs`, replace:

```rust
        lines.into_iter().map(|line| clip(&line, width)).collect()
    }

    fn status(&self, state: &State, width: usize, theme: Theme) -> Vec<String> {
        let mut lines = vec![theme.muted(&build_hints(state, width))];
        if !self.is_hosted {
            lines.push(theme.muted(&crate::render::now::as_of(self.dataset, self.now)));
```

with:

```rust
        lines.iter().map(|line| clip(line, width)).collect()
    }

    fn status(&self, state: &State, width: usize, theme: Theme) -> Vec<Line<'static>> {
        let mut lines = vec![theme.line(Tone::Muted, build_hints(state, width))];
        if !self.is_hosted {
            let as_of = crate::render::now::as_of(self.dataset, self.now);
            lines.push(theme.line(Tone::Muted, as_of));
```

In `src/render/summary/view.rs`, replace:

```rust
    fn title(&self, column: usize, theme: Theme) -> String {
```

with:

```rust
    fn title(&self, column: usize, theme: Theme) -> Line<'static> {
```

In `src/render/summary/view.rs`, replace:

```rust
        theme.heading(&format!(
```

with:

```rust
        let title = format!(
```

In `src/render/summary/view.rs`, replace:

```rust
        ))
```

with:

```rust
        );
        theme.line(Tone::Heading, title)
```

In `src/render/summary/view.rs`, replace:

```rust
fn small_panel(size: (u16, u16)) -> Vec<String> {
    let mut lines = vec!["Enlarge the panel".to_owned(), "Esc/q back".to_owned()];
    lines.truncate(usize::from(size.1));
    lines.resize(usize::from(size.1), String::new());
    lines
        .into_iter()
        .map(|line| clip(&line, usize::from(size.0)))
```

with:

```rust
fn small_panel(size: (u16, u16)) -> Vec<Line<'static>> {
    let mut lines = vec![Line::from("Enlarge the panel"), Line::from("Esc/q back")];
    lines.resize(usize::from(size.1), Line::default());
    lines
        .iter()
        .map(|line| clip(line, usize::from(size.0)))
```

In `src/render/summary/view.rs`, replace:

```rust
fn clip(line: &str, width: usize) -> String {
    let painted = painted_to_line(line);
    truncate_line(&painted, width)
        .spans
        .iter()
        .map(paint_span)
        .collect()
}

fn paint_span(span: &ratatui::text::Span<'_>) -> String {
    crate::theme::paint_styled(span.style, &span.content)
}
```

with:

```rust
/// A line in the form every terminal gives the same width, cut to `width`.
fn clip(line: &Line<'static>, width: usize) -> Line<'static> {
    truncate_line(&line_to_portable(line), width)
}
```

- [ ] **Step 5: Draw them, and paint them where they are printed**

In `src/tui/summary.rs`, replace:

```rust
use avandar_tui_kit::widgets::style::truncate_to_width;
```

with:

```rust
use avandar_tui_kit::widgets::style::truncate_to_width;
use ratatui::text::Line;
```

In `src/tui/summary.rs`, replace:

```rust
    theme::Theme,
```

with:

```rust
    theme::{Theme, Tone},
```

In `src/tui/summary.rs`, replace:

```rust
        theme: Theme,
    ) -> Vec<String> {
        let Some(cell) = self.state.comparison else {
```

with:

```rust
        theme: Theme,
    ) -> Vec<Line<'static>> {
        let Some(cell) = self.state.comparison else {
```

In `src/tui/summary.rs`, replace:

```rust
    ) -> Vec<String> {
        if size.1 < 6 {
            return vec!["Enlarge the panel".to_owned()];
```

with:

```rust
    ) -> Vec<Line<'static>> {
        if size.1 < 6 {
            return vec![Line::from("Enlarge the panel")];
```

In `src/tui/summary.rs`, replace:

```rust
            *hints = theme.muted(&truncate_to_width(
                "←→ h/l a/d · ↑↓ j/k w/s cell · Enter graph",
                usize::from(size.0),
            ));
```

with:

```rust
            let keys = "←→ h/l a/d · ↑↓ j/k w/s cell · Enter graph";
            *hints = theme.line(Tone::Muted, truncate_to_width(keys, usize::from(size.0)));
```

In `src/tui/summary.rs`, replace:

```rust
        let (_, rest) = lines[0].split_once("column ").expect("a title");
```

with:

```rust
        let title = lines[0].to_string();
        let (_, rest) = title.split_once("column ").expect("a title");
```

In `src/tui/draw/summary.rs`, replace:

```rust
use ratatui::{Frame, layout::Rect, widgets::Paragraph};

use super::{App, Panel, panel_block};
use crate::theme::{Theme, painted_to_lines};
```

with:

```rust
use ratatui::{Frame, layout::Rect, text::Line, widgets::Paragraph};

use super::{App, Panel, panel_block};
use crate::theme::Theme;
```

In `src/tui/draw/summary.rs`, replace:

```rust
        || vec!["nothing read yet · press r".to_owned()],
```

with:

```rust
        || vec![Line::from("nothing read yet · press r")],
```

In `src/tui/draw/summary.rs`, replace:

```rust
    frame.render_widget(Paragraph::new(painted_to_lines(&lines)), inner);
```

with:

```rust
    frame.render_widget(Paragraph::new(lines), inner);
```

In `src/tui/draw/summary.rs`, replace:

```rust
pub fn draw_comparison(frame: &mut Frame, lines: &[String], theme: Theme) {
```

with:

```rust
pub fn draw_comparison(frame: &mut Frame, lines: Vec<Line<'static>>, theme: Theme) {
```

In `src/tui/draw/summary.rs`, replace:

```rust
    frame.render_widget(Paragraph::new(painted_to_lines(lines)), inner);
```

with:

```rust
    frame.render_widget(Paragraph::new(lines), inner);
```

In `src/tui/draw/summary.rs`, replace:

```rust
        draw_comparison(frame, &lines, app.theme);
```

with:

```rust
        draw_comparison(frame, lines, app.theme);
```

In `src/summary.rs`, replace:

```rust
    theme::{Theme, painted_to_lines},
```

with:

```rust
    theme::{Theme, Tone},
```

In `src/summary.rs`, replace:

```rust
            *hint = theme.muted(&truncate_to_width(
                "←→ h/l a/d · ↑↓ j/k w/s cell · Enter graph · Esc home",
                usize::from(size.0),
            ));
        }
        if let host::Input::Key(key) = host::frame(painted_to_lines(&lines))?
```

with:

```rust
            let keys = "←→ h/l a/d · ↑↓ j/k w/s cell · Enter graph · Esc home";
            *hint = theme.line(Tone::Muted, truncate_to_width(keys, usize::from(size.0)));
        }
        if let host::Input::Key(key) = host::frame(lines)?
```

In `src/summary.rs`, replace:

```rust
                frame.render_widget(Paragraph::new(painted_to_lines(&lines)), area);
```

with:

```rust
                frame.render_widget(Paragraph::new(lines), area);
```

In `src/summary.rs`, replace:

```rust
                    crate::tui::draw::summary::draw_comparison(frame, &lines, theme);
```

with:

```rust
                    crate::tui::draw::summary::draw_comparison(frame, lines, theme);
```

In `src/commands/views.rs`, replace:

```rust
        render::print(&view.comparison_lines(
            day,
            usize::from(column.unwrap_or(1).saturating_sub(1)),
            (100, 28),
            theme,
        ));
```

with:

```rust
        let column = usize::from(column.unwrap_or(1).saturating_sub(1));
        let lines = view.comparison_lines(day, column, (100, 28), theme);
        let painted: Vec<_> = lines.iter().map(|line| theme.paint_line(line)).collect();
        render::print(&painted);
```

- [ ] **Step 6: Run the tests**

Run: `cargo test --lib`

Expected: PASS, 876 tests of the app's library.

- [ ] **Step 7: Commit**

```sh
git add src
git commit -m "refactor: make the summary of lines instead of painted text"
```

### Task 3: The pager

**Files:**

- Create: `src/prompt/pager.rs`
- Change: `Cargo.toml`, `Cargo.lock`, `src/prompt/mod.rs`,
  `src/prompt/host.rs`, `src/interactive/mod.rs`, `src/listing/mod.rs`

- [ ] **Step 1: Turn on `document`**

Run:

```sh
perl -pi -e 's/features = \["charts", "tasks"/features = ["charts", "document", "tasks"/ if /^avandar-tui-kit = /' Cargo.toml
grep '^avandar-tui-kit = ' Cargo.toml | grep -F "${TOOLKIT_REV:?check the pin before Task 1}" || exit 1
cargo check
git diff --stat
```

Expected: `Cargo.toml` and `Cargo.lock` changed. `git diff Cargo.lock` adds
`avandar-tui-document` and `open`, with `is-docker` and `is-wsl` under it, and
moves no package that is not the toolkit's.

- [ ] **Step 2: Write the failing tests**

Create `src/prompt/pager.rs`:

```rust
//! A text to read inside the shell: the help of a command, or the details of
//! an entry.
//!
//! The text is a document of `avandar-tui-kit`, which wraps it to the panel,
//! scrolls it, and keeps the line at the top there when the panel changes its
//! width. The keys are this tool's one-handed ones and come first: Left goes
//! back here, as it does everywhere.

#[cfg(test)]
mod tests {
    use super::*;

    const THEME: Theme = Theme::dark(false);

    fn numbered(num_lines: usize) -> Pager {
        let lines: Vec<String> = (1..=num_lines)
            .map(|number| format!("line {number}"))
            .collect();
        Pager::new(&lines)
    }

    fn shown(pager: &mut Pager, size: (u16, u16)) -> Vec<String> {
        let lines = pager.lines(size, THEME);
        lines.iter().map(ToString::to_string).collect()
    }

    fn press(pager: &mut Pager, code: KeyCode) -> PagerAction {
        pager.apply(KeyEvent::new(code, KeyModifiers::NONE))
    }

    #[test]
    fn a_text_fills_the_panel_over_its_keys() {
        let mut pager = numbered(9);
        assert_eq!(
            shown(&mut pager, (40, 4)),
            ["line 1", "line 2", "line 3", HINT]
        );
        let mut short = Pager::new(&["one".to_owned(), String::new(), "two".to_owned()]);
        assert_eq!(shown(&mut short, (40, 9)), ["one", "", "two", HINT]);
    }

    #[test]
    fn every_scrolling_key_moves_and_stops_at_the_ends() {
        let mut pager = numbered(9);
        for (code, first) in [
            (KeyCode::Down, "line 2"),
            (KeyCode::Char('j'), "line 3"),
            (KeyCode::Char('S'), "line 4"),
            (KeyCode::Up, "line 3"),
            (KeyCode::Char('k'), "line 2"),
            (KeyCode::Char('W'), "line 1"),
            (KeyCode::Up, "line 1"),
            (KeyCode::PageDown, "line 4"),
            (KeyCode::End, "line 7"),
            (KeyCode::Down, "line 7"),
            (KeyCode::PageUp, "line 4"),
            (KeyCode::Home, "line 1"),
        ] {
            let _ = shown(&mut pager, (40, 4));
            assert_eq!(press(&mut pager, code), PagerAction::Stay, "{code:?}");
            assert_eq!(shown(&mut pager, (40, 4))[0], first, "{code:?}");
        }
        pager.apply(KeyEvent::new(KeyCode::Down, KeyModifiers::SHIFT));
        assert_eq!(shown(&mut pager, (40, 4))[0], "line 2");
    }

    #[test]
    fn every_key_that_goes_back_does_and_a_key_that_is_let_go_does_nothing() {
        for code in "hHaAqQ".chars().map(KeyCode::Char).chain([
            KeyCode::Left,
            KeyCode::Backspace,
            KeyCode::Enter,
        ]) {
            assert_eq!(press(&mut numbered(9), code), PagerAction::Back, "{code:?}");
            let released = KeyEvent::new_with_kind(code, KeyModifiers::NONE, KeyEventKind::Release);
            assert_eq!(numbered(9).apply(released), PagerAction::Stay, "{code:?}");
        }
        for code in [KeyCode::Right, KeyCode::Char('x'), KeyCode::Tab] {
            assert_eq!(press(&mut numbered(9), code), PagerAction::Stay, "{code:?}");
        }
    }

    #[test]
    fn another_width_wraps_again_and_keeps_the_line_at_the_top() {
        let words = "one two three four five six seven eight nine ten";
        let mut pager = Pager::new(&[words, "second", "third", "fourth"].map(str::to_owned));
        assert_eq!(shown(&mut pager, (60, 3)), [words, "second", HINT]);
        press(&mut pager, KeyCode::Down);
        assert_eq!(shown(&mut pager, (60, 3)), ["second", "third", HINT]);
        assert_eq!(shown(&mut pager, (14, 3))[..2], ["second", "third"]);
        press(&mut pager, KeyCode::Up);
        let expected = ["nine ten", "second", "↑/↓ scroll · …"];
        assert_eq!(shown(&mut pager, (14, 3)), expected);
    }

    #[test]
    fn the_keys_end_in_an_ellipsis_only_where_they_do_not_fit() {
        let width = u16::try_from(HINT.chars().count()).unwrap();
        for (width, keys) in [
            (width + 1, HINT),
            (width, HINT),
            (width - 1, "↑/↓ scroll · ← h/a back · Esc ho…"),
            (5, "↑/↓ …"),
        ] {
            assert_eq!(shown(&mut numbered(9), (width, 4))[3], keys, "{width}");
        }
    }

    #[test]
    fn a_line_break_inside_a_detail_stays_at_every_width() {
        let details = ["Notes: slept\nwoke up happy", "ID: 7"].map(str::to_owned);
        let mut pager = Pager::new(&details);
        let whole = ["Notes: slept", "woke up happy", "ID: 7", HINT];
        assert_eq!(shown(&mut pager, (40, 4)), whole);
        let wrapped = ["Notes:", "slept", "woke up", "happy", "ID: 7"];
        assert_eq!(shown(&mut pager, (9, 6))[..5], wrapped);
        assert_eq!(shown(&mut pager, (40, 4)), whole);
    }

    #[test]
    fn a_picture_in_the_details_is_drawn_in_its_plain_form() {
        let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
        let mut pager = Pager::new(&[format!("Notes: {family}")]);
        assert_eq!(shown(&mut pager, (40, 4))[0], "Notes: \u{1F468}");
    }
}
```

In `src/prompt/mod.rs`, replace:

```rust
pub mod host;
```

with:

```rust
pub mod host;
pub(crate) mod pager;
```

- [ ] **Step 3: Run them**

Run: `cargo test --lib prompt::pager`

Expected: FAIL. It does not compile: `cannot find type 'Pager' in this scope`
among the errors.

- [ ] **Step 4: Read a document**

In `src/prompt/pager.rs`, replace:

```rust
//! back here, as it does everywhere.
```

with:

```rust
//! back here, as it does everywhere.

use anyhow::Result;
use avandar_tui_kit::document::{Document, DocumentMotion, DocumentSettings, DocumentState};
use avandar_tui_kit::widgets::style::truncate_to_width;
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::{layout::Size, text::Line};

use super::host::{self, Input};
use crate::theme::{Theme, Tone};

/// The keys, on the row under the text.
const HINT: &str = "↑/↓ scroll · ← h/a back · Esc home";

/// Holds a text on the screen until somebody goes back.
pub fn page(lines: &[String], theme: Theme) -> Result<()> {
    let mut pager = Pager::new(lines);
    loop {
        if let Input::Key(key) = host::frame(pager.lines(host::size(), theme))?
            && pager.apply(key) == PagerAction::Back
        {
            return Ok(());
        }
    }
}

/// What a key did to the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PagerAction {
    /// The text is still there.
    Stay,
    /// Back to where it was opened from.
    Back,
}

/// A text and how far it has been read.
struct Pager {
    document: DocumentState,
}

impl Pager {
    fn new(lines: &[String]) -> Self {
        let mut settings = DocumentSettings::default();
        settings.has_cursor = false;
        Self {
            document: DocumentState::new(Document::from_text(lines.join("\n")), settings),
        }
    }

    /// The rows of the text that fit over the row of keys, and the keys.
    fn lines(&mut self, (width, height): (u16, u16), theme: Theme) -> Vec<Line<'static>> {
        let size = Size::new(width, height.saturating_sub(1).max(1));
        let shared = theme.shared();
        self.document.lay_out(size, &shared);
        let mut lines = self.document.to_lines(size, &shared);
        let hint = truncate_to_width(HINT, usize::from(width));
        lines.push(theme.line(Tone::Muted, hint));
        lines
    }

    fn apply(&mut self, key: KeyEvent) -> PagerAction {
        // Windows reports press and release; acting on both reads two rows.
        if key.kind == KeyEventKind::Release {
            return PagerAction::Stay;
        }
        let _ = match key.code {
            KeyCode::Left
            | KeyCode::Char('h' | 'H' | 'a' | 'A' | 'q' | 'Q')
            | KeyCode::Backspace
            | KeyCode::Enter => return PagerAction::Back,
            KeyCode::Char('k' | 'K' | 'w' | 'W') => self.document.apply(DocumentMotion::Up(1)),
            KeyCode::Char('j' | 'J' | 's' | 'S') => self.document.apply(DocumentMotion::Down(1)),
            // An arrow scrolls here whatever is held down with it.
            code => self
                .document
                .handle_key(&KeyEvent::new(code, KeyModifiers::NONE)),
        };
        PagerAction::Stay
    }
}
```

- [ ] **Step 5: Open the help and the details in it**

In `src/prompt/host.rs`, delete:

```rust
/// Holds a nested text view, returning to its retained parent on Back.
pub(crate) fn page(lines: &[String], theme: crate::theme::Theme) -> Result<()> {
    use crossterm::event::KeyCode;
    let mut top = 0_usize;
    loop {
        let (width, height) = size();
        let body: Vec<_> = lines
            .iter()
            .flat_map(|line| crate::render::format::wrap(line, usize::from(width), 0))
            .collect();
        let height = usize::from(height).saturating_sub(1).max(1);
        let limit = body.len().saturating_sub(height);
        top = top.min(limit);
        let mut shown = body
            .iter()
            .skip(top)
            .take(height)
            .cloned()
            .collect::<Vec<_>>();
        shown.push(theme.muted("↑/↓ scroll · ← h/a back · Esc home"));
        let Input::Key(key) = frame(crate::theme::painted_to_lines(&shown))? else {
            continue;
        };
        match key.code {
            KeyCode::Left
            | KeyCode::Char('h' | 'H' | 'a' | 'A' | 'q' | 'Q')
            | KeyCode::Backspace
            | KeyCode::Enter => return Ok(()),
            KeyCode::Up | KeyCode::Char('k' | 'K' | 'w' | 'W') => top = top.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j' | 'J' | 's' | 'S') => top = top.saturating_add(1),
            KeyCode::PageUp => top = top.saturating_sub(height),
            KeyCode::PageDown => top = top.saturating_add(height),
            KeyCode::Home => top = 0,
            KeyCode::End => top = limit,
            _ => {}
        }
    }
}

```

In `src/interactive/mod.rs`, replace:

```rust
                crate::prompt::host::page(
```

with:

```rust
                crate::prompt::pager::page(
```

In `src/listing/mod.rs`, replace:

```rust
                            crate::prompt::host::page(&lines, theme)?;
```

with:

```rust
                            crate::prompt::pager::page(&lines, theme)?;
```

- [ ] **Step 6: Run the tests**

Run: `cargo test --lib prompt:: && cargo test --test form_viewers`

Expected: PASS.

- [ ] **Step 7: Commit**

```sh
git add Cargo.toml Cargo.lock src
git commit -m "refactor: read help and details in the toolkit's document"
```

### Task 4: Finish

**Files:**

- Change: `docs/architecture.md`, `docs/tui.md`, `docs/nomenclature.md`,
  `docs/decisions.md`

- [ ] **Step 1: Docs**

In `docs/architecture.md`, replace:

```markdown
├── theme.rs         what every role looks like, in four palettes
├── theme/sgr.rs     a style as the escape codes of a printed line, and back
```

with:

```markdown
├── prompt/pager.rs  a text to read in the shell: help, and an entry's details
├── theme.rs         what every role looks like, in four palettes
├── theme/sgr.rs     a style as the escape codes of a printed line, and back
├── theme/painted.rs what prompts and lists paint, as lines for a host
```

In `docs/architecture.md`, replace:

```markdown
the shell, and a themed line keeps its colour through `tui::draw::painted`,
which reads the escape codes back into roles.
```

with:

```markdown
the shell.

What a host takes are styled ratatui lines, and nothing it draws holds an
escape code. The summary and the pager make such lines themselves. The
prompts, the listings and the receipts still paint text, because that is what
they print when nothing hosts them, and `theme/painted.rs` turns it into lines
where it is handed over. It is the only reader of escape codes here, so when
the last of them makes lines, it goes.
```

In `docs/architecture.md`, replace:

```markdown
installed. Everything that used to `println!` or `eprintln!` now goes through
them.

```

with:

```markdown
installed. Everything that used to `println!` or `eprintln!` now goes through
them.

The help of a command and the details of an entry open in `prompt/pager.rs`: a
document of `avandar-tui-kit` without a cursor. It wraps the text to the panel
again when the panel changes, and the line at the top stays there. The
one-handed keys are read first, so Left goes back.

```

In `docs/architecture.md`, replace:

```markdown
| `avandar-tui-kit` (`charts`, `tasks`, `term`, `tokio`, `widgets`) | Taking the terminal and giving it back, after a crash too, and waiting for a key or a whole paste. Running one read or check off the event loop, keeping the last good reading, and queuing what is typed ahead. Measuring, cutting and wrapping text in terminal cells. The palettes, and the look of the eleven roles every app has. Bars, sparklines, stripes, columns, line plots, the browsable table and receipt tables. Pinned to one commit. |
```

with:

```markdown
| `avandar-tui-kit` (`charts`, `document`, `tasks`, `term`, `tokio`, `widgets`) | Taking the terminal and giving it back, after a crash too, and waiting for a key or a whole paste. Running one read or check off the event loop, keeping the last good reading, and queuing what is typed ahead. Measuring, cutting and wrapping text in terminal cells. The palettes, and the look of the eleven roles every app has. Bars, sparklines, stripes, columns, line plots, the browsable table and receipt tables. The text of the pager. Pinned to one commit. |
```

In `docs/tui.md`, replace:

```markdown
instead. Those two functions are the only places this tool writes output, which
```

with:

```markdown
instead, as styled lines rather than text with escape codes. Those two functions are the only places this tool writes output, which
```

In `docs/nomenclature.md`, replace:

```markdown
| **a frame** (of a prompt) | One pass of a hosted loop: the lines to draw, and the key that answers them. Not to be confused with a ratatui frame. |
```

with:

```markdown
| **a frame** (of a prompt) | One pass of a hosted loop: the lines to draw, and the key that answers them. Not to be confused with a ratatui frame. |
| **the pager** | A text to read in the panel while a job runs: the help of a command, or the details of an entry. Left goes back to where it was opened from. `src/prompt/pager.rs`. |
```

In `docs/decisions.md`, replace:

```markdown
**Revisit when.** Two reads should run at the same time.
```

with:

```markdown
**Revisit when.** Two reads should run at the same time.

## A host is handed lines, not painted text

**Decision.** Everything the shell draws for a command travels as styled
ratatui lines: a question's frames, its animation, what is printed, notices,
the summary and the pager. What still paints text is turned into lines in one
place, `theme/painted.rs`. The pager is a document of `avandar-tui-kit`.

**Why.** Text with escape codes was read back into styles in three places, and
the summary painted its lines, read them back to cut them, and painted them
again. The parts of the toolkit give styled lines, so painting them only to
read them back was work that could go wrong and never helped.

**Consequences.** What `h` prints is the same byte for byte: the comparison is
painted where it is printed. The prompts and the listings paint until their own
parts come from the toolkit, and then the reader of escape codes goes. The
pager keeps the line at the top in view when the panel changes its width, and
its row of keys ends in an ellipsis where the panel is too narrow for it.

**Revisit when.** Nothing paints text for a host any more.
```

- [ ] **Step 2: Checks**

Run:

```sh
export RUSTUP_TOOLCHAIN=1.95.0
just check
cargo test --locked
python3 tests/support/piped_output.py "$BEFORE/huckleberry-cli" target/debug/huckleberry-cli
python3 tests/support/interactive_pty.py --scenario all
grep -rnE "draw::painted|painted_style|host::page|show_line" src docs tests
```

Expected: everything passes, with 1,487 tests in all. The comparison ends in
`158 outputs compared, 0 different`, the journeys in `PTY checks passed`, and
the last command prints nothing. Fix what they report, then run all of them
again. The journeys need `CARGO_TARGET_DIR` unset, and reach no account and no
network.

- [ ] **Step 3: Commit and push**

```sh
git add docs
git commit -m "docs: say what a host is handed and what reads a text"
git push -u origin HEAD
rm -r "$BEFORE"
```

The app has no checks that run on a branch, so step 2 is what counts. Landing
means that `feat/toolkit` holds these commits. The app's `main` does not move
and nothing is published.
