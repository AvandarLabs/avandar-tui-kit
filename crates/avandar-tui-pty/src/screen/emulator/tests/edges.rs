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
fn a_narrower_screen_may_cut_a_wide_character_on_either_screen() {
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
                let alternate = pane.view().is_alternate();
                assert!(pane.resize(Size::new(width, 3)));
                assert_eq!(pane.view().is_alternate(), alternate);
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
    for at_decoder in [false, true] {
        let mut pane = fed(8, 5, "ab中\x1b[2;4r\x1b[?6h\x1b[1;1H\x1b[1m");
        if at_decoder {
            // Exercise the decoder independently of the scanner's holdback.
            pane.parser.process(b"\x1b[3");
        } else {
            pane.feed(b"\x1b[3");
        }
        pane.resize(Size::new(3, 5));
        assert_eq!(pane.view().cursor(), Some(Position::new(0, 1)));
        if at_decoder {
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
