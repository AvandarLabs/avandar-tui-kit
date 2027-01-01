use super::*;

/// What the emulator is handed for `output`.
fn handed_on(output: &str, size: Size) -> String {
    let pieces = OutputScanner::default().scan(output.as_bytes());
    let bytes: Vec<u8> = pieces
        .into_iter()
        .flat_map(|piece| match piece {
            Piece::Output(bytes) => bytes,
            Piece::Counted { command, count } => build_counted_sequence(command, count, size),
            piece => panic!("unexpected {piece:?}"),
        })
        .collect();
    String::from_utf8(bytes).expect("ASCII")
}

#[test]
fn a_count_never_exceeds_what_can_change_the_screen() {
    let size = Size::new(8, 5);
    for (output, expected) in [
        ("\x1b[65535@", "\x1b[8@"),
        ("\x1b[65535L", "\x1b[5L"),
        ("\x1b[65535T", "\x1b[5T"),
        ("\x1b[99999999@", "\x1b[8@"),
        ("\x1b[000065535L", "\x1b[5L"),
        ("\x1b[65535;1;2T", "\x1b[5T"),
        ("\x1b[65535:3@", "\x1b[8@"),
        ("\x1b[3@", "\x1b[3@"),
        ("\x1b[0L", "\x1b[0L"),
        ("\x1b[T", "\x1b[0T"),
        ("\x1b[;9@", "\x1b[0@"),
        ("a\x1b[65535\r@b", "a\r\x1b[8@b"),
        // Other commands, which the emulator bounds or ignores.
        ("\x1b[?65535L", "\x1b[?65535L"),
        ("\x1b[65535 @", "\x1b[65535 @"),
        ("\x1b[65535M", "\x1b[65535M"),
    ] {
        assert_eq!(handed_on(output, size), expected, "{output:?}");
    }
}

#[test]
fn a_capped_count_leaves_the_screen_the_emulator_would_have_drawn() {
    let setups = [
        "abcdefgh\r\n中中中中\r\nij\r\nkl\r\nmn\x1b[1;1H",
        "abcdefgh\r\n中中中中\x1b[2;4H",
        "abcdefgh\x1b[1;8H中\x1b[1;1Habcdefgh",
        "1\r\n2\r\n3\r\n4\r\n5\x1b[2;4r\x1b[3;2H",
        "1\r\n2\r\n3\r\n4\r\n5\x1b[3;4r\x1b[5d",
        "1\r\n2\r\n3\r\n4\r\n5\x1b[3;4r\x1b[1d",
    ];
    for setup in setups {
        for command in ['@', 'L', 'T'] {
            let output = format!("{setup}\x1b[200{command}z");
            let mut uncapped = vt100::Parser::new(5, 8, 100);
            uncapped.process(output.as_bytes());

            let pane = fed(8, 5, &output);

            let (screen, expected) = (pane.parser.screen(), uncapped.screen());
            assert_eq!(
                screen.state_formatted(),
                expected.state_formatted(),
                "{output:?}"
            );
            for row in 0..5 {
                assert_eq!(screen.row_wrapped(row), expected.row_wrapped(row));
                for column in 0..8 {
                    assert_eq!(screen.cell(row, column), expected.cell(row, column));
                }
            }
        }
    }
}
