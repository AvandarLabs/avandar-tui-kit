# Recipes

Things a terminal app often shows that need no part of their own: each is a few
lines around ratatui and this crate, and all of the wording is the app's. Every
example compiles and runs as a test.

| Recipe | Shows |
| --- | --- |
| [Big facts](#big-facts) | One line per fact: a label, a value, a note |
| [Table above a sparkline](#table-above-a-sparkline) | ratatui's own widgets in one panel |
| [Numbered log](#numbered-log) | A scrolled list of lines with numbers |
| [Table with a chart](#table-with-a-chart) | A browsed table above a chart of its selected column |
| [Trend report](#trend-report) | Bars, an average and a sparkline for a file or a pipe |
| [Version modal](#version-modal) | A small centered box over the app |

## Big facts

A few numbers at the top of a page. The label and the value are padded, so the
notes line up, and the value is bold as well as colored. The label width must
exceed the longest label, because `pad_to_width` never cuts.

```rust
use avandar_tui_charts::pad_to_width;
use avandar_tui_widgets::style::{
    fit::truncate_line,
    theme::{Role, Theme},
    width::{cell_width, text_to_portable},
};
use ratatui::{layout::HorizontalAlignment, style::Stylize, text::{Line, Span}};

fn write_fact(label: &str, value: &str, note: &str, width: u16, theme: &Theme) -> Line<'static> {
    // Measured as it will be drawn, so a tab or an emoji cannot shift a column.
    let label = pad_to_width(&text_to_portable(label), 14, HorizontalAlignment::Left);
    let value = pad_to_width(&text_to_portable(value), 16, HorizontalAlignment::Left);
    let line = Line::default().spans([
        Span::styled(label, theme.style(Role::Accent)),
        Span::styled(value, theme.style(Role::Value)).bold(),
        Span::styled(note.to_owned(), theme.style(Role::Muted)),
    ]);
    truncate_line(&line, usize::from(width))
}

let theme = Theme::from_background(None, false);
let line = write_fact("Longest walk", "12.4 km", "on a Sunday", 40, &theme);
assert_eq!(line.to_string(), "Longest walk  12.4 km         on a Sund…");
// A tab or an emoji selector does not move the note's neighbors.
for label in ["A", "A\tB", "\u{2764}\u{FE0F}"] {
    for value in ["1", "1\t2", "\u{2764}\u{FE0F}"] {
        let text = write_fact(label, value, "|", 40, &theme).to_string();
        let before_note = text.split('|').next().unwrap_or_default();
        assert_eq!(cell_width(before_note), 30, "{text:?}");
    }
}
```

## Table above a sparkline

A panel that is only ever a panel needs nothing from this crate: ratatui's
`Table` and `Sparkline` do it. Take `build_sparkline` instead when the same
series is also printed, or stands inside a line of text.

```rust
use ratatui::{
    Frame, Terminal,
    backend::TestBackend,
    layout::{Constraint, Layout, Rect},
    widgets::{Block, Row, Sparkline, Table},
};

fn draw_walks(frame: &mut Frame, area: Rect, walks: &[(&str, u64)]) {
    let areas = Layout::vertical([Constraint::Min(6), Constraint::Length(3)]).split(area);
    let rows = walks.iter().map(|(day, km)| Row::new([(*day).to_owned(), km.to_string()]));
    let widths = [Constraint::Length(12), Constraint::Length(6)];
    let table = Table::new(rows, widths).header(Row::new(["Day", "km"]));
    frame.render_widget(table.block(Block::bordered().title("Walks")), areas[0]);
    let kilometers = walks.iter().map(|(_, km)| *km);
    let sparkline = Sparkline::default().data(kilometers);
    frame.render_widget(sparkline.block(Block::bordered().title("Trend")), areas[1]);
}

let mut terminal = Terminal::new(TestBackend::new(30, 12)).unwrap();
terminal.draw(|frame| draw_walks(frame, frame.area(), &[("Mon", 3), ("Tue", 8)])).unwrap();
let screen = terminal.backend().to_string();
assert!(screen.contains("Tue") && screen.contains('█'), "{screen}");
```

## Numbered log

The lines from the scroll offset on, numbered from 1. The title says where the
reader is, and an empty log says that it is empty.

```rust
use avandar_tui_widgets::style::{
    fit::truncate_line,
    theme::{Role, Theme},
};
use ratatui::{layout::Size, text::{Line, Span}};

/// The title of the panel, and the lines inside it.
fn write_log(entries: &[String], first: usize, size: Size, theme: &Theme) -> (String, Vec<Line<'static>>) {
    if entries.is_empty() {
        let empty = Span::styled("No walks yet.", theme.style(Role::Muted));
        let line = truncate_line(&Line::default().spans([empty]), usize::from(size.width));
        let lines = std::iter::once(line).take(usize::from(size.height));
        return ("Log".to_owned(), lines.collect());
    }
    let first = first.min(entries.len() - 1);
    let title = format!("Log: {} of {}", first + 1, entries.len());
    let shown = entries.iter().enumerate().skip(first).take(usize::from(size.height));
    let lines = shown.map(|(index, entry)| {
        let line = Line::default().spans([
            Span::styled(format!("{:>4} ", index + 1), theme.style(Role::Faint)),
            Span::styled(entry.clone(), theme.style(Role::Value)),
        ]);
        truncate_line(&line, usize::from(size.width))
    });
    (title, lines.collect())
}

let theme = Theme::from_background(None, false);
let entries: Vec<String> = (1..=12).map(|km| format!("walked {km} km")).collect();
let (title, lines) = write_log(&entries, 9, Size::new(30, 2), &theme);
assert_eq!(title, "Log: 10 of 12");
assert_eq!(lines[0].to_string(), "  10 walked 10 km");
assert_eq!(write_log(&[], 9, Size::new(30, 2), &theme).1[0].to_string(), "No walks yet.");
assert_eq!(write_log(&[], 0, Size::new(8, 2), &theme).1[0].to_string(), "No walk…");
assert!(write_log(&[], 0, Size::new(0, 2), &theme).1[0].to_string().is_empty());
assert!(write_log(&[], 0, Size::new(30, 0), &theme).1.is_empty());
```

## Table with a chart

A table to browse, and below it a chart of the column the reader is on. The
table takes the rows it needs, and the chart the rest. The app keeps the
numbers: the table only has their text.

```rust
use avandar_tui_charts::{
    ChartFit, ColumnChart, DataTable, DataTableState, TableColumn, TableRow, number_to_text,
    split_table_and_chart,
};
use avandar_tui_widgets::style::{fit::truncate_line, theme::Theme};
use ratatui::{layout::Size, text::Line};

/// One heading row, no notes, and `days` with the kilometers and the hours.
fn draw_walks(
    days: &[(&str, [Option<f64>; 2])],
    state: &mut DataTableState,
    size: Size,
    theme: &Theme,
) -> Vec<Line<'static>> {
    let columns = ["km", "hours"].map(|heading| TableColumn::new(heading, 5));
    let rows = days.iter().map(|(day, values)| {
        let cells = values.map(|value| value.map(|value| number_to_text(Some(value), 1)));
        TableRow::new(*day, cells.into())
    });
    let table = DataTable::new(columns.into(), rows.collect()).with_label_column("Day", 4);

    let split = split_table_and_chart(size.height, 1, days.len());
    let table_size = Size::new(size.width, 1 + split.num_body_rows);
    state.record_size(&table, table_size);
    let mut lines = table.browse(state).to_lines(table_size, theme);

    let column = state.selected_column(&table).unwrap_or_default();
    let chart = ColumnChart::new(days.iter().map(|(_, values)| values[column]));
    let chart_size = Size::new(size.width, split.num_chart_rows);
    lines.extend((0..split.num_gap_rows).map(|_| Line::default()));
    // A message stays inside the chart's place, which may have no rows.
    let write_note = |text: &'static str| {
        let line = truncate_line(&Line::raw(text), usize::from(chart_size.width));
        std::iter::once(line).take(usize::from(chart_size.height)).collect()
    };
    lines.extend(match chart.fit(chart_size) {
        ChartFit::Fits => chart.to_lines(chart_size, theme),
        ChartFit::NoData => write_note("No numbers in this column."),
        ChartFit::TooSmall => write_note("No room for the chart."),
        _ => write_note("No chart for this column."),
    });
    lines.truncate(usize::from(size.height));
    lines
}

let theme = Theme::from_background(None, false);
let days = [("Mon", [Some(3.0), Some(1.0)]), ("Tue", [Some(12.0), None])];
let lines = draw_walks(&days, &mut DataTableState::new(), Size::new(40, 12), &theme);
assert_eq!(lines.len(), 12);
assert_eq!(lines[1].to_string(), "Mon  │   [3.0]      1.0");
for height in 0..=12 {
    let size = Size::new(40, height);
    let lines = draw_walks(&days, &mut DataTableState::new(), size, &theme);
    assert!(lines.len() <= usize::from(height), "{height}: {}", lines.len());
}
// Neither does a message in the chart's place.
for days in [&days[..], &[("Mon", [None, None])]] {
    for width in 0..=30 {
        for height in 0..=12 {
            let size = Size::new(width, height);
            let lines = draw_walks(days, &mut DataTableState::new(), size, &theme);
            assert!(lines.len() <= usize::from(height), "{width} by {height}");
            assert!(lines.iter().all(|line| line.width() <= usize::from(width)), "{width}: {lines:?}");
        }
    }
}
```

## Trend report

What a command prints to a file or a pipe. `WidthLimit::Natural` cuts nothing
and passes the app's text through unchanged, so use it only there. For output to
a terminal, pass `WidthLimit::Cells(width)` instead. The sparkline follows the
9 cells of `Trend:   `, so its limit is `WidthLimit::Cells(width - 9)`, with
`saturating_sub` for a very narrow terminal.

```rust
use avandar_tui_charts::{BarChart, BarRow, build_sparkline, number_to_text};
use avandar_tui_widgets::style::{
    theme::{Palette, Theme},
    width::WidthLimit,
};

fn write_report(days: &[(&str, Option<f64>)]) -> String {
    let values: Vec<_> = days.iter().map(|(_, km)| *km).collect();
    let bars = days.iter().map(|(day, km)| BarRow::new(*day, *km, number_to_text(*km, 1)));
    let theme = Theme::from_palette(Palette::NoColor);
    let chart = BarChart::new(bars).to_lines(WidthLimit::Natural, &theme);
    let mut rows: Vec<String> = chart
        .iter()
        .map(|line| line.spans.iter().map(|span| span.content.as_ref()).collect())
        .collect();

    let walked: Vec<f64> = values.iter().copied().flatten().filter(|km| km.is_finite()).collect();
    let num_days = u32::try_from(walked.len()).unwrap_or(u32::MAX);
    let average = (num_days > 0).then(|| walked.iter().sum::<f64>() / f64::from(num_days));
    rows.push(format!("Average: {} km", number_to_text(average, 1)));
    rows.push(format!("Trend:   {}", build_sparkline(&values, WidthLimit::Natural)));
    rows.join("\n")
}

let report = write_report(&[("Mon", Some(3.0)), ("Tue", None), ("Wed", Some(6.0))]);
assert!(report.ends_with("Average: 4.5 km\nTrend:   ▅ █"), "{report}");
let report = write_report(&[("Mon", Some(3.0)), ("Tue", Some(f64::NAN)), ("Wed", Some(6.0))]);
assert!(report.contains("Average: 4.5 km"), "{report}");
assert!(write_report(&[("Mon\nTue", Some(3.0))]).contains("Mon\nTue"));
```

## Version modal

A box of at most 64 by 12, centered and never larger than the terminal. `Clear`
removes what is behind it. The status is a word as well as a color, and the one
button is drawn as selected.

```rust
use avandar_tui_widgets::style::theme::{Role, Theme};
use ratatui::{
    Frame, Terminal,
    backend::TestBackend,
    layout::{HorizontalAlignment, Rect},
    text::{Line, Span},
    widgets::{Block, Clear, Paragraph},
};

struct Versions<'a> {
    installed: &'a str,
    latest: &'a str,
    is_current: bool,
    reason: &'a str,
}

/// The middle of `screen`, at most `width` by `height`.
fn center(screen: Rect, width: u16, height: u16) -> Rect {
    let (width, height) = (width.min(screen.width), height.min(screen.height));
    let x = screen.x + (screen.width - width) / 2;
    let y = screen.y + (screen.height - height) / 2;
    Rect::new(x, y, width, height)
}

fn draw_versions(frame: &mut Frame, versions: &Versions<'_>, theme: &Theme) {
    let area = center(frame.area(), 64, 12);
    let (status, role) = if versions.is_current {
        ("up to date", Role::Success)
    } else {
        ("update available", Role::Warning)
    };
    let write = |text: String, role| Line::from(Span::styled(text, theme.style(role)));
    let lines = vec![
        Line::default(),
        write(format!("Installed: {}", versions.installed), Role::Value),
        write(format!("Latest:    {}", versions.latest), Role::Value),
        write(status.to_owned(), role),
        write(versions.reason.to_owned(), Role::Muted),
        Line::default(),
        write(" Close ".to_owned(), Role::Selected),
    ];
    let block = Block::bordered().title("Version").border_style(theme.style(Role::Accent));
    frame.render_widget(Clear, area);
    let text = Paragraph::new(lines).alignment(HorizontalAlignment::Center);
    frame.render_widget(text.block(block), area);
}

let versions = Versions { installed: "1.2.0", latest: "1.3.0", is_current: false, reason: "" };
let theme = Theme::from_background(None, false);
for (width, height) in [(80, 24), (20, 5), (1, 1)] {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|frame| draw_versions(frame, &versions, &theme)).unwrap();
    let screen = terminal.backend().to_string();
    assert!(width < 80 || screen.contains("update available"), "{screen}");
}
```
