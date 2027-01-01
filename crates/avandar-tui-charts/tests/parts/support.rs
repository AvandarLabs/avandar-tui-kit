//! What the tests of every part share.

use avandar_tui_charts::PlotPoint;
use avandar_tui_widgets::style::{
    theme::{Palette, Role, Theme},
    width::{cell_width, text_to_portable},
};
use ratatui::{
    buffer::{Buffer, Cell},
    layout::{Rect, Size},
    style::{Color, Modifier, Style},
    text::{Line, Text},
    widgets::Widget,
};

/// Texts that terminals, or a careless rewrite, would change: a joined
/// family, a skin tone, a variation selector, a zero-width space, a letter
/// and its accent, wide characters, a tab and a line break.
pub const TRICKY_TEXTS: [&str; 8] = [
    "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}",
    "\u{1F44D}\u{1F3FD}",
    "\u{2764}\u{FE0F}",
    "a\u{200B}b",
    "cafe\u{301}",
    "\u{6F22}\u{5B57}",
    "c\td",
    "e\nf",
];

/// The text of one line.
pub fn to_text(line: &Line<'_>) -> String {
    line.spans.iter().map(|span| &*span.content).collect()
}

/// The text of every line.
pub fn to_texts(lines: &[Line<'_>]) -> Vec<String> {
    lines.iter().map(to_text).collect()
}

/// Points at these `x` and `y` values.
pub fn create_points(coordinates: &[(f64, f64)]) -> Vec<PlotPoint> {
    coordinates
        .iter()
        .map(|&(x, y)| PlotPoint { x, y })
        .collect()
}

/// Each character of a line with the style it is drawn in.
pub fn to_cells(line: &Line<'_>) -> Vec<(char, Style)> {
    line.spans
        .iter()
        .flat_map(|span| span.content.chars().map(|symbol| (symbol, span.style)))
        .collect()
}

/// Every palette, plain and with an app's own look for some roles.
pub fn create_themes() -> Vec<Theme> {
    let bold = Style::new().add_modifier(Modifier::BOLD);
    [
        Palette::Dark,
        Palette::Light,
        Palette::Unknown,
        Palette::NoColor,
    ]
    .into_iter()
    .map(Theme::from_palette)
    .flat_map(|theme| {
        let changed = theme
            .with_role(Role::Value, bold.fg(Color::LightYellow))
            .with_role(Role::Muted, bold.bg(Color::Blue));
        [theme, changed]
    })
    .collect()
}

/// Checks what every part promises: its lines stay inside, neighbors with
/// equal styles share a span, and its widget draws the cells of those lines
/// and no others. Every size up to 40 by 12 with one theme, two sizes with
/// every theme.
pub fn check_part<Part: Widget>(
    to_lines: impl Fn(Size, &Theme) -> Vec<Line<'static>>,
    to_widget: impl Fn(&Theme) -> Part,
) {
    let check = |width, height, theme: &Theme| {
        let lines = to_lines(Size::new(width, height), theme);
        for line in &lines {
            check_line(line, width);
        }
        assert_same_cells(Rect::new(2, 1, width, height), lines, to_widget(theme));
    };
    let themes = create_themes();
    for width in 0..=40 {
        for height in 0..=12 {
            check(width, height, &themes[0]);
        }
    }
    for theme in &themes {
        check(40, 12, theme);
        check(23, 4, theme);
    }
    // An area that leaves the screen is clipped.
    let mut screen = Buffer::empty(Rect::new(0, 0, 10, 5));
    to_widget(&themes[0]).render(Rect::new(3, 2, 40, 12), &mut screen);
}

/// Draws `widget` over an `area` that a buffer of `width` columns cuts inside
/// a wide character, and checks that the cell left over in `edge`'s place is
/// as it was: nothing after the character moves into it.
pub fn assert_edge_untouched(widget: impl Widget, area: Size, width: u16, edge: (u16, u16)) {
    let filler = {
        let mut cell = Cell::new("#");
        cell.set_style(Style::new().fg(Color::Red).bg(Color::Green));
        cell
    };
    let mut drawn = Buffer::filled(Rect::new(0, 0, width, area.height), filler.clone());
    widget.render(Rect::new(0, 0, area.width, area.height), &mut drawn);
    assert_eq!(drawn[edge], filler);
}

fn check_line(line: &Line<'_>, width: u16) {
    let text = to_text(line);
    assert!(cell_width(&text) <= usize::from(width), "{width}: {text:?}");
    assert_eq!(text, text_to_portable(&text));
    let mut neighbors = line.spans.windows(2);
    assert!(
        neighbors.all(|pair| pair[0].style != pair[1].style),
        "{line:?}"
    );
}

fn assert_same_cells(area: Rect, lines: Vec<Line<'static>>, widget: impl Widget) {
    let mut expected = Buffer::filled(Rect::new(0, 0, 45, 15), Cell::new("#"));
    let mut drawn = expected.clone();
    Text::from(lines).render(area, &mut expected);
    widget.render(area, &mut drawn);
    assert_eq!(drawn, expected, "{area:?}");
}
