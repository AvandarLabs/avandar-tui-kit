mod app_text;
mod counts;
mod edges;

use ratatui::{
    style::{Color, Modifier, Style, Stylize as _},
    text::Line,
};

use super::*;
use crate::{PaneCell, PaneScreen};

fn emulator(columns: u16, rows: u16) -> Emulator {
    Emulator::new(Size::new(columns, rows), 100)
}

fn fed(columns: u16, rows: u16, output: &str) -> Emulator {
    let mut emulator = emulator(columns, rows);
    emulator.feed(output.as_bytes());
    emulator
}

fn wrapped_rows(emulator: &Emulator) -> Vec<u16> {
    let view = emulator.view();
    (0..view.size().height)
        .filter(|row| view.is_row_wrapped(*row))
        .collect()
}

#[test]
fn output_becomes_cells_with_text_style_and_columns() {
    let emulator = fed(10, 2, "a\x1b[1;4;31;48;2;1;2;3m中\x1b[0m");
    let view = emulator.view();

    let style = Style::new()
        .fg(Color::Indexed(1))
        .bg(Color::Rgb(1, 2, 3))
        .add_modifier(Modifier::BOLD | Modifier::UNDERLINED);
    assert_eq!(view.cell(0, 0), Some(PaneCell::new("a", Style::new(), 1)));
    assert_eq!(view.cell(1, 0), Some(PaneCell::new("中", style, 2)));
    assert_eq!(view.cell(2, 0).map(|cell| cell.columns), Some(0));
    assert_eq!(view.cell(3, 0), Some(PaneCell::new("", Style::new(), 1)));
    assert_eq!(view.cell(10, 0), None);
    assert_eq!(view.cell(0, 2), None);
}

#[test]
fn text_is_one_line_per_row_without_trailing_blanks() {
    let emulator = fed(5, 4, "ab  \r\n\r\n中cdef");

    assert_eq!(emulator.view().text(), "ab\n\n中cde\nf");
}

#[test]
fn a_read_cut_anywhere_draws_the_same_screen_and_asks_once() {
    let output = "a中\x1b[31mb\x1b]0;title\x07é\x1b[2;3H👨\u{200d}👩x\x1b[6n";
    let whole = fed(6, 4, output);

    for cut in 0..=output.len() {
        let mut cut_emulator = emulator(6, 4);
        let (first, second) = output.as_bytes().split_at(cut);
        let mut asked = cut_emulator.feed(first);
        asked.extend(cut_emulator.feed(second));

        assert_eq!(cut_emulator.view().text(), whole.view().text(), "at {cut}");
        assert_eq!(
            cut_emulator.parser.screen().state_formatted(),
            whole.parser.screen().state_formatted(),
            "at {cut}"
        );
        assert_eq!(asked.len(), 1, "at {cut}");
    }
}

#[test]
fn a_question_carries_the_cursor_of_its_own_moment() {
    let mut emulator = emulator(5, 3);

    let asked = emulator.feed(b"ab\x1b[6n\x1b[3;1H\x1b[6nabcde\x1b[6n");
    let cursors: Vec<_> = asked.iter().map(|asked| asked.cursor).collect();

    assert_eq!(
        cursors,
        [
            Position::new(2, 0),
            Position::new(0, 2),
            // The cursor waits beyond the last column, and is reported in it.
            Position::new(4, 2),
        ]
    );
}

#[test]
fn modes_follow_what_the_child_asks_for() {
    let mut emulator = emulator(5, 2);
    assert_eq!(emulator.modes(), PaneModes::default());

    emulator.feed(b"\x1b[?1h\x1b[?2004h");
    assert!(emulator.modes().is_application_cursor);
    assert!(emulator.modes().is_bracketed_paste);

    emulator.feed(b"\x1b[?1l\x1b[?2004l");
    assert_eq!(emulator.modes(), PaneModes::default());
}

#[test]
fn the_cursor_is_none_when_hidden_or_scrolled_out_of_view() {
    let mut emulator = fed(5, 2, "1\r\n2\r\n3\r\n4");
    assert_eq!(emulator.view().cursor(), Some(Position::new(1, 1)));

    emulator.scroll_by(-1);
    assert_eq!(emulator.view().cursor(), None);
    emulator.scroll_to_end();
    emulator.feed(b"\x1b[1;1H");
    emulator.scroll_by(-1);
    assert_eq!(emulator.view().cursor(), Some(Position::new(0, 1)));

    emulator.feed(b"\x1b[?25l");
    assert_eq!(emulator.view().cursor(), None);
}

#[test]
fn the_view_stays_put_while_output_arrives() {
    let mut emulator = fed(5, 2, "1\r\n2\r\n3\r\n4");

    assert_eq!(emulator.scroll_by(-1), -1);
    assert_eq!(emulator.view().text(), "2\n3");
    emulator.feed(b"\r\n5\r\n6");

    assert_eq!(emulator.view().text(), "2\n3");
    assert_eq!(emulator.view().rows_above_end(), 3);
    assert_eq!(emulator.live_text(), "5\n6");
    assert_eq!(emulator.view().text(), "2\n3");
}

