use std::time::{Duration, Instant};

use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseEvent, MouseEventKind,
};

use super::*;

const NONE: KeyModifiers = KeyModifiers::NONE;
const DARK_BLUE: BackgroundColor = create_color(0x12, 0x27, 0x38);

const fn create_color(red: u8, green: u8, blue: u8) -> BackgroundColor {
    BackgroundColor { red, green, blue }
}

fn press(character: char, modifiers: KeyModifiers) -> Event {
    Event::Key(KeyEvent::new(KeyCode::Char(character), modifiers))
}

fn press_each(text: &str) -> Vec<Event> {
    text.chars()
        .map(|character| press(character, NONE))
        .collect()
}

fn escape() -> Event {
    Event::Key(KeyCode::Esc.into())
}

fn to_release(event: &Event) -> Event {
    let Event::Key(key) = event else {
        panic!("only a key is released");
    };
    Event::Key(KeyEvent::new_with_kind(
        key.code,
        key.modifiers,
        KeyEventKind::Release,
    ))
}

/// An answer that starts and ends as its bytes were read.
fn create_answer(channels: &str, is_split: bool) -> Vec<Event> {
    let mut keys = if is_split {
        vec![escape(), press(']', NONE)]
    } else {
        vec![press(']', KeyModifiers::ALT)]
    };
    keys.extend(press_each("11;rgb:"));
    keys.extend(press_each(channels));
    if is_split {
        keys.extend([escape(), press('\\', NONE)]);
    } else {
        keys.push(press('\\', KeyModifiers::ALT));
    }
    keys
}

struct Listening {
    listener: BackgroundListener,
    start: Instant,
}

impl Listening {
    fn new() -> Self {
        let start = Instant::now();
        let listener = BackgroundListener::new(start, &BackgroundSettings::default());
        Self { listener, start }
    }

    fn at(&self, milliseconds: u64) -> Instant {
        self.start + Duration::from_millis(milliseconds)
    }

    /// What comes out when every event arrives at the same time.
    fn feed(&mut self, milliseconds: u64, events: impl IntoIterator<Item = Event>) -> Vec<Event> {
        let now = self.at(milliseconds);
        let filtered = events
            .into_iter()
            .flat_map(|event| self.listener.filter_event(event, now));
        filtered.collect()
    }
}

#[test]
fn the_query_asks_for_the_background_and_ends_with_a_bell() {
    let mut output = Vec::new();
    write_background_query(&mut output).unwrap();
    assert_eq!(output, b"\x1b]11;?\x07");

    let mut full_output: &mut [u8] = &mut [];
    let error = write_background_query(&mut full_output).unwrap_err();
    assert!(matches!(error, TermError::Write { .. }));
}

#[test]
fn luminance_separates_dark_from_light() {
    assert!(create_color(0, 0, 0).luminance().abs() < 1e-12);
    assert!((create_color(255, 255, 255).luminance() - 1.0).abs() < 1e-12);
    assert!((create_color(0, 255, 0).luminance() - 0.7152).abs() < 1e-12);
    assert!(create_color(0x75, 0x75, 0x75).is_dark());
    assert!(!create_color(0x76, 0x76, 0x76).is_dark());
    assert!(DARK_BLUE.is_dark());
    assert!(!create_color(0xfa, 0xfa, 0xfa).is_dark());
}

#[test]
fn a_background_is_a_ratatui_color() {
    assert_eq!(Color::from(DARK_BLUE), Color::Rgb(0x12, 0x27, 0x38));
}

#[test]
fn each_ending_and_each_start_makes_a_color() {
    let bell = press('g', KeyModifiers::CONTROL);
    let mut with_bell = create_answer("1212/2727/3838", false);
    *with_bell.last_mut().unwrap() = bell;
    let answers = [
        create_answer("1212/2727/3838", false),
        create_answer("1212/2727/3838", true),
        with_bell,
    ];
    for answer in answers {
        let mut listening = Listening::new();
        assert_eq!(listening.feed(0, answer), []);
        assert_eq!(listening.listener.take_color(), Some(DARK_BLUE));
        assert_eq!(listening.listener.take_color(), None);
        assert!(!listening.listener.is_listening(listening.at(1)));
    }
}

