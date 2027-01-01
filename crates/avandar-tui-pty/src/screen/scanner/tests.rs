use super::*;

fn output(text: &str) -> Piece {
    Piece::Output(text.as_bytes().to_vec())
}

/// The pieces of `bytes`, with neighboring output joined so that they can be
/// compared however the bytes were cut.
fn scan_in_parts(parts: &[&[u8]]) -> Vec<Piece> {
    let mut scanner = OutputScanner::default();
    let mut joined: Vec<Piece> = Vec::new();
    for piece in parts.iter().flat_map(|part| scanner.scan(part)) {
        match (joined.last_mut(), piece) {
            (Some(Piece::Output(before)), Piece::Output(after)) => before.extend(after),
            (_, piece) => joined.push(piece),
        }
    }
    joined
}

fn scan(text: &str) -> Vec<Piece> {
    scan_in_parts(&[text.as_bytes()])
}

#[test]
fn every_question_is_found_wherever_the_read_was_cut() {
    let questions = [
        ("\x1b[6n", Question::CursorPosition),
        ("\x1b[c", Question::DeviceAttributes),
        ("\x1b[0c", Question::DeviceAttributes),
        ("\x1b]10;?\x07", Question::Foreground),
        ("\x1b]10;?\x1b\\", Question::Foreground),
        ("\x1b]11;?\x07", Question::Background),
        ("\x1b]11;?\x1b\\", Question::Background),
    ];

    for (text, question) in questions {
        let whole = format!("a{text}b");
        let expected = vec![output("a"), Piece::Question(question), output("b")];
        for cut in 0..=whole.len() {
            let parts = [&whole.as_bytes()[..cut], &whole.as_bytes()[cut..]];
            assert_eq!(scan_in_parts(&parts), expected, "{text:?} at {cut}");
        }
    }
}

#[test]
fn two_questions_in_one_read_come_in_order_between_the_output() {
    assert_eq!(
        scan("ab\x1b[6n\x1b[2;2H\x1b[6n"),
        [
            output("ab"),
            Piece::Question(Question::CursorPosition),
            output("\x1b[2;2H"),
            Piece::Question(Question::CursorPosition),
        ]
    );
}

#[test]
fn half_a_sequence_and_half_a_character_wait() {
    let mut scanner = OutputScanner::default();

    assert_eq!(scanner.scan(b"a\x1b[3"), [output("a")]);
    assert_eq!(scanner.scan(b"1mb"), [output("\x1b[31mb")]);
    assert_eq!(scanner.scan(&[0xc3]), []);
    assert_eq!(scanner.scan(&[0xa9]), [output("é")]);
}

#[test]
fn a_wide_character_is_a_piece_of_its_own() {
    assert_eq!(
        scan("a中b👨\u{200d}"),
        [
            output("a"),
            Piece::WideCharacter('中'),
            output("b"),
            Piece::WideCharacter('👨'),
            output("\u{200d}"),
        ]
    );
}

#[test]
fn halfwidth_sound_marks_stay_narrow_and_replacements_use_the_stand_in() {
    assert_eq!(scan("ｶ\u{ff9e}\u{ff9f}"), [output("ｶ\u{ff9e}\u{ff9f}")]);
    assert_eq!(scan("a\u{17d8}b"), [output("a\u{fdd0}b")]);
    assert_eq!(scan("a\u{fffd}b"), [output("a\u{fdd0}b")]);
}

#[test]
fn strings_that_are_not_for_the_screen_are_dropped() {
    let strings = [
        "\x1b]0;title\x07",
        "\x1b]52;c;aGk=\x1b\\",
        "\x1b]8;;https://example.com\x1b\\",
        "\x1bPq#0\x1b\\",
        "\x1b_Gi=1;AAAA\x1b\\",
        "\x1b^private\x1b\\",
        "\x1bXstart\x1b\\",
    ];

    for text in strings {
        let pieces = scan(&format!("a{text}b"));
        let shown: Vec<u8> = pieces
            .into_iter()
            .flat_map(|piece| match piece {
                Piece::Output(bytes) => bytes,
                other => panic!("{other:?} from {text:?}"),
            })
            .collect();
        let shown = String::from_utf8(shown).expect("text");
        assert_eq!(shown.replace("\x1b\\", ""), "ab", "{text:?}");
    }
}

#[test]
fn a_canceled_sequence_is_dropped_and_a_new_one_starts_afresh() {
    assert_eq!(scan("\x1b[31\x18a"), [output("a")]);
    assert_eq!(scan("\x1b]10;?\x1aa"), [output("a")]);
    assert_eq!(scan("\x1b[31\x1b[32mb"), [output("\x1b[32mb")]);
    assert_eq!(scan("\x1b]10;?\x1b[1mb"), [output("\x1b[1mb")]);
}

#[test]
fn control_characters_inside_a_sequence_act_at_once() {
    assert_eq!(scan("\x1b[3\r\n1m"), [output("\r\n\x1b[31m")]);
}

#[test]
fn a_filler_from_a_child_is_dropped() {
    assert_eq!(scan("a\u{10fffe}b"), [output("ab")]);
}

#[test]
fn invalid_bytes_are_replaced_or_dropped_and_hide_nothing() {
    assert_eq!(scan_in_parts(&[b"a\xffb"]), [output("a\u{fdd0}b")]);
    assert_eq!(scan_in_parts(&[b"a\xe4\xb8b"]), [output("a\u{fdd0}b")]);
    assert_eq!(
        scan_in_parts(&[b"\xe4\x1b[1m"]),
        [output("\u{fdd0}\x1b[1m")]
    );
    assert_eq!(scan_in_parts(&[b"a\x9bb"]), [output("ab")]);
}

#[test]
fn a_sequence_that_never_ends_is_not_kept() {
    for start in ["\x1b[", "\x1b]10;?", "\x1b(", "\x1bP"] {
        let mut scanner = OutputScanner::default();
        scanner.scan(start.as_bytes());
        for _ in 0..1024 {
            assert_eq!(scanner.scan(&[b'!'; 1024]), [], "{start:?}");
        }

        assert!(scanner.held.capacity() <= 2 * MAX_HELD_BYTES, "{start:?}");
        let after = scanner.scan(b"\x07\x1b\\z");
        assert!(
            !after.contains(&Piece::Question(Question::Foreground)),
            "{start:?}"
        );
    }
}

#[test]
fn a_long_sequence_of_colors_is_whole() {
    let colors = "\x1b[38;2;255;255;255;48;2;128;128;128;1;3;4;7m";

    assert_eq!(scan(colors), [output(colors)]);
}

#[test]
fn a_sequence_too_long_to_be_held_is_dropped_whole() {
    let sequence = format!("\x1b[{}Hz", "1;".repeat(300));

    assert_eq!(scan(&sequence), [output("z")]);
}