#[test]
fn scrolling_reports_the_rows_moved_and_stops_at_both_ends() {
    let mut emulator = fed(5, 2, "1\r\n2\r\n3\r\n4");

    assert_eq!(emulator.scroll_by(-10), -2);
    assert_eq!(emulator.scroll_by(-1), 0);
    assert_eq!(emulator.scroll_by(1), 1);
    assert_eq!(emulator.scroll_by(i32::MAX), 1);
    emulator.scroll_to_start();
    assert_eq!(emulator.view().rows_above_end(), 2);
    assert_eq!(emulator.scroll_by(i32::MIN), 0);

    emulator.feed(b"\x1b[?1049h");
    assert!(emulator.view().is_alternate());
    assert_eq!(emulator.scroll_by(-1), 0);
}

#[test]
fn a_row_is_marked_as_wrapped_where_a_wide_character_did_not_fit() {
    let emulator = fed(6, 3, "abc中文字z");
    let view = emulator.view();

    assert_eq!(wrapped_rows(&emulator), [0]);
    assert_eq!(view.text(), "abc中\n文字z");
    assert_eq!(view.cell(5, 0).map(|cell| cell.text), Some(""));
}

#[test]
fn a_wrap_is_marked_while_the_user_reads_the_history() {
    let mut emulator = fed(6, 2, "1\r\n2\r\n3\r\nabcde");
    emulator.scroll_by(-1);

    emulator.feed("中".as_bytes());
    emulator.scroll_to_end();

    assert_eq!(emulator.view().text(), "abcde\n中");
    assert_eq!(wrapped_rows(&emulator), [0]);
}

#[test]
fn a_filled_last_column_needs_no_filler() {
    let moved_back = fed(4, 2, "abcd\x1b[1;4H中");

    assert_eq!(moved_back.view().text(), "abcd\n中");
    assert_eq!(wrapped_rows(&moved_back), [0]);
}

#[test]
fn no_text_ever_holds_a_filler() {
    let mut emulator = fed(6, 2, "a\u{10fffe}b\r\nabcde中\r\nabcde中");
    emulator.scroll_to_start();
    let from_start = emulator.view().text();
    emulator.scroll_to_end();

    assert!(!from_start.contains(FILLER));
    assert!(!emulator.live_text().contains(FILLER));
    assert_eq!(from_start, "ab\nabcde");
}

#[test]
fn app_text_goes_below_everything_and_keeps_the_childs_style() {
    let mut emulator = fed(10, 5, "one\r\ntwo\x1b[31m\x1b[1;2H");

    emulator.write_app_text(&Text::from(Line::from("app").bold()));
    emulator.feed(b"x");

    assert_eq!(emulator.view().text(), "one\ntwo\napp\nx");
    let style_at = |row| {
        emulator
            .view()
            .cell(0, row)
            .map(|cell| (cell.style.fg, cell.style.add_modifier))
    };
    assert_eq!(style_at(2), Some((None, Modifier::BOLD)));
    assert_eq!(
        style_at(3),
        Some((Some(Color::Indexed(1)), Modifier::empty()))
    );
}

#[test]
fn app_text_scrolls_a_full_screen_and_starts_at_the_top_of_an_empty_one() {
    let mut full = fed(5, 2, "1\r\n2");
    full.write_app_text(&Text::from("app"));
    assert_eq!(full.view().text(), "app");
    full.scroll_to_start();
    assert_eq!(full.view().text(), "1\n2");

    let mut empty = emulator(5, 2);
    empty.write_app_text(&Text::from("app"));
    assert_eq!(empty.view().text(), "app");
}

#[test]
fn app_text_and_a_new_size_never_land_inside_a_sequence_or_a_character() {
    let output = "a\x1b[31mé\x1b]0;t\x07b";

    for cut in 0..=output.len() {
        let mut emulator = emulator(10, 6);
        let (first, second) = output.as_bytes().split_at(cut);
        emulator.feed(first);
        emulator.write_app_text(&Text::from("app"));
        emulator.resize(Size::new(9, 6));
        emulator.feed(second);

        let text = emulator.view().text();
        assert_eq!(text.replace("app", "").replace('\n', ""), "aéb", "at {cut}");
    }
}