#[test]
fn a_channel_scales_by_its_own_width() {
    let cases = [
        ("f/0/8", Some(create_color(0xff, 0, 0x88))),
        ("ff/00/80", Some(create_color(0xff, 0, 0x80))),
        ("fff/000/800", Some(create_color(0xff, 0, 0x80))),
        ("ffff/0000/8080", Some(create_color(0xff, 0, 0x80))),
        ("FFFF/0/abc", Some(create_color(0xff, 0, 0xab))),
        ("12/3456/7", Some(create_color(0x12, 0x34, 0x77))),
        ("ffff/0000", None),
        ("ffff/0000/8080/1", None),
        ("fffff/0/0", None),
        ("/0/0", None),
        ("", None),
        ("+f/0/0", None),
        ("gg/00/00", None),
        ("1111111111/2222222222/3333333333", None),
        // No character of it is lost: this is not the color `1/2/3`.
        ("1/2/3333333333333333333333333333333", None),
    ];
    for (channels, color) in cases {
        let mut listening = Listening::new();
        assert_eq!(
            listening.feed(0, create_answer(channels, false)),
            [],
            "{channels}"
        );
        assert_eq!(listening.listener.take_color(), color, "{channels}");
    }
}

#[test]
fn hex_digits_and_the_colon_may_come_with_shift() {
    let shifted = create_answer("AB/Cd/ef", false)
        .into_iter()
        .map(|event| match event {
            Event::Key(mut key) if key.modifiers.is_empty() => {
                key.modifiers = KeyModifiers::SHIFT;
                Event::Key(key)
            }
            event => event,
        });
    let mut listening = Listening::new();
    assert_eq!(listening.feed(0, shifted), []);
    assert_eq!(
        listening.listener.take_color(),
        Some(create_color(0xab, 0xcd, 0xef))
    );
}

#[test]
fn keys_that_only_begin_like_an_answer_come_back_in_order() {
    let mut whole_prefix_but_one = vec![escape()];
    whole_prefix_but_one.extend(press_each("]11;rgb"));
    for keys in [
        vec![escape()],
        vec![press(']', KeyModifiers::ALT)],
        whole_prefix_but_one,
    ] {
        let mut listening = Listening::new();
        assert_eq!(listening.feed(0, keys.clone()), []);
        let mut expected_events = keys;
        expected_events.push(press('x', NONE));
        assert_eq!(listening.feed(1, [press('x', NONE)]), expected_events);
    }
}

#[test]
fn a_key_that_ends_one_start_may_begin_the_next() {
    let mut listening = Listening::new();
    assert_eq!(listening.feed(0, [escape(), escape()]), [escape()]);
    let mut keys = create_answer("12/27/38", false);
    keys.push(press('a', NONE));
    assert_eq!(listening.feed(1, keys), [escape(), press('a', NONE)]);
    assert_eq!(listening.listener.take_color(), Some(DARK_BLUE));
}

#[test]
fn held_keys_come_back_after_fifty_milliseconds() {
    let mut listening = Listening::new();
    assert_eq!(listening.listener.next_deadline(), None);
    assert_eq!(listening.feed(100, [escape()]), []);
    assert_eq!(listening.feed(120, [press(']', NONE)]), []);
    assert_eq!(listening.listener.next_deadline(), Some(listening.at(150)));
    assert_eq!(listening.listener.tick(listening.at(149)), []);
    let events = listening.listener.tick(listening.at(150));
    assert_eq!(events, [escape(), press(']', NONE)]);
    assert_eq!(listening.listener.next_deadline(), None);
}

#[test]
fn a_recognized_answer_is_swallowed_for_as_long_as_it_takes() {
    let mut listening = Listening::new();
    let mut keys = create_answer("1212/2727/3838", false);
    let rest = keys.split_off(10);
    assert_eq!(listening.feed(0, keys), []);
    assert_eq!(listening.listener.next_deadline(), None);
    assert_eq!(listening.listener.tick(listening.at(1_900)), []);
    assert_eq!(listening.feed(1_900, rest), []);
    assert_eq!(listening.listener.take_color(), Some(DARK_BLUE));
}

