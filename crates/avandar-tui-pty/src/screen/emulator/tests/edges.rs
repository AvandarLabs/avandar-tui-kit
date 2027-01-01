use super::*;

#[test]
fn a_replacement_keeps_one_cell_at_every_byte_split() {
    let cases: &[&[u8]] = &[
        b"a\xffb",
        b"a\xe4\xb8b",
        "a\u{fffd}b".as_bytes(),
        "a\u{17d8}b".as_bytes(),
        "a\u{fdd0}b".as_bytes(),
    ];
    for bytes in cases {
        for cut in 0..=bytes.len() {
            let mut pane = emulator(8, 2);
            let (first, second) = bytes.split_at(cut);
            pane.feed(first);
            pane.feed(second);

            assert_eq!(pane.live_text(), "a\u{fffd}b", "{bytes:?} at {cut}");
            let view = pane.view();
            assert_eq!(view.text(), "a\u{fffd}b");
            assert_eq!(
                view.cell(1, 0),
                Some(PaneCell::new("\u{fffd}", Style::new(), 1))
            );
            assert_eq!(view.cell(2, 0).unwrap().text, "b");
            assert_eq!(view.cursor(), Some(Position::new(3, 0)));
            assert_eq!(
                pane.parser.screen().cell(0, 1).unwrap().contents(),
                "\u{fdd0}"
            );
        }
    }
}

#[test]
fn a_size_is_never_too_small_for_the_emulator() {
    let mut emulator = emulator(0, 0);
    assert_eq!(emulator.size(), Size::new(2, 2));

    emulator.feed("中文a".as_bytes());
    assert!(!emulator.resize(Size::new(1, 1)));
    assert!(emulator.resize(Size::new(3, 0)));
    emulator.feed("中文a".as_bytes());
    assert_eq!(emulator.size(), Size::new(3, 2));
}

#[test]
fn a_narrower_screen_empties_a_cut_wide_character_and_stays_usable() {
    for (enter, hide, show) in [
        ("", "", ""),
        ("\x1b[?47h", "", ""),
        ("\x1b[?47h", "\x1b[?47l", "\x1b[?47h"),
        ("", "\x1b[?1049h", "\x1b[?1049l"),
    ] {
        for wide in ["☰", "🫩", "ｶﾞ中"] {
            for edit in ["\x1b[K", "x", "\x1b[P", "\x1b[X"] {
                let mut pane = fed(8, 3, &format!("{enter}\x1b[1;3H{wide}{hide}"));
                let width = if wide == "ｶﾞ中" { 5 } else { 3 };
                let was_alternate = pane.view().is_alternate();
                assert!(pane.resize(Size::new(width, 3)));
                assert_eq!(pane.view().is_alternate(), was_alternate);
                pane.feed(show.as_bytes());
                assert_eq!(pane.view().cell(width - 1, 0).unwrap().text, "");
                pane.feed(format!("\x1b[1;{width}H{edit}\x1b[2;1Hok").as_bytes());
                assert!(pane.live_text().ends_with("ok"));
            }
        }
    }
}

#[test]
fn a_shrink_keeps_a_split_command_and_origin_relative_positioning() {
    for is_at_decoder in [false, true] {
        let mut pane = fed(8, 5, "ab中\x1b[2;4r\x1b[?6h\x1b[1;1H\x1b[1m");
        if is_at_decoder {
            // Exercise the decoder independently of the scanner's holdback.
            pane.parser.process(b"\x1b[3");
        } else {
            pane.feed(b"\x1b[3");
        }
        pane.resize(Size::new(3, 5));
        assert_eq!(pane.view().cursor(), Some(Position::new(0, 1)));
        if is_at_decoder {
            pane.parser.process(b"1m");
        } else {
            pane.feed(b"1m");
        }
        pane.feed(b"\x1b[2;1Hok");
        let style = Style::new()
            .fg(Color::Indexed(1))
            .add_modifier(Modifier::BOLD);
        assert_eq!(pane.view().cell(0, 2), Some(PaneCell::new("o", style, 1)));
        assert_eq!(pane.live_text(), "ab\n\nok");
    }
}

