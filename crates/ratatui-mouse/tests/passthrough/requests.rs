//! Pane mouse requests read from a real terminal parser.

use crate::common::pane::create_pane_request;
use ratatui_mouse::{MouseEncoding, MouseTracking, PaneMouseRequest};

#[cfg(feature = "vt100")]
#[test]
fn pane_requests_map_real_parser_modes_and_encodings() {
    use ratatui_mouse::{SelectableSurface, Vt100Surface};
    for (mode, tracking) in [
        (b"".as_slice(), MouseTracking::Off),
        (b"\x1b[?9h", MouseTracking::Press),
        (b"\x1b[?1000h", MouseTracking::PressRelease),
        (b"\x1b[?1002h", MouseTracking::ButtonMotion),
        (b"\x1b[?1003h", MouseTracking::AnyMotion),
    ] {
        for (sequence, encoding) in [
            (b"".as_slice(), MouseEncoding::Default),
            (b"\x1b[?1005h", MouseEncoding::Utf8),
            (b"\x1b[?1006h", MouseEncoding::Sgr),
        ] {
            for (flags, alternate, application) in [
                (b"".as_slice(), false, false),
                (b"\x1b[?1049h", true, false),
                (b"\x1b[?1h", false, true),
                (b"\x1b[?1049h\x1b[?1h", true, true),
            ] {
                let mut parser = vt100::Parser::new(3, 8, 0);
                parser.process(mode);
                parser.process(sequence);
                parser.process(flags);
                let expected = PaneMouseRequest {
                    tracking,
                    encoding,
                    is_alternate_screen: alternate,
                    is_application_cursor: application,
                };
                assert_eq!(PaneMouseRequest::from_screen(parser.screen()), expected);
                let surface = Vt100Surface::new(parser.screen_mut());
                assert_eq!(surface.pane_request(), Some(expected));
            }
        }
    }
}

#[cfg(feature = "vt100")]
#[test]
fn pane_requests_reflect_mode_resets() {
    let mut parser = vt100::Parser::new(3, 8, 0);
    parser.process(b"\x1b[?1003h\x1b[?1006h\x1b[?1049h\x1b[?1h");
    assert_eq!(
        PaneMouseRequest::from_screen(parser.screen()),
        PaneMouseRequest {
            tracking: MouseTracking::AnyMotion,
            encoding: MouseEncoding::Sgr,
            is_alternate_screen: true,
            is_application_cursor: true,
        }
    );
    parser.process(b"\x1b[?1003l\x1b[?1006l\x1b[?1049l\x1b[?1l");
    assert_eq!(
        PaneMouseRequest::from_screen(parser.screen()),
        create_pane_request(MouseTracking::Off, MouseEncoding::Default)
    );
}