#[test]
fn a_new_child_continues_below_with_nothing_left_of_the_modes() {
    let mut emulator = fed(
        10,
        6,
        "old\x1b[?1h\x1b[?2004h\x1b[?1003h\x1b[?25l\x1b[31m\x1b[2;3r\x1b[?6h\x1b[3",
    );

    emulator.start_child();
    emulator.feed(b"mnew");

    let view = emulator.view();
    assert_eq!(view.text(), "old\nmnew");
    assert_eq!(emulator.modes(), PaneModes::default());
    assert_eq!(view.cell(0, 1).map(|cell| cell.style), Some(Style::new()));
    assert_eq!(view.cursor(), Some(Position::new(4, 1)));
    assert_eq!(
        emulator.parser.screen().mouse_protocol_mode(),
        vt100::MouseProtocolMode::None
    );
    assert_eq!(emulator.scroll_region(), (0, 5));
    // Only a left-over origin mode would put this below the first row.
    emulator.feed(b"\x1b[2;3r\x1b[1;1H");
    assert_eq!(emulator.view().cursor(), Some(Position::new(0, 0)));
}

#[test]
fn a_new_child_leaves_the_alternate_screen_and_keeps_the_history() {
    let mut emulator = fed(10, 2, "1\r\n2\r\n3\x1b[?1049hfull");
    emulator.scroll_by(-5);

    emulator.start_child();
    emulator.feed(b"new");

    assert!(!emulator.view().is_alternate());
    assert_eq!(emulator.view().text(), "3\nnew");
    emulator.scroll_to_start();
    assert_eq!(emulator.view().text(), "1\n2");
}

#[test]
fn a_new_child_cannot_go_back_to_a_cursor_the_old_one_saved() {
    let mut emulator = fed(10, 4, "\x1b[1;5H\x1b7\x1b[1;1Hold");

    emulator.start_child();
    emulator.feed(b"\x1b8new");

    assert_eq!(emulator.view().text(), "old\nnew");
}

#[test]
fn the_scanner_knows_which_characters_the_emulator_gives_two_cells() {
    let mut emulator = emulator(8, 2);
    let characters = ('\u{a0}'..='\u{33ff}').chain('\u{a000}'..='\u{1fbff}');
    for character in characters {
        let pieces = OutputScanner::default().scan(character.to_string().as_bytes());
        let is_wide = pieces.contains(&Piece::WideCharacter(character));

        emulator.feed(format!("\x1b[H\x1b[2K{character}").as_bytes());

        let columns = emulator.view().cell(0, 0).map(|cell| cell.columns);
        assert_eq!(columns, Some(if is_wide { 2 } else { 1 }), "{character:?}");
    }
}

/// Repeatable numbers, so a failure can be run again.
struct Numbers(u64);

impl Numbers {
    fn next_below(&mut self, limit: u16) -> u16 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        u16::try_from(self.0 % u64::from(limit)).unwrap_or(0)
    }

    fn next_of<T: Copy>(&mut self, choices: &[T]) -> T {
        let num_choices = u16::try_from(choices.len()).expect("few choices");
        choices[usize::from(self.next_below(num_choices))]
    }

    fn next_size(&mut self) -> Size {
        Size::new(self.next_below(12), self.next_below(12))
    }

    fn next_output(&mut self) -> Vec<u8> {
        match self.next_below(4) {
            0 => self
                .next_of(&[
                    "a",
                    "中",
                    "👨\u{200d}👩",
                    "e\u{301}",
                    "\r\n",
                    "\t",
                    "\x08",
                    "\x1bM",
                    "\x1bc",
                    "\x1b7",
                    "\x1b8",
                    "\u{10fffe}",
                ])
                .into(),
            1 => (0..3)
                .map(|_| self.next_of(b"\x1b[\xff\xe4\xb8;]\x07P\\"))
                .collect(),
            2 => {
                let mode = self.next_of(&[1, 6, 9, 25, 47, 1000, 1003, 1005, 1006, 1049, 2004]);
                let switch = self.next_of(&['h', 'l']);
                format!("\x1b[?{mode}{switch}").into_bytes()
            }
            _ => {
                let (mut first, second) = (self.next_below(14), self.next_below(14));
                if self.next_below(8) == 0 {
                    first = self.next_of(&[100, 999, u16::MAX]);
                }
                let end = char::from(self.next_of(b"@ABCDEFGHJKLMPSTXdmrn"));
                format!("\x1b[{first};{second}{end}").into_bytes()
            }
        }
    }
}

#[test]
fn random_output_at_small_sizes_neither_panics_nor_shows_a_filler() {
    for seed in 1..=100 {
        let mut numbers = Numbers(seed);
        let mut emulator = Emulator::new(numbers.next_size(), 5);
        for _ in 0..500 {
            match numbers.next_below(12) {
                0 => _ = emulator.resize(numbers.next_size()),
                1 => emulator.write_app_text(&Text::from("app 中")),
                2 => emulator.start_child(),
                3 => _ = emulator.scroll_by(i32::from(numbers.next_below(9)) - 4),
                _ => _ = emulator.feed(&numbers.next_output()),
            }
            assert!(!emulator.view().text().contains(FILLER));
            emulator.view().cursor();
        }
    }
}