#[test]
fn a_shrink_without_a_cut_keeps_both_edges_and_saved_cursors() {
    for active in ["", "\x1b[?47l"] {
        let mut pane = fed(8, 3, "abc\x1b[1;3H\x1b7\x1b[?47hxyz\x1b[1;3H\x1b7");
        pane.feed(active.as_bytes());
        pane.resize(Size::new(3, 3));
        assert_eq!(pane.view().is_alternate(), active.is_empty());
        for (switch, expected) in [(LEAVE_ALTERNATE, "abc"), (ENTER_ALTERNATE, "xyz")] {
            pane.feed(switch);
            assert_eq!(pane.live_text(), expected);
            assert_eq!(pane.view().cursor(), Some(Position::new(2, 0)));
            pane.feed(b"\x1b[2;1H\x1b8");
            assert_eq!(pane.view().cursor(), Some(Position::new(2, 0)));
        }
    }
}

#[test]
fn a_resize_keeps_the_users_place_in_the_history() {
    let mut emulator = fed(6, 2, "1\r\n2\r\n3\r\nabc中");
    emulator.scroll_by(-1);

    emulator.resize(Size::new(4, 2));

    assert_eq!(emulator.view().rows_above_end(), 1);
    assert_eq!(emulator.view().text(), "2\n3");
    emulator.scroll_to_end();
    emulator.feed(b"\x1b[2;4H\x1b[Xx");
    assert_eq!(emulator.live_text(), "3\nabcx");
}

const FIVE_LINES: &str = "l1\r\nl2\r\nl3\r\nl4\r\nl5$";

fn history_text(emulator: &mut Emulator) -> String {
    emulator.scroll_to_start();
    let text = emulator.view().text();
    emulator.scroll_to_end();
    text
}

#[test]
fn a_lower_screen_keeps_the_cursor_row_and_sends_the_top_to_the_history() {
    for (enter, leave) in [("", ""), ("\x1b[?1049h", "\x1b[?1049l")] {
        let mut pane = fed(10, 5, &format!("{FIVE_LINES}{enter}"));

        pane.resize(Size::new(10, 3));
        pane.feed(format!("{leave}x").as_bytes());

        assert_eq!(pane.live_text(), "l3\nl4\nl5$x");
        assert_eq!(history_text(&mut pane), "l1\nl2\nl3");
        pane.resize(Size::new(10, 5));
        assert_eq!(pane.live_text(), "l3\nl4\nl5$x");
        assert_eq!(history_text(&mut pane), "l1\nl2\nl3\nl4\nl5$x");
    }
}

#[test]
fn a_lower_alternate_screen_keeps_the_cursor_row_without_history() {
    for hidden in ["", "\x1b[?47l"] {
        let mut pane = fed(10, 5, &format!("\x1b[?47h{FIVE_LINES}{hidden}"));

        pane.resize(Size::new(10, 3));
        pane.feed(ENTER_ALTERNATE);

        assert_eq!(pane.live_text(), "l3\nl4\nl5$");
        assert_eq!(pane.view().cursor(), Some(Position::new(3, 2)));
        assert_eq!(history_text(&mut pane), "l3\nl4\nl5$");
    }
}

#[test]
fn a_lower_screen_keeps_the_users_place_in_the_history() {
    let mut pane = fed(10, 5, &format!("a\r\nb\r\nc\r\n{FIVE_LINES}"));
    pane.scroll_by(-2);
    assert_eq!(pane.view().text(), "b\nc\nl1\nl2\nl3");

    pane.resize(Size::new(10, 3));

    assert_eq!(pane.view().text(), "b\nc\nl1");
    assert_eq!(pane.view().rows_above_end(), 4);
    assert_eq!(pane.live_text(), "l3\nl4\nl5$");
}

#[test]
fn a_lower_screen_leaves_the_top_alone_when_the_cursor_fits() {
    let mut pane = fed(10, 5, "a\r\nb\r\n\n\nlow\x1b[2;2H");

    pane.resize(Size::new(10, 3));

    assert_eq!(pane.live_text(), "a\nb");
    assert_eq!(pane.view().cursor(), Some(Position::new(1, 1)));
    assert_eq!(history_text(&mut pane), "a\nb");
}

#[test]
fn a_lower_screen_keeps_the_childs_region_modes_and_partial_command() {
    let mut pane = fed(10, 6, "1\r\n2\r\n3\r\n4\r\n5\r\n6");
    pane.feed(b"\x1b[31m\x1b[2;3r\x1b[?6h\x1b7\x1b[6;1H\x1b[?6l\x1b[6;2H\x1b[");

    pane.resize(Size::new(10, 4));
    pane.feed(b"Cx");
    assert_eq!(pane.live_text(), "3\n4\n5\n6 x");
    let style = pane.view().cell(2, 3).unwrap().style;
    assert_eq!(style.fg, Some(Color::Indexed(1)));

    pane.feed(b"\x1b[3;1H\ny");
    assert_eq!(pane.live_text(), "3\n5\ny\n6 x");
}
