use super::*;
use crate::colors::{BACKGROUND_QUERY, BackgroundColor, BackgroundSettings};

const DARK_BLUE: BackgroundColor = BackgroundColor {
    red: 0x12,
    green: 0x27,
    blue: 0x38,
};

/// The keys crossterm makes of a terminal's answer.
fn create_answer(channels: &str) -> Vec<Event> {
    let mut keys = vec![press_with(KeyCode::Char(']'), KeyModifiers::ALT)];
    keys.extend(press_each("11;rgb:"));
    keys.extend(press_each(channels));
    keys.push(press_with(KeyCode::Char('g'), KeyModifiers::CONTROL));
    keys
}

fn request(reader: &mut InputReader<ScriptedEvents>) -> Option<BackgroundColor> {
    let mut output = Vec::new();
    let settings = BackgroundSettings::default();
    let color = reader.request_background(&mut output, &settings).unwrap();
    assert_eq!(output, BACKGROUND_QUERY);
    color
}

#[test]
fn an_answer_is_a_color_and_everything_else_comes_back_in_order() {
    let script = ScriptedEvents::new(press_each("ab"));
    script.add(20, [press(KeyCode::Esc), Event::Resize(80, 24)]);
    script.add(30, create_answer("1212/2727/3838"));
    script.add(30, press_each("c"));
    let mut reader = create_reader(&script);

    assert_eq!(request(&mut reader), Some(DARK_BLUE));
    assert_eq!(script.elapsed_ms(), 30);
    assert_eq!(
        read_all(&mut reader),
        [
            press(KeyCode::Char('a')),
            press(KeyCode::Char('b')),
            Event::Resize(80, 24),
            press(KeyCode::Esc),
            press(KeyCode::Char('c')),
        ]
    );
    assert_eq!(reader.take_late_background(), None);
}

#[test]
fn a_late_answer_is_caught_and_reported_once() {
    let script = ScriptedEvents::new([]);
    script.add(250, press_each("a"));
    script.add(500, create_answer("12/27/38"));
    script.add(500, press_each("b"));
    let mut reader = create_reader(&script);

    assert_eq!(request(&mut reader), None);
    assert_eq!(script.elapsed_ms(), 200);
    assert_eq!(
        reader.next_event(LONG_WAIT).unwrap(),
        Some(press(KeyCode::Char('a')))
    );
    assert_eq!(reader.take_late_background(), None);
    assert_eq!(
        reader.next_event(LONG_WAIT).unwrap(),
        Some(press(KeyCode::Char('b')))
    );
    assert_eq!(reader.take_late_background(), Some(DARK_BLUE));
    assert_eq!(reader.take_late_background(), None);
}

#[test]
fn a_late_answer_alone_ends_no_wait() {
    let script = ScriptedEvents::new([]);
    script.add(500, create_answer("12/27/38"));
    let mut reader = create_reader(&script);
    assert_eq!(request(&mut reader), None);
    let event = reader.next_event(Duration::from_millis(800)).unwrap();
    assert_eq!((event, script.elapsed_ms()), (None, 1000));
    assert_eq!(reader.take_late_background(), Some(DARK_BLUE));
}

#[test]
fn escape_alone_comes_back_within_fifty_milliseconds() {
    let script = ScriptedEvents::new([]);
    script.add(300, [press(KeyCode::Esc)]);
    let mut reader = create_reader(&script);
    assert_eq!(request(&mut reader), None);
    assert_eq!(
        reader.next_event(LONG_WAIT).unwrap(),
        Some(press(KeyCode::Esc))
    );
    assert_eq!(script.elapsed_ms(), 350);
}

#[test]
fn an_answer_that_waited_for_a_busy_app_is_still_one() {
    let mut answer = vec![press(KeyCode::Esc)];
    answer.extend(press_each("]11;rgb:"));
    answer.extend(press_each("1212/2727/3838"));
    answer.extend([press(KeyCode::Esc), press(KeyCode::Char('\\'))]);
    let script = ScriptedEvents::new([]);
    script.add(230, [press(KeyCode::Esc)]);
    script.add(231, answer.drain(1..));
    let mut reader = create_reader(&script);
    assert_eq!(request(&mut reader), None);
    // The first key is read, and then the app draws for a long time.
    assert_eq!(reader.next_event(Duration::from_millis(30)).unwrap(), None);
    script.stay_busy(400);
    assert_eq!(reader.next_event(Duration::ZERO).unwrap(), None);
    assert_eq!(reader.take_late_background(), Some(DARK_BLUE));
}

#[test]
fn a_second_query_works_when_the_first_never_gets_an_answer() {
    let script = ScriptedEvents::new([]);
    let mut reader = create_reader(&script);
    assert_eq!(request(&mut reader), None);
    assert_eq!(reader.take_late_background(), None);
    script.add(220, create_answer("1212/2727/3838"));
    assert_eq!(request(&mut reader), Some(DARK_BLUE));
    assert_eq!(reader.take_late_background(), None);
    assert_eq!(read_all(&mut reader), Vec::new());
}

#[test]
fn two_queries_get_two_answers_and_no_part_of_either_is_typed() {
    let script = ScriptedEvents::new([]);
    script.add(250, create_answer("0000/0000/0000"));
    script.add(260, press_each("a"));
    script.add(450, create_answer("1212/2727/3838"));
    script.add(450, press_each("b"));
    let mut reader = create_reader(&script);
    assert_eq!(request(&mut reader), None);
    let black = BackgroundColor {
        red: 0,
        green: 0,
        blue: 0,
    };
    assert_eq!(request(&mut reader), Some(black));
    assert_eq!(
        reader.next_event(LONG_WAIT).unwrap(),
        Some(press(KeyCode::Char('a')))
    );
    assert_eq!(
        reader.next_event(LONG_WAIT).unwrap(),
        Some(press(KeyCode::Char('b')))
    );
    assert_eq!(reader.take_late_background(), Some(DARK_BLUE));
}

#[test]
fn discarding_in_the_middle_of_an_answer_swallows_its_rest() {
    let mut answer = create_answer("1212/2727/3838");
    let rest = answer.split_off(3);
    let script = ScriptedEvents::new([]);
    script.add(210, answer);
    let mut reader = create_reader(&script);
    assert_eq!(request(&mut reader), None);
    assert_eq!(reader.next_event(Duration::from_millis(20)).unwrap(), None);
    assert_eq!(
        format!("{reader:?}"),
        "InputReader { num_held_events: 3, .. }"
    );

    reader.discard_pending(|_| false).unwrap();
    script.add(230, rest);
    script.add(230, press_each("a"));
    assert_eq!(
        reader.next_event(LONG_WAIT).unwrap(),
        Some(press(KeyCode::Char('a')))
    );
    assert_eq!(reader.take_late_background(), Some(DARK_BLUE));
}

#[test]
fn an_escape_typed_ahead_is_discarded_while_an_answer_is_awaited() {
    let script = ScriptedEvents::new([]);
    script.add(210, [press(KeyCode::Esc)]);
    let mut reader = create_reader(&script);
    assert_eq!(request(&mut reader), None);
    script.stay_busy(10);
    reader.discard_pending(|_| false).unwrap();
    assert_eq!(reader.next_event(Duration::from_secs(5)).unwrap(), None);
}

#[test]
fn a_query_that_cannot_be_written_is_an_error() {
    let script = ScriptedEvents::new([]);
    let mut reader = create_reader(&script);
    let mut full_output: &mut [u8] = &mut [];
    let result = reader.request_background(&mut full_output, &BackgroundSettings::default());
    assert!(matches!(result, Err(TermError::Write { .. })));
}
