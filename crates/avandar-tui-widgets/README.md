# avandar-tui-widgets

Parts for terminal apps built with [ratatui](https://ratatui.rs) and crossterm.
It has two modules so far:

- `style`: a theme of semantic roles, one way to measure text, and wrapping,
  cutting and copying that give the same result in every terminal.
- `layout`: split panes, tabs, one modal at a time, panel borders, a status line
  and a banner.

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
The exceptions are flags, which the Windows console gives more cells, and
letters whose mark has no one-character form (`q` with an acute accent, pointed
Hebrew, Thai and Devanagari vowel signs): they stay as they are, and the
Windows console may give the mark a cell of its own. Separate-letter Hangul
and keycaps were not measured.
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

## The parts of a screen

Each part is a value your app owns. You decide which key does what, call its
methods, and draw it where you want it.

```rust
use avandar_tui_widgets::Theme;
use avandar_tui_widgets::layout::{SplitSettings, SplitState, Tab, TabsState, split_frame};
use ratatui::Frame;
use ratatui::layout::Rect;

struct App {
    theme: Theme,
    tabs: TabsState<&'static str>,
    split: SplitState,
}

fn draw(app: &mut App, frame: &mut Frame) {
    let areas = split_frame(frame.area(), 1, 1, 3);
    frame.render_widget(app.tabs.to_widget_mut(&app.theme), areas.header);
    let panes = app.split.areas(areas.body);
    draw_pane(frame, panes.primary);
    draw_pane(frame, panes.secondary);
}

fn draw_pane(_frame: &mut Frame, _area: Rect) {}

let mut app = App {
    theme: Theme::from_background(None, false),
    tabs: TabsState::new(Tab::permanent("main", "Main")),
    split: SplitState::new(SplitSettings::default().with_primary_percent(40)),
};
// Opening a tab does not take the focus from the one the person is in.
app.tabs.insert(Tab::new("notes", "notes"));
assert_eq!(app.tabs.active_id(), &"main");
```

What each module has, and what is not covered, is in the
[guide](https://github.com/AvandarLabs/avandar-tui-kit/blob/main/docs/widgets.md).

## License

MIT.
