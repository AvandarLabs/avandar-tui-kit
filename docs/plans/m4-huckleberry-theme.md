# `m4-huckleberry-theme` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every role in huckleberry-cli has a look for a dark background, a
light one, an unknown one and no color. The eleven generic roles are the
toolkit's, and `NO_COLOR` reaches the full-screen views.

**Architecture:** `src/theme.rs` keeps its 22 roles and wraps the toolkit's
`Theme`. One function, `Theme::from_background`, makes every theme and puts the
app's own selected and warning looks back on a dark background. A painted line
and a full-screen view take the same style from it, and a full-screen view gets
the theme as a parameter instead of asking for a color.

**Tech Stack:** Rust edition 2024, ratatui 0.30, and `avandar-tui-kit` with
features `term` and `widgets`, from the commit already pinned.

**Repository:** `jpsyx/huckleberry-cli`, from the branch `feat/toolkit`. Every
path is relative to that repository.

**Specs:** [roadmap, M4](../specs/roadmap.md#m4-widgets-style),
[theme](../specs/avandar-tui-widgets.md#theme),
[an app's own look](../specs/avandar-tui-widgets.md#an-apps-own-look-kept-when-the-theme-is-rebuilt),
[the palettes](../specs/avandar-tui-widgets.md#the-palettes),
[the adoption](../specs/avandar-tui-widgets.md#huckleberry-cli) and
[`NO_COLOR`](../specs/avandar-tui-term.md#environment).

---

## Before you start

| Needs | Command | Expected |
| --- | --- | --- |
| `m4-huckleberry-width`, on `feat/toolkit` | `git fetch origin && git show origin/feat/toolkit:Cargo.toml \| grep avandar-tui-kit` | One line with a full commit and `features = ["term", "widgets"]` |
| The app passes at its base | `git switch -c feat/toolkit-theme origin/feat/toolkit && cargo test --locked` | 1,471 tests pass |
| The build from before the change | `cargo build && mkdir -p "$BEFORE" && cp target/debug/huckleberry-cli "$BEFORE/"`, after `export BEFORE="$(mktemp -d)"` | The copy is there, outside this repository |

### Assumptions about earlier slices

| Assumption | How to check | If it differs |
| --- | --- | --- |
| `widgets::style` has the items under [Consumes](#consumes), and the functions of `Theme` that this plan calls in a `const fn` are `const` | `cargo doc -p avandar-tui-widgets --open`, module `style` | Drop `const` from `Theme::dark`, `style`, `regular_style` and `with_own_look` where the compiler asks for it. A missing function is a toolkit change: stop and say so. |
| `Palette::Dark` gives the shared roles the bright colors this app has today | `cargo test --lib theme::` after task 1: `a_dark_terminal_shows_the_colors_it_always_did` | Report it. The dark look does not change in this slice. |
| `term::environment::is_color_disabled` reads an empty `NO_COLOR` as unset | The `environment` module of `avandar-tui-term` | Take what the crate does, and correct the sentence in `docs/rules/cli-ux.md`. |
| `tests/support/piped_output.py` exists | `ls tests/support` | It belongs to `m4-huckleberry-width`: finish that first. |

## Interfaces

### Consumes

```rust
// avandar_tui_kit::term::environment
pub fn is_color_disabled(no_color: Option<&OsStr>) -> bool;

// avandar_tui_kit::widgets::style
pub enum Role { Heading, Accent, Value, Selected, Muted, Faint, Success, Warning, Error, Info, Prompt }
pub enum Palette { Dark, Light, Unknown, NoColor }
impl Theme {
    pub const fn from_palette(palette: Palette) -> Self;
    pub fn from_background(background: Option<Color>, is_color_disabled: bool) -> Self;
    pub const fn palette(&self) -> Palette;
    pub fn style(&self, role: Role) -> Style;
    pub fn with_role(self, role: Role, style: Style) -> Self;
}
```

### Produces

```rust
// src/theme.rs, beside the 22 roles of `Tone` and the named helpers
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme { /* the toolkit's theme, and whether painted lines have escape codes */ }
impl Theme {
    /// The one place that decides how this tool looks. `m4-huckleberry-background`
    /// passes it the terminal's answer.
    pub fn from_background(background: Option<Color>, is_color_disabled: bool) -> Self;
    pub const fn dark(color: bool) -> Self;
    pub fn active() -> Self;                       // prompts, on standard error
    pub fn for_stream(is_terminal: bool) -> Self;  // printed lines
    pub fn for_screen() -> Self;                   // full-screen views
    pub const fn style(self, tone: Tone) -> Style;
    pub const fn regular_style(self, tone: Tone) -> Style;
    pub fn sgr(self, tone: Tone) -> String;
    pub fn paint(self, tone: Tone, text: &str) -> String;
}
pub fn paint_styled(style: Style, text: &str) -> String;
pub fn painted_style(body: &str) -> Style;

// src/tui/state.rs
pub struct App { pub theme: Theme, /* .. */ }
// src/tui/mod.rs
pub async fn run(cli: &Cli) -> Result<()>;
// src/dashboard/draw/
pub fn draw(frame: &mut Frame, state: &State, units: Units, at: f64, theme: Theme);
pub fn draw_in(frame: &mut Frame, area: Rect, state: &State, units: Units, at: f64, theme: Theme);
pub const fn cell_tone(cell: Cell) -> Tone;
```

Gone: `Tone::{sgr, from_sgr, ansi_index, background}`, `color_enabled`,
`tui::draw::{style, tone}` and `dashboard::draw::{tone, cell_colour}`.

## Files

| File | Create, change or delete | What it holds |
| --- | --- | --- |
| `src/theme.rs` | change | The roles, what each looks like in four palettes, and the one function that makes a theme |
| `src/theme/sgr.rs` | create | A style as the escape codes of a printed line, and back |
| `src/session.rs`, `src/render/summary/view.rs` | change | Printed lines ask the new theme |
| `src/tui/`, `src/dashboard/draw/`, `src/listing/mod.rs`, `src/summary.rs`, `src/commands/dash.rs`, `src/commands/mod.rs` | change | Full-screen views take the theme they draw with |
| `src/prompt/dial/draw.rs`, `src/render/log.rs`, `src/render/summary.rs`, `src/render/summary/chart.rs`, `src/render/summary/comparison/tests.rs`, `tests/public_api.rs`, `tests/mixed_diapers.rs`, `tests/volume_units.rs` | change | Tests that asked a role for its color ask the theme |
| `tests/support/interactive_pty.py` | change | The journeys check the cursor without color |
| `docs/rules/cli-ux.md`, `docs/architecture.md`, `docs/decisions.md`, `docs/tui.md`, `docs/dashboards.md`, `docs/cli.md` | change | The four palettes and `NO_COLOR` |

What this slice covers of [the inventory](../inventory/huckleberry-cli.md): the
semantic roles, their palette and the painted line's way back into spans. The
roles that are about a baby's day stay in the app.

## Rules for this slice

- **A dark terminal looks the same.** Only the names of the colors change:
  `Color::LightMagenta` and index 13 are the same color, and the terminal gets
  the same bytes for both.
- **The terminal is not asked for its background.** `ASSUMED_BACKGROUND` is
  black, so the light and unknown palettes are tested and not yet seen.
- **An empty `NO_COLOR` counts as none. Any other value turns color off**, `0`
  too.
- **A printed line under `NO_COLOR` stays plain**, as it is now, and a line in a
  pipe is plain whatever the variable says. Each of the two streams decides for
  itself. Only full-screen views and panels use bold, dim, reversed and
  underlined text without color, because there the row under the cursor has to
  show.
- Nothing about a baby is red, in any palette.
- The interactive journeys look for the build's parts in `target/debug/deps`,
  and newer versions of cargo keep those elsewhere. So run them with
  `RUSTUP_TOOLCHAIN=1.95.0` and with `CARGO_TARGET_DIR` unset. They reach no
  account and no network.

---

### Task 1: The theme has four palettes

`Tone` loses its escape codes and color indexes. Eleven roles ask the toolkit's
theme, and eleven have their values here:

| Role | Dark | Light | Unknown | No color |
| --- | --- | --- | --- | --- |
| `Today` | bright white, bold | bold, underlined | bold, underlined | bold, underlined |
| `Good`, `Pumping` | bright green | green | green | plain |
| `Attention` | bright yellow | yellow, underlined | yellow, underlined | plain |
| `Milestone` | bright yellow | yellow | yellow | plain |
| `Sleep` | bright blue | blue | blue | plain |
| `Feeding` | bright cyan | cyan | cyan | plain |
| `Diaper`, `Average` | bright magenta | magenta | magenta | plain |
| `SummaryBar` | a bright cyan cell | a cyan cell | a cyan cell | plain |
| `AverageOverBar` | bright magenta on that | magenta on that | magenta on that | plain |

The screens still draw in the dark palette after this task, through the two
functions they call today.

**Files:**

- Create: `src/theme/sgr.rs`
- Change: `tests/support/interactive_pty.py`, `src/theme.rs`,
  `src/session.rs`, `src/render/summary/view.rs`,
  `src/tui/draw/mod.rs`, `src/dashboard/draw/mod.rs`,
  `src/dashboard/draw/panels.rs`, and the tests in `src/prompt/dial/draw.rs`,
  `src/render/log.rs`, `src/render/summary.rs`, `src/render/summary/chart.rs`,
  `src/render/summary/comparison/tests.rs` and `tests/public_api.rs`

- [ ] **Step 1: Write the failing tests**

They hold every palette to the rules the dark one had, and compare a painted
line with a widget in each.

In `src/theme.rs`, replace:

```rust
    const EVERY_TONE: [Tone; 21] = [
        Tone::Heading,
        Tone::Accent,
        Tone::Value,
        Tone::Selected,
        Tone::Muted,
        Tone::Success,
        Tone::Warning,
        Tone::Error,
        Tone::Info,
        Tone::Prompt,
        Tone::Today,
        Tone::Good,
        Tone::Attention,
        Tone::SummaryBar,
        Tone::Average,
        Tone::AverageOverBar,
        Tone::Sleep,
        Tone::Feeding,
        Tone::Diaper,
        Tone::Pumping,
        Tone::Milestone,
    ];
```

with:

```rust
    const BLACK: Color = Color::Rgb(0, 0, 0);

    /// Dark, light, unknown, and no color.
    fn every_theme() -> [Theme; 4] {
        [
            Theme::from_background(Some(BLACK), false),
            Theme::from_background(Some(Color::Rgb(255, 255, 255)), false),
            Theme::from_background(None, false),
            Theme::from_background(None, true),
        ]
    }
```

In `src/theme.rs`, replace:

```rust
        for tone in EVERY_TONE {
            assert_eq!(theme.paint(tone, "hello"), "hello");
```

with:

```rust
        for tone in Tone::ALL {
            assert_eq!(theme.paint(tone, "hello"), "hello");
        }
    }

    #[test]
    fn a_stream_has_colors_only_on_a_terminal_and_without_a_no_color_that_says_something() {
        for (no_color, allows) in [
            (None, true),
            (Some(""), true),
            (Some("1"), false),
            (Some("0"), false),
        ] {
            let on_a_stream = |is_terminal| {
                let theme = Theme::from_stream(is_terminal, no_color.map(OsStr::new));
                theme.heading("hi") != "hi"
            };
            assert_eq!(on_a_stream(true), allows, "{no_color:?}");
            assert!(!on_a_stream(false), "{no_color:?}");
```

In `src/theme.rs`, replace:

```rust
    fn every_tone_is_legible_on_a_dark_background() {
        for tone in EVERY_TONE {
            let code = tone
                .sgr()
                .rsplit(';')
                .next()
                .expect("an SGR body is never empty");
```

with:

```rust
    fn a_dark_terminal_shows_the_colors_it_always_did() {
        let theme = Theme::from_background(Some(BLACK), false);
        assert_eq!(theme, Theme::dark(true));
        for (tone, body) in [
            (Tone::Heading, "1;95"),
            (Tone::Accent, "96"),
            (Tone::Value, "97"),
            (Tone::Selected, "1;97"),
            (Tone::Muted, "90"),
            (Tone::Faint, "2;90"),
            (Tone::Success, "92"),
            (Tone::Warning, "1;93"),
            (Tone::Error, "91"),
            (Tone::Info, "94"),
            (Tone::Prompt, "1;96"),
            (Tone::Today, "1;97"),
            (Tone::Good, "92"),
            (Tone::Attention, "93"),
            (Tone::SummaryBar, "106;96"),
            (Tone::Average, "95"),
            (Tone::AverageOverBar, "106;95"),
            (Tone::Sleep, "94"),
            (Tone::Feeding, "96"),
            (Tone::Diaper, "95"),
            (Tone::Pumping, "92"),
            (Tone::Milestone, "93"),
        ] {
            assert_eq!(theme.sgr(tone), body, "{tone:?}");
        }
    }

    #[test]
    fn a_painted_line_and_a_widget_look_the_same_in_every_palette() {
        for theme in every_theme() {
            for tone in Tone::ALL {
                let line = crate::tui::draw::painted(&theme.paint(tone, "hello"));
                assert_eq!(line.spans[0].style, theme.style(tone), "{tone:?}");
                assert_eq!(line.spans[0].content, "hello");
            }
        }
    }

    #[test]
    fn the_shared_looks_stay_where_the_background_is_not_dark() {
        let [dark, light, unknown, no_color] = every_theme();
        let bold_white = Style::new().fg(Color::White).add_modifier(Modifier::BOLD);
        assert_eq!(dark.style(Tone::Selected), bold_white);
        assert_eq!(
            light.style(Tone::Selected).fg,
            None,
            "a band keeps the text's color"
        );
        assert!(light.style(Tone::Selected).bg.is_some());
        for theme in [unknown, no_color] {
            let reversed = Style::new().add_modifier(Modifier::REVERSED);
            assert_eq!(theme.style(Tone::Selected), reversed);
        }
    }

    #[test]
    fn no_color_means_no_color_for_any_role() {
        let [.., no_color] = every_theme();
        for tone in Tone::ALL {
            let style = no_color.style(tone);
            assert_eq!((style.fg, style.bg), (None, None), "{tone:?}");
        }
    }

    #[test]
    fn every_tone_is_legible_on_a_dark_background() {
        for tone in Tone::ALL {
            let body = Theme::dark(true).sgr(tone);
            let code = body.rsplit(';').next().expect("a body is never empty");
```

In `src/theme.rs`, delete:

```rust
            assert!(
                (8..=15).contains(&tone.ansi_index()),
                "{tone:?} leaves the bright half"
            );
```

In `src/theme.rs`, replace:

```rust
    fn the_escape_sequence_and_the_palette_index_agree() {
        for tone in EVERY_TONE {
            let code: u8 = tone.sgr().rsplit(';').next().unwrap().parse().unwrap();
            assert_eq!(
                tone.ansi_index(),
                code - 82,
                "{tone:?} paints two different colors"
            );
```

with:

```rust
    fn a_bar_is_one_filled_surface_and_the_average_shows_on_it() {
        let [colored @ .., _] = every_theme();
        for theme in colored {
            let bar = theme.style(Tone::SummaryBar);
            let dot = theme.style(Tone::AverageOverBar);
            assert_eq!(bar.fg, bar.bg);
            assert_eq!(dot.bg, bar.bg, "the dot leaves no hole in the bar");
            assert_eq!(dot.fg, theme.style(Tone::Average).fg);
            assert_ne!(dot.fg, dot.bg);
```

In `src/theme.rs`, replace:

```rust
        for (position, tone) in EVERY_KIND.iter().enumerate() {
            for other in &EVERY_KIND[position + 1..] {
                assert_ne!(
                    tone.ansi_index(),
                    other.ansi_index(),
                    "{tone:?} and {other:?} are the same colour"
                );
```

with:

```rust
        let [colored @ .., _] = every_theme();
        for theme in colored {
            for (position, tone) in EVERY_KIND.iter().enumerate() {
                for other in &EVERY_KIND[position + 1..] {
                    assert_ne!(
                        theme.style(*tone).fg,
                        theme.style(*other).fg,
                        "{tone:?} and {other:?} are the same colour"
                    );
                }
```

In `src/theme.rs`, replace:

```rust
        // The row under the cursor is bold white; a kind that was also bold
        // would compete with it.
        for tone in EVERY_KIND {
            assert!(
                !tone.sgr().contains("1;"),
                "{tone:?} is bold, which belongs to the cursor"
            );
            assert_ne!(
                tone.ansi_index(),
                Tone::Today.ansi_index(),
                "{tone:?} is the colour the cursor uses"
            );
```

with:

```rust
        // The row under the cursor is bold; a kind that was also bold would
        // compete with it.
        for theme in every_theme() {
            for tone in EVERY_KIND {
                assert!(
                    theme.style(tone).add_modifier.is_empty(),
                    "{tone:?} is bold, which belongs to the cursor"
                );
                assert_ne!(
                    theme.style(tone),
                    theme.style(Tone::Today),
                    "{tone:?} is what the cursor uses"
                );
            }
```

In `src/theme.rs`, replace:

```rust
        assert_eq!(Tone::Today.ansi_index(), Tone::Value.ansi_index());
        assert!(
            Tone::Today.sgr().starts_with("1;"),
            "today should be bold on top of the same white: {}",
            Tone::Today.sgr()
        );
        assert!(!Tone::Value.sgr().starts_with("1;"));
```

with:

```rust
        for theme in every_theme() {
            let today = theme.style(Tone::Today);
            let around = theme.style(Tone::Value);
            assert_eq!(today.fg, around.fg);
            assert!(today.add_modifier.contains(around.add_modifier));
            assert_ne!(today, around);
        }
```

In `src/theme.rs`, replace:

```rust
    fn a_figure_outside_what_is_typical_is_yellow_and_never_red() {
        assert_eq!(Tone::Attention.ansi_index(), 11, "yellow");
        assert_ne!(
            Tone::Attention.ansi_index(),
            Tone::Error.ansi_index(),
            "a number about a baby is never painted as an error"
        );
```

with:

```rust
    fn nothing_this_tool_says_about_a_baby_is_red() {
        for theme in every_theme() {
            for tone in Tone::ALL.into_iter().filter(|tone| tone.shared().is_none()) {
                let style = theme.style(tone);
                assert!(
                    !matches!(style.fg, Some(Color::Red | Color::LightRed)),
                    "{tone:?}"
                );
            }
        }
        let [dark, light, ..] = every_theme();
        assert_eq!(dark.style(Tone::Attention).fg, Some(Color::LightYellow));
        assert_eq!(light.style(Tone::Attention).fg, Some(Color::Yellow));
```

In `src/theme.rs`, replace:

```rust
        assert_ne!(
            Tone::Attention.sgr(),
            Tone::Warning.sgr(),
            "a screen about a baby would be indistinguishable from a failure"
        );
```

with:

```rust
        for theme in every_theme() {
            assert_ne!(
                theme.style(Tone::Attention),
                theme.style(Tone::Warning),
                "a screen about a baby would be indistinguishable from a failure"
            );
        }
```

In `src/theme.rs`, replace:

```rust
        for tone in [Tone::Good, Tone::Attention] {
            assert!(
                !tone.sgr().starts_with('2'),
                "{tone:?} is faint: {}",
                tone.sgr()
            );
```

with:

```rust
        for theme in every_theme() {
            for tone in [Tone::Good, Tone::Attention] {
                let modifiers = theme.style(tone).add_modifier;
                assert!(!modifiers.contains(Modifier::DIM), "{tone:?} is faint");
            }
```

A new journey runs the program with one of its two streams on a terminal and the
other in a pipe, with `NO_COLOR` absent, empty, `1` and `0`. `--offline` with a
file that is not there keeps it away from the network.

In `tests/support/interactive_pty.py`, replace:

```python

def retained(driver):
```

with:

```python

def streams():
    """A stream has colors when it is a terminal, whatever the other one is, and any value of NO_COLOR takes them away."""
    subprocess.run(["cargo", "build", "-p", "huckleberry-cli"], cwd=ROOT, check=True, capture_output=True)
    with tempfile.TemporaryDirectory(prefix="h-streams-") as directory:
        root = pathlib.Path(directory)
        app = [str(ROOT / "target/debug/huckleberry-cli"), "--config", str(root / "config.toml"), "--offline", str(root / "missing.json")]
        for no_color, allows in ((None, True), ("", True), ("1", False), ("0", False)):
            for arguments, writes_to in ((["config", "show"], "stdout"), (["trends", "--metric", "milk"], "stderr")):
                for terminal in ("stdout", "stderr"):
                    written = run_on(app + arguments, terminal, no_color)[writes_to]
                    assert written, f"{arguments} wrote nothing to {writes_to}"
                    has_color = b"\x1b[" in written
                    assert has_color == (allows and terminal == writes_to), f"NO_COLOR={no_color!r}, the terminal is {terminal}: {written[:200]!r}"


def run_on(arguments, terminal, no_color):
    """Runs a command with one of its two streams on a terminal and the other in a pipe."""
    env = {**os.environ, "TERM": "xterm-256color"}
    env.pop("NO_COLOR", None)
    if no_color is not None:
        env["NO_COLOR"] = no_color
    master, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 24, 80, 0, 0))
    pipe = "stderr" if terminal == "stdout" else "stdout"
    process = subprocess.Popen(arguments, stdin=subprocess.DEVNULL, cwd=ROOT, env=env, **{terminal: slave, pipe: subprocess.PIPE})
    shown = b""
    while True:
        is_over = process.poll() is not None
        readable, _, _ = select.select([master], [], [], 0 if is_over else 0.05)
        if readable:
            shown += os.read(master, 65536)
        elif is_over:
            break
    piped = getattr(process, pipe).read()
    os.close(slave)
    os.close(master)
    return {terminal: shown, pipe: piped}


def retained(driver):
```

In `tests/support/interactive_pty.py`, replace:

```python
    parser.add_argument("--scenario", choices=["prompts", "session", "all"], default="all")
```

with:

```python
    parser.add_argument("--scenario", choices=["prompts", "session", "streams", "all"], default="all")
```

In `tests/support/interactive_pty.py`, replace:

```python
        session()
```

with:

```python
        session()
    if args.scenario in ("streams", "all"):
        streams()
```

- [ ] **Step 2: Run them**

Run:

```sh
cargo test --lib theme::
RUSTUP_TOOLCHAIN=1.95.0 python3 tests/support/interactive_pty.py --scenario streams
```

Expected: FAIL, both. The first does not compile: `no function or associated
item named 'from_background' found for struct 'theme::Theme'`. The second ends
in `AssertionError: NO_COLOR='', the terminal is stdout`, because an empty value
turns color off today.

- [ ] **Step 3: Turn a style into escape codes and back**

Create `src/theme/sgr.rs`:

```rust
//! Styles as the escape codes of a painted line, and back.
//!
//! Prompts and lists print painted lines, and the shell draws the same lines as
//! spans. Going through one style in both directions is what keeps the two
//! from looking different.

use ratatui::style::{Color, Modifier, Style};

/// The sixteen colors a terminal's own scheme decides, in the order of their
/// codes.
const NAMED: [Color; 16] = [
    Color::Black,
    Color::Red,
    Color::Green,
    Color::Yellow,
    Color::Blue,
    Color::Magenta,
    Color::Cyan,
    Color::Gray,
    Color::DarkGray,
    Color::LightRed,
    Color::LightGreen,
    Color::LightYellow,
    Color::LightBlue,
    Color::LightMagenta,
    Color::LightCyan,
    Color::White,
];

const MODIFIERS: [(Modifier, u8); 4] = [
    (Modifier::BOLD, 1),
    (Modifier::DIM, 2),
    (Modifier::UNDERLINED, 4),
    (Modifier::REVERSED, 7),
];

/// The body of the escape sequence for a style, such as `1;95`. Empty when the
/// style changes nothing.
pub(super) fn style_to_sgr(style: Style) -> String {
    let modifiers = MODIFIERS
        .into_iter()
        .filter(|(modifier, _)| style.add_modifier.contains(*modifier))
        .map(|(_, code)| code.to_string());
    let background = style.bg.and_then(|color| color_to_sgr(color, 10));
    let foreground = style.fg.and_then(|color| color_to_sgr(color, 0));
    let codes: Vec<String> = modifiers.chain(background).chain(foreground).collect();
    codes.join(";")
}

/// The codes of one color. A background's codes are ten more than a
/// foreground's.
fn color_to_sgr(color: Color, offset: usize) -> Option<String> {
    if let Some(index) = NAMED.iter().position(|named| *named == color) {
        let first = if index < 8 { 30 } else { 90 - 8 };
        return Some((first + index + offset).to_string());
    }
    match color {
        Color::Indexed(index) => Some(format!("{};5;{index}", 38 + offset)),
        Color::Rgb(red, green, blue) => Some(format!("{};2;{red};{green};{blue}", 38 + offset)),
        _ => None,
    }
}

/// The style that an escape sequence's body asks for. A code this tool never
/// writes changes nothing.
pub(super) fn sgr_to_style(body: &str) -> Style {
    let mut codes = body.split(';').filter_map(|code| code.parse::<u8>().ok());
    let mut style = Style::new();
    while let Some(code) = codes.next() {
        style = match code {
            0 => Style::new(),
            38 => read_color(&mut codes).map_or(style, |color| style.fg(color)),
            48 => read_color(&mut codes).map_or(style, |color| style.bg(color)),
            30..=37 => style.fg(NAMED[usize::from(code - 30)]),
            40..=47 => style.bg(NAMED[usize::from(code - 40)]),
            90..=97 => style.fg(NAMED[usize::from(code - 90) + 8]),
            100..=107 => style.bg(NAMED[usize::from(code - 100) + 8]),
            _ => MODIFIERS
                .into_iter()
                .find(|(_, known)| *known == code)
                .map_or(style, |(modifier, _)| style.add_modifier(modifier)),
        };
    }
    style
}

/// The color after a 38 or a 48.
fn read_color(codes: &mut impl Iterator<Item = u8>) -> Option<Color> {
    match codes.next()? {
        5 => codes.next().map(Color::Indexed),
        2 => Some(Color::Rgb(codes.next()?, codes.next()?, codes.next()?)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_style_and_its_codes_say_the_same() {
        for (style, body) in [
            (Style::new(), ""),
            (Style::new().fg(Color::LightCyan), "96"),
            (Style::new().fg(Color::Blue), "34"),
            (
                Style::new()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::UNDERLINED),
                "4;33",
            ),
            (Style::new().fg(Color::White).bg(Color::Blue), "44;97"),
            (Style::new().add_modifier(Modifier::REVERSED), "7"),
            (Style::new().bg(Color::Rgb(214, 220, 9)), "48;2;214;220;9"),
            (Style::new().fg(Color::Indexed(200)), "38;5;200"),
        ] {
            assert_eq!(style_to_sgr(style), body);
            assert_eq!(sgr_to_style(body), style, "{body}");
        }
    }

    #[test]
    fn a_reset_and_an_unknown_code_leave_no_style() {
        assert_eq!(sgr_to_style("0"), Style::new());
        assert_eq!(sgr_to_style("96;0"), Style::new());
        assert_eq!(sgr_to_style("53"), Style::new());
        assert_eq!(sgr_to_style("38;2;1"), Style::new());
    }
}
```

- [ ] **Step 4: Make the theme from the toolkit's**

In `src/theme.rs`, replace:

```rust
//! `theme.muted(...)`. Each [`Tone`] maps to one ANSI code, so the palette can
//! be changed in this file alone and nothing else in the codebase ever writes
//! an escape sequence.
//!
//! The palette assumes a dark terminal. Terminals do not reliably say whether
//! they are light or dark, so the safe assumption is the common one, and every
//! tone uses a bright variant that stays legible on a dark background. A light
//! palette later is a second code table plus a branch in [`Theme::active`].
//!
//! Prompt colours follow stderr; `Context::output_theme` gates stdout colours
//! independently. `NO_COLOR` disables both. Redirected streams stay plain.

use std::io::IsTerminal;
```

with:

```rust
//! `theme.muted(...)`. Eleven of the roles are the ones every terminal app
//! has, and `avandar-tui-kit` decides what they look like. The others are about a
//! baby's day, and this file decides those: no other file names a color or
//! writes an escape sequence.
//!
//! There are four palettes: for a dark background, for a light one, for one
//! that is not known, and for no color at all. This tool still assumes a dark
//! background.
//!
//! A full-screen view draws with [`Theme::style`], and a line that is printed
//! is painted with [`Theme::paint`]. Prompt colours follow stderr;
//! `Context::output_theme` gates stdout colours independently. A stream that is
//! not a terminal, or that has `NO_COLOR` set, stays plain.

use std::ffi::OsStr;
use std::io::IsTerminal;

use avandar_tui_kit::term::environment;
use avandar_tui_kit::widgets::style;
use ratatui::style::{Color, Modifier, Style};

use style::{Palette, Role};

mod sgr;
```

In `src/theme.rs`, replace:

```rust
    /// A Summary bar cell, filled with cyan foreground and background.
```

with:

```rust
    /// A Summary bar cell, filled with one foreground and background.
```

In `src/theme.rs`, replace:

```rust
    /// Every role, so something reading a painted line back can find which
    /// one painted it.
```

with:

```rust
    /// Every role.
```

In `src/theme.rs`, replace:

```rust
    /// The role an SGR body came from, if one did.
    #[must_use]
    pub fn from_sgr(sgr: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tone| tone.sgr() == sgr)
    }

    /// The ANSI SGR body for this tone (for example `"96"`, bright cyan).
    #[must_use]
    pub const fn sgr(self) -> &'static str {
        match self {
            Self::Heading => "1;95",
            Self::Value => "97",
            Self::Muted => "90",
            Self::Faint => "2;90",
            Self::Error => "91",
            Self::Prompt => "1;96",
            // Bold on top of the bright white the other rows already use, so
            // today reads as brighter rather than as a different kind of
            // thing.
            Self::Today | Self::Selected => "1;97",
            // One hue per tracker, so a stream of forty entries can be read by
            // shape before it is read by word. A kind shares its colour with a
            // role it never appears beside: `Pumping` is the green of
            // `Success` and means nothing of the sort, because in a list of
            // kinds a colour is a category and not a verdict, and every row
            // says its kind in words as well.
            //
            // `Good` is here too, and is no longer faint: it is the block
            // somebody reads to find out whether anything is off, and faint
            // made it the hardest thing on the screen to read, which is the
            // opposite of what it is for. It is secondary by where it sits,
            // not by being hard to see.
            Self::Good | Self::Success | Self::Pumping => "92",
            // Bold, so it stays apart from `Attention`, which is the same
            // yellow and is not. The tool having a problem is a louder thing
            // than a figure sitting outside what is usual, and now that the
            // foot of a table is no longer faint, bold is what keeps the two
            // from being the same bytes.
            Self::Warning => "1;93",
            // `Attention` shares this yellow with `Milestone`, which it never
            // appears beside: in a list of kinds a colour is a category, and
            // here it is a reading.
            Self::Attention | Self::Milestone => "93",
            Self::Info | Self::Sleep => "94",
            Self::Diaper | Self::Average => "95",
            Self::AverageOverBar => "106;95",
            Self::SummaryBar => "106;96",
            Self::Accent | Self::Feeding => "96",
```

with:

```rust
    /// The role as the toolkit knows it, for the eleven that every app has.
    const fn shared(self) -> Option<Role> {
        Some(match self {
            Self::Heading => Role::Heading,
            Self::Accent => Role::Accent,
            Self::Value => Role::Value,
            Self::Selected => Role::Selected,
            Self::Muted => Role::Muted,
            Self::Faint => Role::Faint,
            Self::Success => Role::Success,
            Self::Warning => Role::Warning,
            Self::Error => Role::Error,
            Self::Info => Role::Info,
            Self::Prompt => Role::Prompt,
            _ => return None,
        })
    }

    /// How one of this tool's own roles looks, in the bright half of the
    /// terminal's colors on a dark background and in the darker half on any
    /// other.
    ///
    /// One hue per tracker, so a stream of forty entries can be read by shape
    /// before it is read by word. A kind shares its colour with a role it never
    /// appears beside: `Pumping` is the green of `Success` and means nothing of
    /// the sort, because in a list of kinds a colour is a category and not a
    /// verdict, and every row says its kind in words as well.
    const fn own_style(self, palette: Palette) -> Style {
        let is_dark = matches!(palette, Palette::Dark);
        let hue = match self {
            Self::Today if is_dark => Color::White,
            Self::Good | Self::Pumping if is_dark => Color::LightGreen,
            Self::Good | Self::Pumping => Color::Green,
            Self::Attention | Self::Milestone if is_dark => Color::LightYellow,
            Self::Attention | Self::Milestone => Color::Yellow,
            Self::Sleep if is_dark => Color::LightBlue,
            Self::Sleep => Color::Blue,
            Self::Feeding if is_dark => Color::LightCyan,
            Self::Feeding => Color::Cyan,
            Self::Diaper | Self::Average if is_dark => Color::LightMagenta,
            Self::Diaper | Self::Average => Color::Magenta,
            Self::SummaryBar | Self::AverageOverBar => return self.bar_style(palette),
            _ => Color::Reset,
        };
        let style = match palette {
            Palette::NoColor => Style::new(),
            _ if matches!(hue, Color::Reset) => Style::new(),
            _ => Style::new().fg(hue),
        };
        match (self, palette) {
            // More of what the rows around it are, rather than a different
            // colour, so today does not read as a different kind of thing.
            // Those rows are bright white on a dark background, and bold on
            // any other, where a line under today is what is left to add.
            (Self::Today, Palette::Dark) => style.add_modifier(Modifier::BOLD),
            (Self::Today, _) => style.add_modifier(Modifier::BOLD.union(Modifier::UNDERLINED)),
            // On a dark background the tool's own warnings are bold, and
            // elsewhere they are this same yellow. A line under the figure
            // keeps "outside the usual" from reading as "the tool failed".
            (Self::Attention, Palette::Light | Palette::Unknown) => {
                style.add_modifier(Modifier::UNDERLINED)
            }
            _ => style,
```

In `src/theme.rs`, replace:

```rust
    /// The background role, when a glyph must preserve a colored surface.
    #[must_use]
    pub const fn background(self) -> Option<Self> {
        match self {
            Self::AverageOverBar | Self::SummaryBar => Some(Self::Accent),
            _ => None,
```

with:

```rust
    /// A bar is a filled cell, and the average's dot is drawn on top of it in
    /// its own color, without breaking it. With no color a bar is its block
    /// glyph, and the average is a dotted row with its number beside it.
    const fn bar_style(self, palette: Palette) -> Style {
        let (bar, dot) = match palette {
            Palette::NoColor => return Style::new(),
            Palette::Dark => (Color::LightCyan, Color::LightMagenta),
            Palette::Light | Palette::Unknown => (Color::Cyan, Color::Magenta),
        };
        let is_dot = matches!(self, Self::AverageOverBar);
        Style::new().bg(bar).fg(if is_dot { dot } else { bar })
    }
}

/// How every role looks on one stream or screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    shared: style::Theme,
    /// Whether a painted line carries escape codes. It does not in a pipe.
    has_escapes: bool,
}

impl Theme {
    /// The theme for a background, which is the only place that decides how
    /// this tool looks. `None` is a terminal that did not say.
    #[must_use]
    pub fn from_background(background: Option<Color>, is_color_disabled: bool) -> Self {
        Self {
            shared: with_own_look(style::Theme::from_background(background, is_color_disabled)),
            has_escapes: true,
```

In `src/theme.rs`, replace:

```rust
    /// The 4-bit palette index for this tone, for callers that need a color
    /// value rather than an escape sequence (a renderer that paints with color
    /// values takes these). Always in the bright half, `8..=15`.
    #[must_use]
    pub const fn ansi_index(self) -> u8 {
        match self {
            // The same grey as Muted: the palette has one, and the second
            // step of quiet is carried by the dim attribute in `sgr`, which a
            // colour index cannot express.
            Self::Muted | Self::Faint => 8,
            Self::Error => 9,
            // Green means the same thing to a renderer that paints with
            // colour values; the two roles differ in what they are *for*, and
            // in whether they are drawn faint.
            Self::Success | Self::Good | Self::Pumping => 10,
            Self::Warning | Self::Attention | Self::Milestone => 11,
            Self::Info | Self::Sleep => 12,
            Self::Heading | Self::Diaper | Self::Average | Self::AverageOverBar => 13,
            Self::Accent | Self::Prompt | Self::Feeding | Self::SummaryBar => 14,
            Self::Value | Self::Today | Self::Selected => 15,
        }
    }
}

/// The palette in use, plus whether color is emitted at all.
#[derive(Debug, Clone, Copy)]
pub struct Theme {
    color: bool,
}

impl Theme {
    /// The dark-terminal theme. `color` gates emission, so the same theme
    /// yields plain text when the output is piped or `NO_COLOR` is set.
    #[must_use]
    pub const fn dark(color: bool) -> Self {
        Self { color }
    }

    /// The active theme, with color auto-detected.
    #[must_use]
    pub fn active() -> Self {
        Self::dark(color_enabled())
```

with:

```rust
    /// The dark-terminal theme, or with `color` off the one whose painted
    /// lines are plain text.
    #[must_use]
    pub const fn dark(color: bool) -> Self {
        let palette = if color {
            Palette::Dark
        } else {
            Palette::NoColor
        };
        Self {
            shared: with_own_look(style::Theme::from_palette(palette)),
            has_escapes: color,
        }
    }

    /// The theme for prompts and narration, which go to stderr.
    #[must_use]
    pub fn active() -> Self {
        Self::for_stream(std::io::stderr().is_terminal())
    }

    /// The theme for lines printed on a stream: plain unless it is a terminal
    /// and `NO_COLOR` is unset or empty.
    #[must_use]
    pub fn for_stream(is_terminal: bool) -> Self {
        Self::from_stream(is_terminal, std::env::var_os("NO_COLOR").as_deref())
    }

    /// The same, with what `NO_COLOR` holds if it is there.
    fn from_stream(is_terminal: bool, no_color: Option<&OsStr>) -> Self {
        Self::dark(is_terminal && !environment::is_color_disabled(no_color))
    }

    /// How a role looks.
    #[must_use]
    pub const fn style(self, tone: Tone) -> Style {
        match tone.shared() {
            Some(role) => self.shared.style(role),
            None => tone.own_style(self.shared.palette()),
        }
    }

    /// The same without bold, for a title in a border and for text that is
    /// drawn quieter than its role is in a line. With no color the bold is all
    /// that sets such text apart, so it stays.
    #[must_use]
    pub const fn regular_style(self, tone: Tone) -> Style {
        let mut style = self.style(tone);
        if matches!(self.shared.palette(), Palette::NoColor) {
            return style;
        }
        style.add_modifier = style.add_modifier.difference(Modifier::BOLD);
        style
    }

    /// The body of the escape sequence for a role (for example `96`, bright
    /// cyan).
    #[must_use]
    pub fn sgr(self, tone: Tone) -> String {
        sgr::style_to_sgr(self.style(tone))
```

In `src/theme.rs`, replace:

```rust
        if self.color {
            format!("\x1b[{}m{text}\x1b[0m", tone.sgr())
```

with:

```rust
        if self.has_escapes {
            paint_styled(self.style(tone), text)
```

In `src/theme.rs`, replace:

```rust
/// Whether stderr can emit colour and `NO_COLOR` is unset.
///
/// Stdout uses its own terminal check in `Context::output_theme`.
#[must_use]
pub fn color_enabled() -> bool {
    std::io::stderr().is_terminal() && std::env::var_os("NO_COLOR").is_none()
```

with:

```rust
/// What this tool keeps for itself where the background is dark: a selected
/// row that is bold and bright white, and warnings that are bold and bright
/// yellow.
const fn with_own_look(theme: style::Theme) -> style::Theme {
    if !matches!(theme.palette(), Palette::Dark) {
        return theme;
    }
    let bold = Style::new().add_modifier(Modifier::BOLD);
    theme
        .with_role(Role::Selected, bold.fg(Color::White))
        .with_role(Role::Warning, bold.fg(Color::LightYellow))
}

/// `text` as a painted line has it, in a style.
#[must_use]
pub fn paint_styled(style: Style, text: &str) -> String {
    let body = sgr::style_to_sgr(style);
    if body.is_empty() {
        return text.to_owned();
    }
    format!("\x1b[{body}m{text}\x1b[0m")
}

/// The style that the body of an escape sequence in a painted line asks for.
#[must_use]
pub fn painted_style(body: &str) -> Style {
    sgr::sgr_to_style(body)
}

/// Whether `NO_COLOR` is set to anything.
fn is_color_disabled() -> bool {
    environment::is_color_disabled(std::env::var_os("NO_COLOR").as_deref())
```

- [ ] **Step 5: Printed lines and spans**

`Context::output_theme` follows the same rule as standard error. A span of the
summary is painted in its own style, so no role has to be found for it.

In `src/session.rs`, replace:

```rust
        Theme::dark(self.human_output() && std::env::var_os("NO_COLOR").is_none())
```

with:

```rust
        Theme::for_stream(self.human_output())
```

In `src/render/summary/view.rs`, replace:

```rust
    let role = Tone::ALL
        .into_iter()
        .find(|tone| crate::tui::draw::style(*tone) == span.style);
    role.map_or_else(
        || span.content.to_string(),
        |role| Theme::dark(true).paint(role, &span.content),
    )
```

with:

```rust
    crate::theme::paint_styled(span.style, &span.content)
```

In `src/tui/draw/mod.rs`, replace:

```rust
use crate::theme::Tone;
```

with:

```rust
use crate::theme::{Theme, Tone, painted_style};
```

In `src/tui/draw/mod.rs`, replace:

```rust
/// Bold and faint come from the palette in [`crate::theme`] rather than from a
/// second opinion here, so a role that is bold on stdout is bold on the screen
/// and there is still exactly one file that decides what a role looks like.
#[must_use]
pub fn style(role: Tone) -> Style {
    let mut style = Style::default().fg(tone(role));
    if let Some(background) = role.background() {
        style = style.bg(tone(background));
    }
    if role.sgr().starts_with("1;") {
        return style.add_modifier(Modifier::BOLD);
    }
    if role.sgr().starts_with("2;") {
        return style.add_modifier(Modifier::DIM);
    }
    style
```

with:

```rust
/// It is the look the same role has on stdout, so there is still exactly one
/// file that decides what a role looks like.
#[must_use]
pub const fn style(role: Tone) -> Style {
    Theme::dark(true).style(role)
```

In `src/tui/draw/mod.rs`, replace:

```rust
    let mut role: Option<Tone> = None;
    while let Some(escape) = rest.find('\u{1b}') {
        if escape > 0 {
            push(&mut spans, &rest[..escape], role);
```

with:

```rust
    let mut style = Style::new();
    while let Some(escape) = rest.find('\u{1b}') {
        if escape > 0 {
            push(&mut spans, &rest[..escape], style);
```

In `src/tui/draw/mod.rs`, replace:

```rust
        role = Tone::from_sgr(&rest[escape + 2..escape + end]);
        rest = &rest[escape + end + 1..];
    }
    push(&mut spans, rest, role);
```

with:

```rust
        style = painted_style(&rest[escape + 2..escape + end]);
        rest = &rest[escape + end + 1..];
    }
    push(&mut spans, rest, style);
```

In `src/tui/draw/mod.rs`, replace:

```rust
fn push(spans: &mut Vec<Span<'static>>, text: &str, role: Option<Tone>) {
    if text.is_empty() {
        return;
    }
    spans.push(role.map_or_else(
        || Span::raw(text.to_owned()),
        |role| Span::styled(text.to_owned(), style(role)),
    ));
```

with:

```rust
fn push(spans: &mut Vec<Span<'static>>, text: &str, style: Style) {
    if !text.is_empty() {
        spans.push(Span::styled(text.to_owned(), style));
    }
```

In `src/dashboard/draw/mod.rs`, replace:

```rust
use crate::theme::Tone;
```

with:

```rust
use crate::theme::{Theme, Tone};
```

In `src/dashboard/draw/mod.rs`, replace:

```rust
/// Indexed rather than RGB, so the dashboard inherits whatever palette the
```

with:

```rust
/// Named rather than RGB, so the dashboard inherits whatever palette the
```

In `src/dashboard/draw/mod.rs`, replace:

```rust
    Color::Indexed(role.ansi_index())
```

with:

```rust
    match Theme::dark(true).style(role).fg {
        Some(color) => color,
        None => Color::Reset,
    }
```

- [ ] **Step 6: Tests ask the theme and not the role**

The test that went from `panels.rs` had the palette as its subject. Its rule is
now `a_dark_terminal_shows_the_colors_it_always_did`.

In `src/dashboard/draw/panels.rs`, delete:

```rust
    fn every_role_paints_in_the_bright_half_of_the_palette() {
        for role in [
            Tone::Heading,
            Tone::Accent,
            Tone::Value,
            Tone::Muted,
            Tone::Success,
            Tone::Warning,
            Tone::Error,
            Tone::Info,
            Tone::Prompt,
        ] {
            let Color::Indexed(index) = tone(role) else {
                panic!("{role:?} should be an indexed colour");
            };
            assert!((8..=15).contains(&index), "{role:?} is {index}");
        }
    }

    #[test]
```

In `src/prompt/dial/draw.rs`, replace:

```rust

    fn plain(dial: &Dial) -> Vec<String> {
```

with:

```rust

    fn sgr(tone: Tone) -> String {
        Theme::dark(true).sgr(tone)
    }

    fn plain(dial: &Dial) -> Vec<String> {
```

In `src/prompt/dial/draw.rs`, replace:

```rust
        assert_eq!(painting(&lit(0)), Tone::Accent.sgr(), "on its own row");
        assert_eq!(painting(&lit(1)), Tone::Muted.sgr(), "one row away");
        assert_eq!(painting(&lit(2)), Tone::Faint.sgr(), "two rows away");
```

with:

```rust
        assert_eq!(painting(&lit(0)), sgr(Tone::Accent), "on its own row");
        assert_eq!(painting(&lit(1)), sgr(Tone::Muted), "one row away");
        assert_eq!(painting(&lit(2)), sgr(Tone::Faint), "two rows away");
```

In `src/prompt/dial/draw.rs`, replace:

```rust
        assert!(rows[0].contains(Tone::Faint.sgr()), "{:?}", rows[0]);
        assert!(rows[1].contains(Tone::Muted.sgr()), "{:?}", rows[1]);
        assert!(rows[2].contains(Tone::Selected.sgr()), "{:?}", rows[2]);
        assert!(rows[4].contains(Tone::Faint.sgr()), "{:?}", rows[4]);
```

with:

```rust
        assert!(rows[0].contains(&sgr(Tone::Faint)), "{:?}", rows[0]);
        assert!(rows[1].contains(&sgr(Tone::Muted)), "{:?}", rows[1]);
        assert!(rows[2].contains(&sgr(Tone::Selected)), "{:?}", rows[2]);
        assert!(rows[4].contains(&sgr(Tone::Faint)), "{:?}", rows[4]);
```

In `src/prompt/dial/draw.rs`, replace:

```rust
            centre.matches(Tone::Selected.sgr()).count(),
```

with:

```rust
            centre.matches(&sgr(Tone::Selected)).count(),
```

In `src/render/log.rs`, replace:

```rust
                line.contains(tone_for(entry.kind).sgr()),
```

with:

```rust
                line.contains(&Theme::dark(true).sgr(tone_for(entry.kind))),
```

In `src/render/summary.rs`, replace:

```rust
        format!("\u{1b}[{}m", tone.sgr())
```

with:

```rust
        format!("\u{1b}[{}m", Theme::dark(true).sgr(tone))
```

In `src/render/summary.rs`, replace:

```rust
            crate::theme::Tone::Error.sgr(),
            crate::theme::Tone::Warning.sgr(),
```

with:

```rust
            Theme::dark(true).sgr(Tone::Error),
            Theme::dark(true).sgr(Tone::Warning),
```

In `src/render/summary/chart.rs`, replace:

```rust
        assert_eq!(
            cells[8].1.bg,
            Some(crate::tui::draw::tone(Tone::SummaryBar))
        );
```

with:

```rust
        assert_eq!(cells[8].1.bg, Theme::dark(true).style(Tone::SummaryBar).bg);
```

In `src/render/summary/comparison/tests.rs`, replace:

```rust
        let style = crate::tui::draw::style(tone);
```

with:

```rust
        let style = Theme::dark(true).style(tone);
```

In `src/render/summary/comparison/tests.rs`, replace:

```rust
        let average_style = crate::tui::draw::style(Tone::Average);
```

with:

```rust
        let average_style = Theme::dark(true).style(Tone::Average);
```

In `tests/public_api.rs`, replace:

```rust
            !painted.contains(&format!("\u{1b}[{}m", alarming.sgr())),
```

with:

```rust
            !painted.contains(&format!("\u{1b}[{}m", Theme::dark(true).sgr(alarming))),
```

- [ ] **Step 7: Run them again**

Run:

```sh
cargo test --lib theme::
cargo test
RUSTUP_TOOLCHAIN=1.95.0 python3 tests/support/interactive_pty.py --scenario streams
```

Expected: PASS, 18 tests for the first, 1,477 in all for the second, and `PTY
checks passed`.

- [ ] **Step 8: Commit**

```sh
git add src/theme.rs src/theme src/session.rs src/render src/tui/draw/mod.rs src/dashboard/draw src/prompt/dial/draw.rs tests/public_api.rs tests/support/interactive_pty.py
git commit -m "feat: give every role a look in four palettes"
```

### Task 2: `NO_COLOR` reaches the full-screen views

Each full-screen view takes its theme once, when it opens: the shell in
`App::theme`, the dashboard, the lists and the summary as a parameter. The
functions that gave a color to anyone who asked go away.

**Files:**

- Change: `src/theme.rs`, `src/tui/`, `src/dashboard/draw/mod.rs`,
  `src/dashboard/draw/panels.rs`, `src/listing/mod.rs`, `src/summary.rs`,
  `src/commands/dash.rs`, `src/commands/mod.rs`,
  `tests/support/interactive_pty.py`, `tests/mixed_diapers.rs`,
  `tests/volume_units.rs`

- [ ] **Step 1: Write the failing tests**

The journeys already run with `NO_COLOR=1`, so they now check what marks the
row under the cursor. One new test of the shell draws it, its modals and every
tab of the dashboard without color, and the other draws the cursor in all four
palettes.

In `tests/support/interactive_pty.py`, replace:

```python
                    terminal.expect("Synthetic foods")
```

with:

```python
                    terminal.expect("Synthetic foods")
                    terminal.expect("\x1b[4m› ")
```

In `tests/support/interactive_pty.py`, replace:

```python
            assert not config.exists()
            # A chart of days still asks for what startup was not told.
```

with:

```python
            assert not config.exists()
            # These journeys run with NO_COLOR, where reversed video marks the row.
            assert "\x1b[7m▌ ".encode() in terminal.transcript, "the row under the cursor is not marked without color"
            # A chart of days still asks for what startup was not told.
```

In `src/tui/draw/mod.rs`, replace:

```rust
    }

    #[test]
    fn nothing_about_the_baby_is_ever_painted_red() {
```

with:

```rust
    }

    /// Dark, light, unknown, and no color.
    fn every_theme() -> [Theme; 4] {
        use ratatui::style::Color;
        [
            Theme::dark(true),
            Theme::from_background(Some(Color::Rgb(255, 255, 255)), false),
            Theme::from_background(None, false),
            Theme::from_background(None, true),
        ]
    }

    fn buffer(app: &mut App) -> ratatui::buffer::Buffer {
        let mut terminal = Terminal::new(TestBackend::new(120, 60)).expect("a test terminal");
        terminal
            .draw(|frame| draw(frame, app, AFTERNOON))
            .expect("a frame");
        terminal.backend().buffer().clone()
    }

    #[test]
    fn no_color_reaches_every_screen_of_the_shell() {
        use ratatui::style::Color;
        let [.., no_color] = every_theme();
        let mut screens: Vec<App> = (0..3).map(|_| loaded()).collect();
        screens[0].summary.state.is_comparing = true;
        screens[1].open_version(true);
        for tab in crate::dashboard::Tab::ALL {
            let mut app = loaded();
            app.open_dashboard(7);
            app.dashboard.as_mut().expect("just opened").tab = tab;
            screens.push(app);
        }
        for mut app in screens {
            app.theme = no_color;
            for cell in buffer(&mut app).content() {
                assert_eq!((cell.fg, cell.bg), (Color::Reset, Color::Reset));
            }
        }
    }

    #[test]
    fn the_row_under_the_cursor_shows_in_every_palette() {
        for theme in every_theme() {
            let mut app = loaded();
            app.theme = theme;
            let drawn = buffer(&mut app);
            let marker = drawn
                .content()
                .iter()
                .position(|cell| cell.symbol() == "▌")
                .expect("the cursor is a glyph, whatever the colors are");
            let selected = theme.style(Tone::Selected);
            // The first letter of "1. Log a diaper", after the marker's space.
            let label = drawn.content()[marker + 5].style();
            assert_eq!(label.bg, Some(selected.bg.unwrap_or_default()));
            assert!(label.add_modifier.contains(selected.add_modifier));
            let Some(color) = selected.fg else { continue };
            assert_eq!(label.fg, Some(color));
        }
    }

    #[test]
    fn nothing_about_the_baby_is_ever_painted_red() {
```

In `src/tui/draw/mod.rs`, replace:

```rust
        let red = tone(Tone::Error);
```

with:

```rust
        let red = Theme::dark(true).style(Tone::Error).fg.expect("a color");
```

In `src/tui/draw/mod.rs`, replace:

```rust
        assert_eq!(drawn.spans[0].style.fg, Some(tone(Tone::Accent)));
        assert_eq!(drawn.spans[2].style.fg, Some(tone(Tone::Value)));
```

with:

```rust
        assert_eq!(drawn.spans[0].style, themed.style(Tone::Accent));
        assert_eq!(drawn.spans[2].style, themed.style(Tone::Value));
```

- [ ] **Step 2: Run them**

Run:

```sh
export RUSTUP_TOOLCHAIN=1.95.0
python3 tests/support/interactive_pty.py --scenario prompts
python3 tests/support/interactive_pty.py --scenario session
cargo test --lib tui::draw
```

Expected: FAIL, all three. The first ends in `Timeout waiting for
'\x1b[4m› '`, the second in `the row under the cursor is not marked without
color`, and the third does not compile: `no field 'theme' on type
'tui::state::App'`.

- [ ] **Step 3: The theme of a screen**

In `src/theme.rs`, replace:

```rust
//! background.
```

with:

```rust
//! background, in [`ASSUMED_BACKGROUND`].
```

In `src/theme.rs`, replace:

```rust
mod sgr;
```

with:

```rust
mod sgr;

/// The background every theme is made for, because nothing asks the terminal.
const ASSUMED_BACKGROUND: Color = Color::Rgb(0, 0, 0);
```

In `src/theme.rs`, replace:

```rust
        Self::dark(is_terminal && !environment::is_color_disabled(no_color))
```

with:

```rust
        Self::dark(is_terminal && !environment::is_color_disabled(no_color))
    }

    /// The theme for a full-screen view. With `NO_COLOR` it still has bold,
    /// dim and reversed text, which is how the row under the cursor shows.
    #[must_use]
    pub fn for_screen() -> Self {
        Self::from_background(Some(ASSUMED_BACKGROUND), is_color_disabled())
```

In `src/tui/state.rs`, replace:

```rust
use crate::interactive::catalog::{self, CommandPath, MenuEntry, MenuId, MenuTarget};
```

with:

```rust
use crate::interactive::catalog::{self, CommandPath, MenuEntry, MenuId, MenuTarget};
use crate::theme::Theme;
```

In `src/tui/state.rs`, replace:

```rust
    pub version: Option<super::version::State>,
```

with:

```rust
    pub version: Option<super::version::State>,
    /// How everything on the screen looks.
    pub theme: Theme,
```

In `src/tui/state.rs`, replace:

```rust
            summary: super::summary::Summary::default(),
```

with:

```rust
            summary: super::summary::Summary::default(),
            theme: Theme::dark(true),
```

In `src/tui/mod.rs`, replace:

```rust
pub async fn run(cli: &Cli, theme: Theme) -> Result<()> {
    let globals = SessionOptions::from_cli(cli);
    let mut app = App::new();
    let mut shell = Shell::enter()?;
    let outcome = navigate(&mut shell, &mut app, &globals, theme).await;
```

with:

```rust
pub async fn run(cli: &Cli) -> Result<()> {
    let globals = SessionOptions::from_cli(cli);
    let mut app = App::new();
    app.theme = Theme::for_screen();
    let mut shell = Shell::enter()?;
    let outcome = navigate(&mut shell, &mut app, &globals).await;
```

In `src/tui/mod.rs`, replace:

```rust
async fn navigate(
    shell: &mut Shell,
    app: &mut App,
    globals: &SessionOptions,
    theme: Theme,
) -> Result<()> {
    // The widgets open empty and fill themselves in, so the menu is on screen
    // and usable before the network has answered.
    let mut reading = Some(begin(app, globals, theme));
    let mut job = Some(Job::startup(globals, theme));
```

with:

```rust
async fn navigate(shell: &mut Shell, app: &mut App, globals: &SessionOptions) -> Result<()> {
    // The widgets open empty and fill themselves in, so the menu is on screen
    // and usable before the network has answered.
    let mut reading = Some(begin(app, globals));
    let mut job = Some(Job::startup(globals, app.theme));
```

In `src/tui/mod.rs`, replace:

```rust
            reading = Some(begin(app, globals, theme));
```

with:

```rust
            reading = Some(begin(app, globals));
```

In `src/tui/mod.rs`, replace:

```rust
                    reading = Some(begin(app, globals, theme));
```

with:

```rust
                    reading = Some(begin(app, globals));
```

In `src/tui/mod.rs`, replace:

```rust
                job = Some(Job::help(theme));
```

with:

```rust
                job = Some(Job::help(app.theme));
```

In `src/tui/mod.rs`, replace:

```rust
                app.open_dashboard(days(globals, theme));
            }
            Intent::Run(path) => {
```

with:

```rust
                app.open_dashboard(days(globals, app.theme));
            }
            Intent::Run(path) => {
                let theme = app.theme;
```

In `src/tui/mod.rs`, replace:

```rust
fn begin(app: &mut App, globals: &SessionOptions, theme: Theme) -> data::Reading {
```

with:

```rust
fn begin(app: &mut App, globals: &SessionOptions) -> data::Reading {
    let theme = app.theme;
```

In `src/commands/mod.rs`, replace:

```rust
        return Box::pin(crate::tui::run(cli, theme)).await;
```

with:

```rust
        return Box::pin(crate::tui::run(cli)).await;
```

- [ ] **Step 4: The shell draws with it**

In `src/tui/draw/mod.rs`, replace:

```rust
//! Colours come from [`crate::theme`] through [`crate::dashboard::draw::tone`],
//! so this screen and every other one in the tool agree on what a heading
//! looks like.
```

with:

```rust
//! Colours come from the [`Theme`] in [`App`], so this screen and every other
//! one in the tool agree on what a heading looks like.
```

In `src/tui/draw/mod.rs`, replace:

```rust
use ratatui::style::{Modifier, Style};
```

with:

```rust
use ratatui::style::Style;
```

In `src/tui/draw/mod.rs`, delete:

```rust

pub use crate::dashboard::draw::tone;

/// The style a semantic role draws in.
///
/// It is the look the same role has on stdout, so there is still exactly one
/// file that decides what a role looks like.
#[must_use]
pub const fn style(role: Tone) -> Style {
    Theme::dark(true).style(role)
}
```

In `src/tui/draw/mod.rs`, replace:

```rust
        now::widget(&app.facts, at, facts.width.saturating_sub(2)).block(block("Now")),
```

with:

```rust
        now::widget(&app.facts, at, facts.width.saturating_sub(2), app.theme)
            .block(block("Now", app.theme)),
```

In `src/tui/draw/mod.rs`, replace:

```rust
        version::draw(frame, version);
```

with:

```rust
        version::draw(frame, version, app.theme);
```

In `src/tui/draw/mod.rs`, replace:

```rust
        (Some(job), _) => flow::draw(frame, area, job, app.focus == Panel::Menu),
        (None, Some(dashboard)) => {
            let outline = panel_block("Dashboard", Panel::Menu, app.focus);
```

with:

```rust
        (Some(job), _) => flow::draw(frame, area, job, app.focus == Panel::Menu, app.theme),
        (None, Some(dashboard)) => {
            let outline = panel_block("Dashboard", Panel::Menu, app.focus, app.theme);
```

In `src/tui/draw/mod.rs`, replace:

```rust
            crate::dashboard::draw::draw_in(frame, inner, dashboard, units, at);
```

with:

```rust
            crate::dashboard::draw::draw_in(frame, inner, dashboard, units, at, app.theme);
```

In `src/tui/draw/mod.rs`, replace:

```rust
        Span::styled(
            format!(" {name}"),
            Style::default()
                .fg(tone(Tone::Heading))
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" ".repeat(gap)),
        Span::styled(breadcrumb, Style::default().fg(tone(Tone::Accent))),
```

with:

```rust
        Span::styled(format!(" {name}"), app.theme.style(Tone::Heading)),
        Span::raw(" ".repeat(gap)),
        Span::styled(breadcrumb, app.theme.style(Tone::Accent)),
```

In `src/tui/draw/mod.rs`, replace:

```rust
fn block(title: &str) -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(tone(Tone::Muted)))
        .title(Span::styled(
            format!(" {title} "),
            Style::default().fg(tone(Tone::Heading)),
```

with:

```rust
fn block(title: &str, theme: Theme) -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_style(theme.style(Tone::Muted))
        .title(Span::styled(
            format!(" {title} "),
            theme.regular_style(Tone::Heading),
```

In `src/tui/draw/mod.rs`, replace:

```rust
fn panel_block(title: &str, panel: Panel, focused: Panel) -> Block<'static> {
    let is_focused = panel == focused;
    block(title)
```

with:

```rust
fn panel_block(title: &str, panel: Panel, focused: Panel, theme: Theme) -> Block<'static> {
    let is_focused = panel == focused;
    block(title, theme)
```

In `src/tui/draw/mod.rs`, replace:

```rust
        .border_style(style(if is_focused {
```

with:

```rust
        .border_style(theme.style(if is_focused {
```

In `src/tui/draw/mod.rs`, replace:

```rust
        return Paragraph::new(version::HINTS).style(style(Tone::Muted));
```

with:

```rust
        return Paragraph::new(version::HINTS).style(app.theme.style(Tone::Muted));
```

In `src/tui/draw/mod.rs`, replace:

```rust
            Style::default().fg(tone(role)),
```

with:

```rust
            app.theme.regular_style(role),
```

In `src/tui/draw/mod.rs`, replace:

```rust
    spans.push(Span::styled(hints, Style::default().fg(tone(Tone::Muted))));
```

with:

```rust
    spans.push(Span::styled(hints, app.theme.style(Tone::Muted)));
```

In `src/tui/draw/menu.rs`, delete:

```rust
use ratatui::style::{Modifier, Style};
```

In `src/tui/draw/menu.rs`, replace:

```rust
use crate::theme::Tone;
use crate::tui::state::{App, Row};

use super::{panel_block, tone};
```

with:

```rust
use crate::theme::{Theme, Tone};
use crate::tui::state::{App, Row};

use super::panel_block;
```

In `src/tui/draw/menu.rs`, replace:

```rust
    let outline = panel_block(app.title(), super::Panel::Menu, app.focus);
```

with:

```rust
    let outline = panel_block(app.title(), super::Panel::Menu, app.focus, app.theme);
```

In `src/tui/draw/menu.rs`, replace:

```rust
        .map(|(index, row)| item(index, row, inner.width, digits))
        .collect::<Vec<_>>();
    let list = List::new(items).highlight_symbol(CURSOR).highlight_style(
        Style::default()
            .fg(tone(Tone::Selected))
            .add_modifier(Modifier::BOLD),
    );
```

with:

```rust
        .map(|(index, row)| item(index, row, inner.width, digits, app.theme))
        .collect::<Vec<_>>();
    let list = List::new(items)
        .highlight_symbol(CURSOR)
        .highlight_style(app.theme.style(Tone::Selected));
```

In `src/tui/draw/menu.rs`, replace:

```rust
fn item(index: usize, row: &Row, width: u16, digits: usize) -> ListItem<'static> {
```

with:

```rust
fn item(index: usize, row: &Row, width: u16, digits: usize, theme: Theme) -> ListItem<'static> {
```

In `src/tui/draw/menu.rs`, replace:

```rust
        Span::styled(number, Style::default().fg(tone(Tone::Muted))),
        Span::styled(label.clone(), Style::default().fg(tone(Tone::Value))),
```

with:

```rust
        Span::styled(number, theme.style(Tone::Muted)),
        Span::styled(label.clone(), theme.style(Tone::Value)),
```

In `src/tui/draw/menu.rs`, replace:

```rust
        spans.push(Span::styled(
            CHEVRON.to_string(),
            Style::default().fg(tone(Tone::Muted)),
        ));
```

with:

```rust
        spans.push(Span::styled(CHEVRON.to_string(), theme.style(Tone::Muted)));
```

In `src/tui/draw/now.rs`, delete:

```rust
use ratatui::style::Style;
```

In `src/tui/draw/now.rs`, replace:

```rust
use crate::theme::Tone;
use crate::tui::facts::Facts;

use super::{style, tone};
```

with:

```rust
use crate::theme::{Theme, Tone};
use crate::tui::facts::Facts;
```

In `src/tui/draw/now.rs`, replace:

```rust
pub fn widget(facts: &Facts, at: f64, width: u16) -> Paragraph<'static> {
    Paragraph::new(lines(facts, at, width))
```

with:

```rust
pub fn widget(facts: &Facts, at: f64, width: u16, theme: Theme) -> Paragraph<'static> {
    Paragraph::new(lines(facts, at, width, theme))
```

In `src/tui/draw/now.rs`, replace:

```rust
    u16::try_from(lines(facts, at, width).len().saturating_add(2)).unwrap_or(u16::MAX)
}

fn lines(facts: &Facts, at: f64, width: u16) -> Vec<Line<'static>> {
    let Some(reading) = facts.reading() else {
        return vec![waiting(facts)];
```

with:

```rust
    u16::try_from(
        lines(facts, at, width, Theme::dark(false))
            .len()
            .saturating_add(2),
    )
    .unwrap_or(u16::MAX)
}

fn lines(facts: &Facts, at: f64, width: u16, theme: Theme) -> Vec<Line<'static>> {
    let Some(reading) = facts.reading() else {
        return vec![waiting(facts, theme)];
```

In `src/tui/draw/now.rs`, replace:

```rust
                        .map(|piece| Span::styled(piece.text, style(piece.tone))),
```

with:

```rust
                        .map(|piece| Span::styled(piece.text, theme.style(piece.tone))),
```

In `src/tui/draw/now.rs`, replace:

```rust
fn waiting(facts: &Facts) -> Line<'static> {
    if facts.refreshing {
        return Line::from(Span::styled(
            " reading…",
            Style::default().fg(tone(Tone::Info)),
        ));
```

with:

```rust
fn waiting(facts: &Facts, theme: Theme) -> Line<'static> {
    if facts.refreshing {
        return Line::from(Span::styled(" reading…", theme.style(Tone::Info)));
```

In `src/tui/draw/now.rs`, replace:

```rust
                Style::default().fg(tone(Tone::Muted)),
```

with:

```rust
                theme.style(Tone::Muted),
```

In `src/tui/draw/now.rs`, replace:

```rust
                Style::default().fg(tone(Tone::Warning)),
```

with:

```rust
                theme.regular_style(Tone::Warning),
```

In `src/tui/draw/flow.rs`, replace:

```rust

use crate::tui::job::Job;
```

with:

```rust

use crate::theme::Theme;
use crate::tui::job::Job;
```

In `src/tui/draw/flow.rs`, replace:

```rust
pub fn draw(frame: &mut Frame, area: Rect, job: &Job, is_focused: bool) {
```

with:

```rust
pub fn draw(frame: &mut Frame, area: Rect, job: &Job, is_focused: bool, theme: Theme) {
```

In `src/tui/draw/flow.rs`, replace:

```rust
    let outline = panel_block(job.title(), Panel::Menu, focus);
```

with:

```rust
    let outline = panel_block(job.title(), Panel::Menu, focus, theme);
```

In `src/tui/draw/summary.rs`, replace:

```rust
use super::{App, Panel, painted, panel_block};
```

with:

```rust
use super::{App, Panel, painted, panel_block};
use crate::theme::Theme;
```

In `src/tui/draw/summary.rs`, replace:

```rust
    let outline = panel_block("Summary", Panel::Summary, app.focus);
```

with:

```rust
    let outline = panel_block("Summary", Panel::Summary, app.focus, app.theme);
```

In `src/tui/draw/summary.rs`, replace:

```rust
        |reading| app.summary.lines(reading, (inner.width, inner.height), now),
```

with:

```rust
        |reading| {
            app.summary
                .lines(reading, (inner.width, inner.height), now, app.theme)
        },
```

In `src/tui/draw/summary.rs`, replace:

```rust
pub fn draw_comparison(frame: &mut Frame, lines: &[String]) {
    let area = comparison_area(frame.area());
    let outline = super::block("Cumulative comparison");
```

with:

```rust
pub fn draw_comparison(frame: &mut Frame, lines: &[String], theme: Theme) {
    let area = comparison_area(frame.area());
    let outline = super::block("Cumulative comparison", theme);
```

In `src/tui/draw/summary.rs`, replace:

```rust
        );
        draw_comparison(frame, &lines);
```

with:

```rust
            app.theme,
        );
        draw_comparison(frame, &lines, app.theme);
```

In `src/tui/draw/version.rs`, replace:

```rust
use super::{block, style};
use crate::theme::Tone;
```

with:

```rust
use super::block;
use crate::theme::{Theme, Tone};
```

In `src/tui/draw/version.rs`, replace:

```rust
pub fn draw(frame: &mut Frame, state: &State) {
    let modal = area(frame.area());
    let outline = block("Version");
```

with:

```rust
pub fn draw(frame: &mut Frame, state: &State, theme: Theme) {
    let modal = area(frame.area());
    let outline = block("Version", theme);
```

In `src/tui/draw/version.rs`, replace:

```rust
        Paragraph::new(lines(state))
```

with:

```rust
        Paragraph::new(lines(state, theme))
```

In `src/tui/draw/version.rs`, replace:

```rust
fn lines(state: &State) -> Vec<Line<'static>> {
```

with:

```rust
fn lines(state: &State, theme: Theme) -> Vec<Line<'static>> {
```

In `src/tui/draw/version.rs`, replace:

```rust
        Line::styled(format!("Installed  {installed}"), style(Tone::Value)),
        Line::styled(
            format!("Latest     {}", latest.unwrap_or("Unknown")),
            style(Tone::Value),
        ),
        Line::default(),
        Line::styled(message, style(tone)),
        Line::styled(reason.unwrap_or("").to_owned(), style(Tone::Muted)),
        Line::default(),
        Line::from(Span::styled(" Close ", style(Tone::Selected))),
```

with:

```rust
        Line::styled(format!("Installed  {installed}"), theme.style(Tone::Value)),
        Line::styled(
            format!("Latest     {}", latest.unwrap_or("Unknown")),
            theme.style(Tone::Value),
        ),
        Line::default(),
        Line::styled(message, theme.style(tone)),
        Line::styled(reason.unwrap_or("").to_owned(), theme.style(Tone::Muted)),
        Line::default(),
        Line::from(Span::styled(" Close ", theme.style(Tone::Selected))),
```

In `src/tui/summary.rs`, replace:

```rust
    pub fn comparison_lines(&self, reading: &Reading, size: (u16, u16), now: f64) -> Vec<String> {
```

with:

```rust
    pub fn comparison_lines(
        &self,
        reading: &Reading,
        size: (u16, u16),
        now: f64,
        theme: Theme,
    ) -> Vec<String> {
```

In `src/tui/summary.rs`, replace:

```rust
        .comparison_lines(row.day, self.state.selected, size, Theme::dark(true))
```

with:

```rust
        .comparison_lines(row.day, self.state.selected, size, theme)
```

In `src/tui/summary.rs`, replace:

```rust
    pub fn lines(&mut self, reading: &Reading, size: (u16, u16), now: f64) -> Vec<String> {
```

with:

```rust
    pub fn lines(
        &mut self,
        reading: &Reading,
        size: (u16, u16),
        now: f64,
        theme: Theme,
    ) -> Vec<String> {
```

In `src/tui/summary.rs`, delete:

```rust
        let theme = Theme::dark(true);
```

- [ ] **Step 5: So do the dashboard, the lists and the summary**

In `src/dashboard/draw/mod.rs`, replace:

```rust
//! The colours come from [`crate::theme`] through [`tone`], so the dashboard
//! and the one-shot commands agree on what a heading looks like and there is
//! still exactly one file in this repository that decides what a role means.
```

with:

```rust
//! The colours come from the [`Theme`] it is given, so the dashboard and the
//! one-shot commands agree on what a heading looks like and there is still
//! exactly one file in this repository that decides what a role means.
```

In `src/dashboard/draw/mod.rs`, delete:

```rust
use ratatui::style::{Color, Modifier, Style};
```

In `src/dashboard/draw/mod.rs`, replace:

```rust
pub use panels::cell_colour;

/// The colour a semantic role paints as on the dashboard.
///
/// Named rather than RGB, so the dashboard inherits whatever palette the
/// person has chosen for their terminal instead of fighting it.
#[must_use]
pub const fn tone(role: Tone) -> Color {
    match Theme::dark(true).style(role).fg {
        Some(color) => color,
        None => Color::Reset,
    }
}

/// Draws the whole frame.
pub fn draw(frame: &mut Frame, state: &State, units: Units, at: f64) {
    draw_in(frame, frame.area(), state, units, at);
```

with:

```rust
pub use panels::cell_tone;

/// Draws the whole frame.
pub fn draw(frame: &mut Frame, state: &State, units: Units, at: f64, theme: Theme) {
    draw_in(frame, frame.area(), state, units, at, theme);
```

In `src/dashboard/draw/mod.rs`, replace:

```rust
pub fn draw_in(frame: &mut Frame, area: Rect, state: &State, units: Units, at: f64) {
```

with:

```rust
pub fn draw_in(frame: &mut Frame, area: Rect, state: &State, units: Units, at: f64, theme: Theme) {
```

In `src/dashboard/draw/mod.rs`, replace:

```rust
    frame.render_widget(tab_bar(state), areas[0]);
    match state.tab {
        Tab::Now => draw_now(frame, areas[1], state, units, at),
        Tab::Sleep => draw_sleep(frame, areas[1], state, at),
        Tab::Feeding => draw_feeding(frame, areas[1], state, units, at),
        Tab::Diapers => draw_diapers(frame, areas[1], state, at),
        Tab::Log => draw_log(frame, areas[1], state, units),
    }
    frame.render_widget(status_bar(state, at), areas[2]);
```

with:

```rust
    frame.render_widget(tab_bar(state, theme), areas[0]);
    match state.tab {
        Tab::Now => draw_now(frame, areas[1], state, units, at, theme),
        Tab::Sleep => draw_sleep(frame, areas[1], state, at, theme),
        Tab::Feeding => draw_feeding(frame, areas[1], state, units, at, theme),
        Tab::Diapers => draw_diapers(frame, areas[1], state, at, theme),
        Tab::Log => draw_log(frame, areas[1], state, units, theme),
    }
    frame.render_widget(status_bar(state, at, theme), areas[2]);
```

In `src/dashboard/draw/mod.rs`, replace:

```rust
fn tab_bar(state: &State) -> Tabs<'_> {
```

with:

```rust
fn tab_bar(state: &State, theme: Theme) -> Tabs<'_> {
```

In `src/dashboard/draw/mod.rs`, replace:

```rust
                Span::styled(
                    format!("{} ", index + 1),
                    Style::default().fg(tone(Tone::Muted)),
                ),
```

with:

```rust
                Span::styled(format!("{} ", index + 1), theme.style(Tone::Muted)),
```

In `src/dashboard/draw/mod.rs`, replace:

```rust
        .style(Style::default().fg(tone(Tone::Accent)))
        .highlight_style(
            Style::default()
                .fg(tone(Tone::Heading))
                .add_modifier(Modifier::BOLD),
        )
        .divider(Span::styled("│", Style::default().fg(tone(Tone::Muted))))
```

with:

```rust
        .style(theme.style(Tone::Accent))
        .highlight_style(theme.style(Tone::Heading))
        .divider(Span::styled("│", theme.style(Tone::Muted)))
```

In `src/dashboard/draw/mod.rs`, replace:

```rust
fn status_bar(state: &State, at: f64) -> Paragraph<'static> {
    let mut spans = vec![Span::styled(
        format!(" {}", state.dataset.child.name),
        Style::default().fg(tone(Tone::Accent)),
```

with:

```rust
fn status_bar(state: &State, at: f64, theme: Theme) -> Paragraph<'static> {
    let mut spans = vec![Span::styled(
        format!(" {}", state.dataset.child.name),
        theme.style(Tone::Accent),
```

In `src/dashboard/draw/mod.rs`, replace:

```rust
        spans.push(Span::styled(
            " · reading…",
            Style::default().fg(tone(Tone::Info)),
        ));
```

with:

```rust
        spans.push(Span::styled(" · reading…", theme.style(Tone::Info)));
```

In `src/dashboard/draw/mod.rs`, replace:

```rust
            format!(" · {}", crate::render::now::as_of(&state.dataset, at)),
            Style::default().fg(tone(Tone::Muted)),
```

with:

```rust
            format!(" · {}", crate::render::now::as_of(&state.dataset, at)),
            theme.style(Tone::Muted),
```

In `src/dashboard/draw/mod.rs`, replace:

```rust
            Style::default().fg(tone(Tone::Warning)),
```

with:

```rust
            theme.regular_style(Tone::Warning),
```

In `src/dashboard/draw/mod.rs`, replace:

```rust
            "   q quit · r refresh · tab/1-5 screens",
            Style::default().fg(tone(Tone::Muted)),
```

with:

```rust
            "   q quit · r refresh · tab/1-5 screens",
            theme.style(Tone::Muted),
```

In `src/dashboard/draw/mod.rs`, replace:

```rust
pub(super) fn bordered(title: &str) -> Block<'_> {
    Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(tone(Tone::Muted)))
        .title(Span::styled(
            format!(" {title} "),
            Style::default().fg(tone(Tone::Heading)),
```

with:

```rust
pub(super) fn bordered(title: &str, theme: Theme) -> Block<'_> {
    Block::default()
        .borders(Borders::ALL)
        .border_style(theme.style(Tone::Muted))
        .title(Span::styled(
            format!(" {title} "),
            theme.regular_style(Tone::Heading),
```

In `src/dashboard/draw/mod.rs`, replace:

```rust
        state.tab = tab;
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).expect("a test terminal");
        terminal
            .draw(|frame| draw(frame, &state, Units::Ml, AFTERNOON))
            .expect("a frame");
        let buffer = terminal.backend().buffer().clone();
```

with:

```rust
        state.tab = tab;
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).expect("a test terminal");
        terminal
            .draw(|frame| draw(frame, &state, Units::Ml, AFTERNOON, Theme::dark(true)))
            .expect("a frame");
        let buffer = terminal.backend().buffer().clone();
```

In `src/dashboard/draw/mod.rs`, replace:

```rust
        state.record_trouble("could not reach Huckleberry");
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).expect("a test terminal");
        terminal
            .draw(|frame| draw(frame, &state, Units::Ml, AFTERNOON))
            .expect("a frame");
        let buffer = terminal.backend().buffer().clone();
```

with:

```rust
        state.record_trouble("could not reach Huckleberry");
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).expect("a test terminal");
        terminal
            .draw(|frame| draw(frame, &state, Units::Ml, AFTERNOON, Theme::dark(true)))
            .expect("a frame");
        let buffer = terminal.backend().buffer().clone();
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
use ratatui::style::{Color, Modifier, Style};
```

with:

```rust
use ratatui::style::Modifier;
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
use crate::theme::Tone;

use super::{bordered, tone};

/// The Now tab: the four facts, large, and a week of sleep beneath them.
pub(super) fn draw_now(frame: &mut Frame, area: Rect, state: &State, units: Units, at: f64) {
```

with:

```rust
use crate::theme::{Theme, Tone};

use super::bordered;

/// The Now tab: the four facts, large, and a week of sleep beneath them.
pub(super) fn draw_now(
    frame: &mut Frame,
    area: Rect,
    state: &State,
    units: Units,
    at: f64,
    theme: Theme,
) {
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
        }),
```

with:

```rust
        }),
        theme,
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
        view.last_diaper.as_ref().map_or("", |last| last.label()),
```

with:

```rust
        view.last_diaper.as_ref().map_or("", |last| last.label()),
        theme,
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
        },
    ));
```

with:

```rust
        },
        theme,
    ));
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
        "longest stretch",
```

with:

```rust
        "longest stretch",
        theme,
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
        ));
    }

    frame.render_widget(Paragraph::new(lines).block(bordered("Now")), rows[0]);
    draw_stripe_chart(frame, rows[1], state, at, 7);
}

/// One large fact: a label, a number, and a qualifier.
fn big<'a>(label: &'a str, value: &str, note: &str) -> Line<'a> {
    Line::from(vec![
        Span::styled(
            format!(" {} ", format::pad(label, 14)),
            Style::default().fg(tone(Tone::Accent)),
        ),
        Span::styled(
            format::pad(value, 16),
            Style::default()
                .fg(tone(Tone::Value))
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(note.to_owned(), Style::default().fg(tone(Tone::Muted))),
    ])
}

/// The Sleep tab: the stripe chart at full size.
pub(super) fn draw_sleep(frame: &mut Frame, area: Rect, state: &State, at: f64) {
    draw_stripe_chart(frame, area, state, at, state.days);
```

with:

```rust
            theme,
        ));
    }

    frame.render_widget(Paragraph::new(lines).block(bordered("Now", theme)), rows[0]);
    draw_stripe_chart(frame, rows[1], state, at, 7, theme);
}

/// One large fact: a label, a number, and a qualifier.
fn big<'a>(label: &'a str, value: &str, note: &str, theme: Theme) -> Line<'a> {
    Line::from(vec![
        Span::styled(
            format!(" {} ", format::pad(label, 14)),
            theme.style(Tone::Accent),
        ),
        Span::styled(
            format::pad(value, 16),
            theme.style(Tone::Value).add_modifier(Modifier::BOLD),
        ),
        Span::styled(note.to_owned(), theme.style(Tone::Muted)),
    ])
}

/// The Sleep tab: the stripe chart at full size.
pub(super) fn draw_sleep(frame: &mut Frame, area: Rect, state: &State, at: f64, theme: Theme) {
    draw_stripe_chart(frame, area, state, at, state.days, theme);
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
) {
    let rows = stripes::build(&state.dataset, &state.calendar, state.rule, at, days);
    let mut lines = vec![Line::from(Span::styled(
        crate::render::stripes::ruler(rows.first().map_or(0.0, |row| row.starts_at_hour)),
        Style::default().fg(tone(Tone::Muted)),
    ))];

    for row in rows.iter().rev() {
        let mut spans = vec![Span::styled(
            format!("{} ", format::pad(&format::day_short(row.day), 11)),
            Style::default().fg(tone(Tone::Accent)),
        )];
        for cell in cells(row) {
            spans.push(Span::styled(
                cell.glyph().to_string(),
                Style::default().fg(cell_colour(cell)),
```

with:

```rust
    theme: Theme,
) {
    let rows = stripes::build(&state.dataset, &state.calendar, state.rule, at, days);
    let mut lines = vec![Line::from(Span::styled(
        crate::render::stripes::ruler(rows.first().map_or(0.0, |row| row.starts_at_hour)),
        theme.style(Tone::Muted),
    ))];

    for row in rows.iter().rev() {
        let mut spans = vec![Span::styled(
            format!("{} ", format::pad(&format::day_short(row.day), 11)),
            theme.style(Tone::Accent),
        )];
        for cell in cells(row) {
            spans.push(Span::styled(
                cell.glyph().to_string(),
                theme.regular_style(cell_tone(cell)),
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
            Style::default().fg(tone(Tone::Value)),
```

with:

```rust
            theme.style(Tone::Value),
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
        Style::default().fg(tone(Tone::Muted)),
    )));
    frame.render_widget(
        Paragraph::new(lines).block(bordered("Where sleep lands")),
        area,
    );
}

/// The colour a stripe cell paints as.
#[must_use]
pub const fn cell_colour(cell: Cell) -> Color {
    match cell {
        Cell::Asleep => tone(Tone::Info),
        Cell::Feed => tone(Tone::Success),
        Cell::Diaper => tone(Tone::Warning),
        Cell::NightAwake | Cell::DayAwake | Cell::Unlived => tone(Tone::Muted),
    }
}

/// The Feeding tab: a day table and a sparkline of daily milk.
pub(super) fn draw_feeding(frame: &mut Frame, area: Rect, state: &State, units: Units, at: f64) {
```

with:

```rust
        theme.style(Tone::Muted),
    )));
    frame.render_widget(
        Paragraph::new(lines).block(bordered("Where sleep lands", theme)),
        area,
    );
}

/// The role a stripe cell paints as, in its regular weight.
#[must_use]
pub const fn cell_tone(cell: Cell) -> Tone {
    match cell {
        Cell::Asleep => Tone::Info,
        Cell::Feed => Tone::Success,
        Cell::Diaper => Tone::Warning,
        Cell::NightAwake | Cell::DayAwake | Cell::Unlived => Tone::Muted,
    }
}

/// The Feeding tab: a day table and a sparkline of daily milk.
pub(super) fn draw_feeding(
    frame: &mut Frame,
    area: Rect,
    state: &State,
    units: Units,
    at: f64,
    theme: Theme,
) {
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
    .style(Style::default().fg(tone(Tone::Heading)));
```

with:

```rust
    .style(theme.regular_style(Tone::Heading));
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
                format::duration(row.nursing_seconds),
            ])
            .style(Style::default().fg(tone(if row.partial {
                Tone::Today
            } else {
                Tone::Value
            })))
        })
```

with:

```rust
                format::duration(row.nursing_seconds),
            ])
            .style(theme.regular_style(if row.partial {
                Tone::Today
            } else {
                Tone::Value
            }))
        })
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
        .block(bordered("Feeding")),
```

with:

```rust
        .block(bordered("Feeding", theme)),
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
            .style(Style::default().fg(tone(Tone::Success)))
            .block(bordered(&format!("Milk per day ({unit} by bottle)"))),
        areas[1],
    );
}

/// The Diapers tab: counts per day, with a sparkline of wet diapers.
pub(super) fn draw_diapers(frame: &mut Frame, area: Rect, state: &State, at: f64) {
```

with:

```rust
            .style(theme.style(Tone::Success))
            .block(bordered(&format!("Milk per day ({unit} by bottle)"), theme)),
        areas[1],
    );
}

/// The Diapers tab: counts per day, with a sparkline of wet diapers.
pub(super) fn draw_diapers(frame: &mut Frame, area: Rect, state: &State, at: f64, theme: Theme) {
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
        .style(Style::default().fg(tone(Tone::Heading)));
```

with:

```rust
        .style(theme.regular_style(Tone::Heading));
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
                format::count(row.rash_count),
            ])
            .style(Style::default().fg(tone(if row.partial {
                Tone::Today
            } else {
                Tone::Value
            })))
        })
```

with:

```rust
                format::count(row.rash_count),
            ])
            .style(theme.regular_style(if row.partial {
                Tone::Today
            } else {
                Tone::Value
            }))
        })
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
        .block(bordered("Diapers")),
```

with:

```rust
        .block(bordered("Diapers", theme)),
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
            .style(Style::default().fg(tone(Tone::Info)))
            .block(bordered("Wet diapers per day")),
        areas[1],
    );
}

/// The Log tab: everything, newest first, scrollable.
pub(super) fn draw_log(frame: &mut Frame, area: Rect, state: &State, units: Units) {
    let entries = log::build(&state.dataset, |amount| format::volume(amount, units));
    if entries.is_empty() {
        frame.render_widget(
            Paragraph::new("nothing logged in this window")
                .style(Style::default().fg(tone(Tone::Muted)))
                .block(bordered("Log")),
```

with:

```rust
            .style(theme.style(Tone::Info))
            .block(bordered("Wet diapers per day", theme)),
        areas[1],
    );
}

/// The Log tab: everything, newest first, scrollable.
pub(super) fn draw_log(frame: &mut Frame, area: Rect, state: &State, units: Units, theme: Theme) {
    let entries = log::build(&state.dataset, |amount| format::volume(amount, units));
    if entries.is_empty() {
        frame.render_widget(
            Paragraph::new("nothing logged in this window")
                .style(theme.style(Tone::Muted))
                .block(bordered("Log", theme)),
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
                    Style::default().fg(tone(Tone::Muted)),
                ),
                Span::styled(
                    format::pad(&entry.title, 10),
                    Style::default().fg(tone(Tone::Accent)),
                ),
                Span::styled(
                    entry.description.as_str(),
                    Style::default().fg(tone(Tone::Value)),
                ),
```

with:

```rust
                    theme.style(Tone::Muted),
                ),
                Span::styled(format::pad(&entry.title, 10), theme.style(Tone::Accent)),
                Span::styled(entry.description.as_str(), theme.style(Tone::Value)),
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
    frame.render_widget(Paragraph::new(lines).block(bordered(&title)), area);
```

with:

```rust
    frame.render_widget(Paragraph::new(lines).block(bordered(&title, theme)), area);
```

In `src/dashboard/draw/panels.rs`, replace:

```rust
        assert_ne!(cell_colour(Cell::Asleep), cell_colour(Cell::Feed));
        assert_ne!(cell_colour(Cell::Feed), cell_colour(Cell::Diaper));
    }

    #[test]
    fn an_empty_cell_is_muted_whichever_kind_of_empty_it_is() {
        let muted = tone(Tone::Muted);
        assert_eq!(cell_colour(Cell::DayAwake), muted);
        assert_eq!(cell_colour(Cell::NightAwake), muted);
        assert_eq!(cell_colour(Cell::Unlived), muted);
```

with:

```rust
        let color = |cell| Theme::dark(true).style(cell_tone(cell)).fg;
        assert_ne!(color(Cell::Asleep), color(Cell::Feed));
        assert_ne!(color(Cell::Feed), color(Cell::Diaper));
    }

    #[test]
    fn an_empty_cell_is_muted_whichever_kind_of_empty_it_is() {
        for cell in [Cell::DayAwake, Cell::NightAwake, Cell::Unlived] {
            assert_eq!(cell_tone(cell), Tone::Muted);
        }
```

In `src/commands/dash.rs`, replace:

```rust
use crate::session::Context;
```

with:

```rust
use crate::session::Context;
use crate::theme::Theme;
```

In `src/commands/dash.rs`, replace:

```rust
) -> Result<()> {
```

with:

```rust
) -> Result<()> {
    let theme = Theme::for_screen();
```

In `src/commands/dash.rs`, replace:

```rust
            .draw(|frame| draw(frame, state, units, now_seconds()))
```

with:

```rust
            .draw(|frame| draw(frame, state, units, now_seconds(), theme))
```

In `src/commands/dash.rs`, replace:

```rust
                .draw(|frame| draw(frame, state, units, now_seconds()))
```

with:

```rust
                .draw(|frame| draw(frame, state, units, now_seconds(), theme))
```

In `src/listing/mod.rs`, delete:

```rust
use ratatui::style::{Modifier, Style};
```

In `src/listing/mod.rs`, delete:

```rust
use crate::dashboard::draw::tone;
```

In `src/listing/mod.rs`, replace:

```rust
        let chosen = self.browse(&mut terminal, choosing);
```

with:

```rust
        let chosen = self.browse(&mut terminal, choosing, Theme::for_screen());
```

In `src/listing/mod.rs`, replace:

```rust
        choosing: bool,
    ) -> Result<Option<String>> {
```

with:

```rust
        choosing: bool,
        theme: Theme,
    ) -> Result<Option<String>> {
```

In `src/listing/mod.rs`, replace:

```rust
                .draw(|frame| draw(frame, &head, &body, &state, self.verb))
```

with:

```rust
                .draw(|frame| draw(frame, &head, &body, &state, self.verb, theme))
```

In `src/listing/mod.rs`, replace:

```rust
fn draw(frame: &mut Frame, head: &[Line], body: &[Line], state: &State, verb: &'static str) {
```

with:

```rust
fn draw(
    frame: &mut Frame,
    head: &[Line],
    body: &[Line],
    state: &State,
    verb: &'static str,
    theme: Theme,
) {
```

In `src/listing/mod.rs`, replace:

```rust
    frame.render_widget(Paragraph::new(spans(head)), areas[0]);
```

with:

```rust
    frame.render_widget(Paragraph::new(spans(head, theme)), areas[0]);
```

In `src/listing/mod.rs`, replace:

```rust
                    Style::default()
                        .fg(tone(Tone::Today))
                        .add_modifier(Modifier::BOLD),
                )])
            } else {
                paint(line)
```

with:

```rust
                    theme.style(Tone::Today),
                )])
            } else {
                paint(line, theme)
```

In `src/listing/mod.rs`, replace:

```rust
        || {
            Span::styled(
                state::hint(state.searching, verb),
                Style::default().fg(tone(Tone::Muted)),
            )
        },
        |trouble| Span::styled(trouble.clone(), Style::default().fg(tone(Tone::Attention))),
```

with:

```rust
        || Span::styled(state::hint(state.searching, verb), theme.style(Tone::Muted)),
        |trouble| Span::styled(trouble.clone(), theme.style(Tone::Attention)),
```

In `src/listing/mod.rs`, replace:

```rust
fn paint(line: &Line) -> TextLine<'static> {
```

with:

```rust
fn paint(line: &Line, theme: Theme) -> TextLine<'static> {
```

In `src/listing/mod.rs`, replace:

```rust
            .map(|piece| Span::styled(piece.text.clone(), Style::default().fg(tone(piece.tone))))
```

with:

```rust
            .map(|piece| Span::styled(piece.text.clone(), theme.regular_style(piece.tone)))
```

In `src/listing/mod.rs`, replace:

```rust
fn spans(lines: &[Line]) -> Vec<TextLine<'static>> {
    lines.iter().map(paint).collect()
```

with:

```rust
fn spans(lines: &[Line], theme: Theme) -> Vec<TextLine<'static>> {
    lines.iter().map(|line| paint(line, theme)).collect()
```

In `src/summary.rs`, replace:

```rust
    let outcome = browse(view, theme, &mut terminal);
```

with:

```rust
    let outcome = browse(view, Theme::for_screen(), &mut terminal);
```

In `src/summary.rs`, replace:

```rust
                    crate::tui::draw::summary::draw_comparison(frame, &lines);
```

with:

```rust
                    crate::tui::draw::summary::draw_comparison(frame, &lines, theme);
```

In `tests/mixed_diapers.rs`, replace:

```rust
        .draw(|frame| draw::draw(frame, &state, Units::Ml, NOW))
```

with:

```rust
        .draw(|frame| draw::draw(frame, &state, Units::Ml, NOW, app::theme::Theme::dark(true)))
```

In `tests/volume_units.rs`, replace:

```rust
            .draw(|frame| draw::draw(frame, &state, units, NOW))
```

with:

```rust
            .draw(|frame| draw::draw(frame, &state, units, NOW, app::theme::Theme::dark(true)))
```

- [ ] **Step 6: Run them again**

Run:

```sh
cargo test --lib tui::draw
cargo test
python3 tests/support/interactive_pty.py --scenario all
```

Expected: PASS: 38 tests, 1,479 in all, and `PTY checks passed`.

- [ ] **Step 7: Commit**

```sh
git add src tests
git commit -m "feat: honor NO_COLOR in the full-screen views"
```

### Task 3: Finish

**Files:**

- Change: `docs/rules/cli-ux.md`, `docs/architecture.md`, `docs/decisions.md`,
  `docs/tui.md`, `docs/dashboards.md`, `docs/cli.md`

- [ ] **Step 1: Docs**

In `docs/rules/cli-ux.md`, replace:

```markdown
## All color is semantic, and the terminal is dark
```

with:

```markdown
## All color is semantic, in four palettes
```

In `docs/rules/cli-ux.md`, replace:

```markdown
`good`, `attention`. They live in `src/theme.rs`, and that is the only file
allowed to know what a role looks like. Style by meaning (a failure is `error`,
```

with:

```markdown
`good`, `attention`. The first nine look the way `avandar-tui-kit` draws them in
every app that uses it. The others are this tool's own, they live in
`src/theme.rs`, and that is the only file allowed to say what a role looks
like. Style by meaning (a failure is `error`,
```

In `docs/rules/cli-ux.md`, replace:

```markdown
Terminals do not reliably report whether they are light or dark, so the palette
assumes **dark** and uses the bright half of the ANSI palette. A dark
foreground on a dark background is unreadable, and a test in `src/theme.rs`
fails if a tone drifts out of that range. Each stream emits colour only when that stream is a terminal and `NO_COLOR` is
unset. The stdout palette is independent of the prompt palette on stderr, so
piped output is always plain text. Small emoji headings accompany terminal
```

with:

```markdown
There are four palettes: for a dark background, for a light one, for one that is
not known, and for no color. A new role gets a value in all four, and tests in
`src/theme.rs` hold them to the same rules: nothing dark on dark, nothing pale
on light, nothing about a baby in red. Nothing asks the terminal what its
background is yet, so today every screen uses the **dark** palette.

`NO_COLOR`, set to anything but an empty value, removes every color from a
full-screen view too. Bold, dim, underlined and reversed text stay there,
because that is how the row under the cursor shows. A printed line has escape
codes only when its stream is a terminal and `NO_COLOR` is unset or empty. The
stdout palette is independent of the prompt palette on stderr, so piped output
is always plain text. Small emoji headings accompany terminal
```

In `docs/architecture.md`, replace:

```markdown
├── theme.rs         semantic colours
```

with:

```markdown
├── theme.rs         what every role looks like, in four palettes
├── theme/sgr.rs     a style as the escape codes of a printed line, and back
```

In `docs/architecture.md`, replace:

```markdown
| `avandar-tui-kit` (`term`, `widgets`) | Taking the terminal and giving it back, after a crash too, and waiting for a key or a whole paste. Measuring, cutting and wrapping text in terminal cells. Pinned to one commit. |
```

with:

```markdown
| `avandar-tui-kit` (`term`, `widgets`) | Taking the terminal and giving it back, after a crash too, and waiting for a key or a whole paste. Measuring, cutting and wrapping text in terminal cells. The palettes, and the look of the eleven roles every app has. Pinned to one commit. |
```

In `docs/decisions.md`, replace:

```markdown
**Revisit when.** The terminals people use agree on the width of joined emoji.
```

with:

```markdown
**Revisit when.** The terminals people use agree on the width of joined emoji.

## The generic roles look the way the toolkit draws them

**Decision.** The eleven roles that any terminal app has (headings, values,
hints, the selected row and the like) take their style from
`avandar-tui-kit`. The others are about a baby's day and stay in
`src/theme.rs`. Every role has a value for a dark background, a light one, an
unknown one, and no color. One function makes the theme, and it is the only
place that puts this tool's two own looks back: the selected row in bold bright
white and a warning in bold bright yellow, both on a dark background only.

**Why.** A bright white heading cannot be read on a white terminal, and the
full-screen views ignored `NO_COLOR` altogether. Both need a second set of
values for every role, and the generic half of them is the same in every app.

**Consequences.** On a dark terminal nothing changes. With `NO_COLOR` the
full-screen views show the selected row reversed, today underlined, and hints
dim. A `NO_COLOR` that is set to an empty value now counts as unset, and any
other value turns color off, `0` too, which is what the convention says. A
printed line under `NO_COLOR` is plain text, as before, and so is a line in a
pipe whatever the variable says. The terminal is not asked for its background
yet, so the light palettes are tested and not used.

**Revisit when.** The terminal is asked. A person with a light background then
sees the light palette for the first time.
```

In `docs/tui.md`, replace:

```markdown
Colours come from `src/theme.rs` through one function, so this screen and every
other one agree on what a heading looks like. Everything in
```

with:

```markdown
Colours come from the one theme in `App`, made by `src/theme.rs`, so this screen
and every other one agree on what a heading looks like. With `NO_COLOR` that
theme has no colour in it and the selected row is reversed. Everything in
```

In `docs/dashboards.md`, replace:

```markdown
Colours come from `src/theme.rs` through one function, so the dashboard and the
one-shot commands agree on what a heading looks like, and there is still
exactly one file that decides what a role means. They are indexed rather than
RGB, so the dashboard inherits the palette the person has chosen for their
terminal.
```

with:

```markdown
Colours come from one theme, made by `src/theme.rs`, so the dashboard and the
one-shot commands agree on what a heading looks like, and there is still
exactly one file that decides what a role means. They are named rather than
RGB, so the dashboard inherits the palette the person has chosen for their
terminal. With `NO_COLOR` there are none: a bar is its own block glyph, and the
average is a dotted row with its number beside it.
```

In `docs/cli.md`, replace:

```markdown
tables or emoji. Each stream decides independently whether it can use colour, so
```

with:

```markdown
tables or emoji, in the shell and the dashboards too, where the selected row is
then reversed. Each stream decides independently whether it can use colour, so
```

- [ ] **Step 2: Checks**

Run:

```sh
export RUSTUP_TOOLCHAIN=1.95.0
just check
cargo test --locked
python3 tests/support/interactive_pty.py --scenario all
python3 tests/support/piped_output.py "$BEFORE/huckleberry-cli" target/debug/huckleberry-cli
grep -rnE "[^a-z]Color::[A-Z]" src | grep -v "^src/theme"
```

Expected: everything passes, with 1,479 tests in all. The journeys end in
`PTY checks passed` and the comparison in `158 outputs compared, 0 different`.
The last command prints two lines, both in the tests of `src/tui/draw/mod.rs`:
`src/theme.rs` is the only file that picks a color. Fix what they report, then
run all of them again.

- [ ] **Step 3: Commit and push**

```sh
git add docs
git commit -m "docs: say what the four palettes are for"
git push -u origin HEAD
rm -r "$BEFORE"
```

The app has no checks that run on a branch, so step 2 is what counts. Landing
means that `feat/toolkit` holds these commits. The app's `main` does not move
and nothing is published. How the light and the unknown palette read is judged
on the release checklist, after `m4-huckleberry-background` turns them on.