#[test]
fn an_answer_that_never_finishes_is_dropped_when_the_window_ends() {
    let mut listening = Listening::new();
    let mut keys = create_answer("1212/2727/3838", false);
    keys.truncate(12);
    assert_eq!(listening.feed(0, keys), []);
    assert!(listening.listener.is_listening(listening.at(1_999)));
    assert!(!listening.listener.is_listening(listening.at(2_000)));
    assert_eq!(listening.feed(2_000, press_each("ab")), press_each("ab"));
    assert_eq!(listening.listener.take_color(), None);
}

#[test]
fn a_key_that_no_answer_has_ends_a_broken_one() {
    let enter = Event::Key(KeyCode::Enter.into());
    let mut listening = Listening::new();
    let mut keys = create_answer("1212/2727/3838", false);
    keys.truncate(12);
    keys.push(enter.clone());
    keys.extend(press_each("ab"));
    let expected_events = [vec![enter], press_each("ab")].concat();
    assert_eq!(listening.feed(0, keys), expected_events);
    assert_eq!(listening.listener.take_color(), None);
}

#[test]
fn events_that_are_no_keys_pass_through_an_answer() {
    let others = [
        Event::Resize(80, 24),
        Event::FocusLost,
        Event::Mouse(MouseEvent {
            kind: MouseEventKind::Moved,
            column: 1,
            row: 1,
            modifiers: NONE,
        }),
    ];
    let keys = create_answer("12/27/38", true);
    let num_keys = keys.len();
    let mut listening = Listening::new();
    let mut passed_events = Vec::new();
    for key in keys {
        passed_events.extend(listening.feed(0, [key]));
        passed_events.extend(listening.feed(0, others.clone()));
    }
    assert_eq!(passed_events, vec![others.to_vec(); num_keys].concat());
    assert_eq!(listening.listener.take_color(), Some(DARK_BLUE));
}

#[test]
fn a_release_goes_where_its_press_went() {
    let with_releases = |keys: Vec<Event>| -> Vec<Event> {
        keys.into_iter()
            .flat_map(|key| [key.clone(), to_release(&key)])
            .collect()
    };
    // Swallowed with an answer.
    let mut listening = Listening::new();
    let answer = with_releases(create_answer("1212/2727/3838", true));
    assert_eq!(listening.feed(0, answer), []);
    assert_eq!(listening.listener.take_color(), Some(DARK_BLUE));

    // Held with its press, and given back after it.
    let mut listening = Listening::new();
    let keys = vec![
        escape(),
        press(']', NONE),
        to_release(&escape()),
        to_release(&press(']', NONE)),
    ];
    assert_eq!(listening.feed(0, keys.clone()), []);
    assert_eq!(listening.listener.tick(listening.at(50)), keys);

    // A key that was down before is none of the listener's business.
    let release = to_release(&press('a', NONE));
    assert_eq!(listening.feed(60, [escape(), release.clone()]), [release]);
}

#[test]
fn everything_passes_after_the_answer_and_after_the_window() {
    let mut listening = Listening::new();
    assert_eq!(listening.feed(0, create_answer("12/27/38", false)), []);
    let keys = create_answer("0/0/0", true);
    assert_eq!(listening.feed(1, keys.clone()), keys);

    let mut listening = Listening::new();
    assert_eq!(listening.feed(1_990, [escape()]), []);
    let events = listening.listener.tick(listening.at(2_000));
    assert_eq!(events, [escape()], "held at the end of the window");
    assert_eq!(listening.feed(2_001, keys.clone()), keys);
}

#[test]
fn debug_says_how_many_events_are_held_and_not_which() {
    let mut listening = Listening::new();
    assert_eq!(listening.feed(0, [escape(), press(']', NONE)]), []);
    assert_eq!(
        format!("{:?}", listening.listener),
        "BackgroundListener { num_held_events: 2, num_awaited_answers: 1, .. }"
    );
}
