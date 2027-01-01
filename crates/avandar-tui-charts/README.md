# avandar-tui-charts

Text charts for [ratatui](https://ratatui.rs) apps: labelled bars, sparklines,
timeline stripes, and daily columns with an average across them. Every chart is
laid out as rows of ratatui `Line`s, so the same chart goes to a panel, to an
inline prompt or to a pipe.

It has no default features and never touches the terminal. It needs Rust 1.88,
ratatui 0.30, and the styles of `avandar-tui-widgets`.

## When ratatui's own widgets are enough

An app that only fills panels often needs nothing from here:

| ratatui widget | What it covers | What this crate adds |
| --- | --- | --- |
| `Sparkline` | One row or more, scaled from zero | The same as text, for output that is not a screen |
| `BarChart` | Vertical and horizontal bars, grouped | Rows to print, an average line, missing periods |

## An example

```rust
use avandar_tui_charts::{BarChart, BarChartSettings, BarRow};
use avandar_tui_widgets::style::{
    theme::{Palette, Theme},
    width::WidthLimit,
};

let mut settings = BarChartSettings::default();
settings.bar_width = 8;
let chart = BarChart::new([
    BarRow::new("Mon", Some(6.0), "6 pages"),
    BarRow::new("Tue", Some(12.0), "12 pages"),
    BarRow::new("Wed", None, "not recorded").with_note("\nsee log"),
])
.with_settings(settings);

// On a screen: `chart.to_widget(&theme)` in a frame. In a pipe: its rows.
let theme = Theme::from_palette(Palette::NoColor);
let rows: Vec<String> = chart
    .to_lines(WidthLimit::Natural, &theme)
    .iter()
    .map(|line| line.spans.iter().map(|span| &*span.content).collect())
    .collect();
assert_eq!(rows[0], "Mon      6 pages ████");
assert_eq!(rows[1], "Tue     12 pages ████████");
assert!(rows[2].ends_with("\nsee log"));
```

## What every part promises

- Every scale starts at zero. A missing value is a gap or a dash, never a zero.
  A value that is not finite is a missing one.
- A chart stays inside the size it is given, down to nothing. `fit` says why a
  chart of a fixed size cannot draw, and the app writes the message.
- Averages and marks have a cue besides color: a dot, a symbol, a number.
- The app passes numbers, labels and finished text. The crate knows no units,
  dates or metrics, and writes no words.
- On a screen, text that terminals disagree about is rewritten to what they all
  draw alike. With `WidthLimit::Natural`, for a file or a pipe, it stays byte
  for byte as the app wrote it, except that a ruler label ends where its strip
  ends.

Colors come from a `Theme` of `avandar-tui-widgets`. Where an app has a role of
its own, it passes a style: every `Paint` is one or the other.
