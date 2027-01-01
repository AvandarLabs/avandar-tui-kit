use super::*;

/// The live screen, then the screen at the start of the history.
fn live_and_oldest(pane: &mut Emulator) -> (String, String) {
    let live = pane.live_text();
    pane.scroll_to_start();
    (live, pane.view().text())
}

#[test]
fn app_text_overwrites_nothing_below_the_childs_scroll_region() {
    let mut pane = fed(10, 5, "a\r\nb\r\nc\r\nd\r\nstatus\x1b[1;4r");

    pane.write_app_text(&Text::from("app"));

    let (live, oldest) = live_and_oldest(&mut pane);
    assert_eq!(live, "d\nstatus\napp");
    assert_eq!(oldest, "a\nb\nc\nd\nstatus");
}

#[test]
fn app_texts_follow_each_other_under_a_scroll_region() {
    let mut pane = fed(10, 5, "a\r\nb\r\nc\r\nd\r\nstatus\x1b[1;4r");

    pane.write_app_text(&Text::from("app1"));
    pane.write_app_text(&Text::from("app2"));

    assert_eq!(pane.live_text(), "status\napp1\napp2");
}

#[test]
fn app_text_loses_no_row_of_a_scroll_region_below_the_top() {
    let mut pane = fed(10, 5, "a\r\nb\r\nc\r\nd\x1b[2;4r");

    pane.write_app_text(&Text::from("app"));

    let (live, oldest) = live_and_oldest(&mut pane);
    assert_eq!(live, "c\nd\napp");
    assert_eq!(oldest, "a\nb\nc\nd\napp");
}

#[test]
fn app_text_leaves_the_childs_region_origin_and_saved_cursor() {
    let mut pane = fed(10, 5, "top\x1b[4;5r\x1b[?6h\x1b7");

    pane.write_app_text(&Text::from("app"));
    assert_eq!(pane.view().cursor(), Some(Position::new(0, 4)));
    pane.feed(b"\x1b[1;1Hx\r\ny\r\nz");
    assert_eq!(pane.live_text(), "top\n\n\ny\nz");

    pane.feed(b"\x1b8S");
    assert_eq!(pane.live_text(), "top\n\n\nS\nz");
}

#[test]
fn a_new_child_finds_nothing_of_the_old_ones_alternate_screen() {
    let mut pane = fed(10, 5, "\x1b[?47h\x1b[2;3r\x1b[?6hsecret");

    pane.start_child();
    pane.feed(b"\x1b[?47h\x1b[1;1HX");

    assert_eq!(pane.live_text(), "X");
}

#[test]
fn the_childs_lines_follow_each_other_after_app_text_under_a_region() {
    for (rows, before_lines, history) in [
        ("a\r\nb\r\nc\r\nd", "c\nd\napp", "a\nb\nc\nd\napp"),
        (
            "a\r\nb\r\nc\r\nd\r\nstatus",
            "d\nstatus\napp",
            "a\nb\nc\nd\nstatus",
        ),
    ] {
        let mut pane = fed(10, 5, &format!("{rows}\x1b[1;4r\x1b[4;1H"));

        pane.write_app_text(&Text::from("app"));
        let (live, oldest) = live_and_oldest(&mut pane);
        assert_eq!((live.as_str(), oldest.as_str()), (before_lines, history));
        pane.scroll_to_end();
        pane.feed(b"L1\r\nL2\r\nL3\r\nL4");

        assert_eq!(pane.live_text(), "L1\nL2\nL3\nL4", "{rows:?}");
    }
}

#[test]
fn the_scroll_region_is_read_without_moving_anything() {
    let regions = [
        ("", 0, 4),
        ("\x1b[1;2r", 0, 1),
        ("\x1b[2;4r", 1, 3),
        ("\x1b[4;5r", 3, 4),
    ];
    for screen in ["", "\x1b[?47h"] {
        for origin in ["", "\x1b[?6h"] {
            for (region, top, bottom) in regions {
                for row in 0..5 {
                    let setup = format!("{screen}{region}{origin}\x1b7\x1b[{}dabc", row + 1);
                    let mut pane = fed(10, 5, &setup);
                    let cursor = pane.parser.screen().cursor_position();

                    assert_eq!(pane.scroll_region(), (top, bottom), "{setup:?}");

                    assert_eq!(pane.parser.screen().cursor_position(), cursor, "{setup:?}");
                    // Origin mode still counts rows from the region's top.
                    pane.feed(b"\x1b[1;1H");
                    let home = if origin.is_empty() { 0 } else { top };
                    assert_eq!(pane.view().cursor(), Some(Position::new(0, home)));
                    pane.feed(b"\x1b8");
                    // Setting a region moves the cursor to its top row, and
                    // that is where it was saved.
                    assert_eq!(pane.view().cursor(), Some(Position::new(0, top)));
                }
            }
        }
    }
}
