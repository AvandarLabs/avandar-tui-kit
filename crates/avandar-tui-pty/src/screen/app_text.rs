//! The app's own text, as output for the emulator.

use std::fmt::Write as _;

use ratatui::{
    style::{Color, Modifier, Style},
    text::Text,
};

const RESET_STYLE: &str = "\x1b[0m";

/// `text` with its styles, one row per line, ending on a new row. Without
/// control characters, so it cannot change a mode or move the cursor.
pub(super) fn text_to_output(text: &Text<'_>) -> String {
    let mut output = String::new();
    for line in &text.lines {
        let line_style = text.style.patch(line.style);
        for span in &line.spans {
            push_style(&mut output, line_style.patch(span.style));
            output.extend(
                span.content
                    .chars()
                    .filter(|character| !character.is_control()),
            );
        }
        output.push_str(RESET_STYLE);
        output.push_str("\r\n");
    }
    output
}

fn push_style(output: &mut String, style: Style) {
    let attributes = [
        (Modifier::BOLD, "1"),
        (Modifier::DIM, "2"),
        (Modifier::ITALIC, "3"),
        (Modifier::UNDERLINED, "4"),
        (Modifier::REVERSED, "7"),
    ];
    output.push_str("\x1b[0");
    for (modifier, code) in attributes {
        if style.add_modifier.contains(modifier) {
            output.push(';');
            output.push_str(code);
        }
    }
    if let Some(color) = style.fg {
        push_color(output, color, 30);
    }
    if let Some(color) = style.bg {
        push_color(output, color, 40);
    }
    output.push('m');
}

/// `base` is 30 for text and 40 for the background.
fn push_color(output: &mut String, color: Color, base: u8) {
    let index = match color {
        Color::Reset => return,
        Color::Rgb(red, green, blue) => {
            // Writing to a string cannot fail.
            let _ = write!(output, ";{};2;{red};{green};{blue}", base + 8);
            return;
        }
        Color::Black => 0,
        Color::Red => 1,
        Color::Green => 2,
        Color::Yellow => 3,
        Color::Blue => 4,
        Color::Magenta => 5,
        Color::Cyan => 6,
        Color::Gray => 7,
        Color::DarkGray => 8,
        Color::LightRed => 9,
        Color::LightGreen => 10,
        Color::LightYellow => 11,
        Color::LightBlue => 12,
        Color::LightMagenta => 13,
        Color::LightCyan => 14,
        Color::White => 15,
        Color::Indexed(index) => index,
    };
    let _ = write!(output, ";{};5;{index}", base + 8);
}

#[cfg(test)]
mod tests {
    use ratatui::{
        style::Stylize as _,
        text::{Line, Span},
    };

    use super::*;

    #[test]
    fn each_line_is_a_row_and_ends_without_a_style() {
        let text = Text::from(vec![Line::from("one"), Line::from("two")]);

        assert_eq!(
            text_to_output(&text),
            "\x1b[0mone\x1b[0m\r\n\x1b[0mtwo\x1b[0m\r\n"
        );
    }

    #[test]
    fn styles_of_the_text_the_line_and_the_span_add_up() {
        let line = Line::from(vec![Span::from("a").bold(), Span::from("b").on_red()]);
        let text = Text::from(line.italic()).cyan();

        assert_eq!(
            text_to_output(&text),
            "\x1b[0;1;3;38;5;6ma\x1b[0;3;38;5;6;48;5;1mb\x1b[0m\r\n"
        );
    }

    #[test]
    fn exact_colors_stay_exact_and_a_reset_color_is_the_default() {
        let exact = Text::from(Span::from("a").fg(Color::Rgb(1, 2, 3)).bg(Color::Reset));

        assert_eq!(text_to_output(&exact), "\x1b[0;38;2;1;2;3ma\x1b[0m\r\n");
    }

    #[test]
    fn control_characters_cannot_get_through() {
        let text = Text::from(Span::from("a\x1b[2J\u{9b}2J\tb"));

        assert_eq!(text_to_output(&text), "\x1b[0ma[2J2Jb\x1b[0m\r\n");
    }
}
