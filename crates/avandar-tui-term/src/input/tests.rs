use std::cell::RefCell;
use std::collections::VecDeque;
use std::io;
use std::rc::Rc;
use std::time::{Duration, Instant};

use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseEvent, MouseEventKind,
};

use super::*;
use crate::error::TermError;

mod background;
mod bursts;
mod wake;

const LONG_WAIT: Duration = Duration::from_secs(60);

/// Events with the times they arrive at, and a clock that only moves while the
/// reader waits.
#[derive(Clone)]
struct ScriptedEvents(Rc<RefCell<Script>>);

struct Script {
    start: Instant,
    now: Instant,
    events: VecDeque<(Instant, Event)>,
    /// Whether reading fails once the events are gone.
    is_broken: bool,
}

impl ScriptedEvents {
    /// `events` are all there from the start.
    fn new(events: impl IntoIterator<Item = Event>) -> Self {
        let start = Instant::now();
        let script = Self(Rc::new(RefCell::new(Script {
            start,
            now: start,
            events: VecDeque::new(),
            is_broken: false,
        })));
        script.add(0, events);
        script
    }

    /// Adds events that arrive so many milliseconds after the start.
    fn add(&self, milliseconds: u64, events: impl IntoIterator<Item = Event>) {
        let mut script = self.0.borrow_mut();
        let arrival = script.start + Duration::from_millis(milliseconds);
        script
            .events
            .extend(events.into_iter().map(|event| (arrival, event)));
    }

    /// What an app does instead of reading.
    fn stay_busy(&self, milliseconds: u64) {
        self.0.borrow_mut().now += Duration::from_millis(milliseconds);
    }

    fn elapsed_ms(&self) -> u128 {
        let script = self.0.borrow();
        script.now.duration_since(script.start).as_millis()
    }
}

impl EventSource for ScriptedEvents {
    fn poll(&mut self, wait: Duration) -> io::Result<bool> {
        let mut script = self.0.borrow_mut();
        let deadline = script.now.checked_add(wait);
        let arrival = script.events.front().map(|(arrival, _)| *arrival);
        if arrival.is_none() && script.is_broken {
            return Err(io::Error::other("the terminal is gone"));
        }
        let is_ready = arrival.is_some_and(|arrival| deadline.is_none_or(|end| arrival <= end));
        let reached = if is_ready { arrival } else { deadline };
        script.now = script
            .now
            .max(reached.expect("a wait ends or an event comes"));
        Ok(is_ready)
    }

    fn read(&mut self) -> io::Result<Event> {
        let (_, event) = self
            .0
            .borrow_mut()
            .events
            .pop_front()
            .expect("poll said yes");
        Ok(event)
    }

    fn now(&self) -> Instant {
        self.0.borrow().now
    }
}

fn create_key(code: KeyCode, modifiers: KeyModifiers, kind: KeyEventKind) -> Event {
    Event::Key(KeyEvent::new_with_kind(code, modifiers, kind))
}

fn press(code: KeyCode) -> Event {
    create_key(code, KeyModifiers::NONE, KeyEventKind::Press)
}

fn press_with(code: KeyCode, modifiers: KeyModifiers) -> Event {
    create_key(code, modifiers, KeyEventKind::Press)
}

fn release(code: KeyCode) -> Event {
    create_key(code, KeyModifiers::NONE, KeyEventKind::Release)
}

/// The presses of `text`, as every terminal sends them.
fn press_each(text: &str) -> Vec<Event> {
    text.chars()
        .map(|character| press(KeyCode::Char(character)))
        .collect()
}

/// Everything the reader gives without waiting.
fn read_all(reader: &mut InputReader<ScriptedEvents>) -> Vec<Event> {
    std::iter::from_fn(|| reader.next_event(Duration::ZERO).expect("the script works")).collect()
}

fn create_reader(script: &ScriptedEvents) -> InputReader<ScriptedEvents> {
    InputReader::with_source(script.clone(), InputSettings { paste_burst: None })
}

#[test]
fn pastes_are_joined_from_keys_on_windows_only() {
    let settings = InputSettings::default();
    assert_eq!(settings.paste_burst.is_some(), cfg!(windows));
}

#[test]
fn an_event_arrives_when_it_is_there_and_nothing_at_the_end_of_the_wait() {
    let script = ScriptedEvents::new([]);
    script.add(30, [press(KeyCode::Up)]);
    let mut reader = create_reader(&script);

    let event = reader.next_event(Duration::from_millis(20)).unwrap();
    assert_eq!((event, script.elapsed_ms()), (None, 20));

    let event = reader.next_event(Duration::from_millis(20)).unwrap();
    assert_eq!((event, script.elapsed_ms()), (Some(press(KeyCode::Up)), 30));

    // A wait too long to have an end is only a long one.
    script.add(5_000, [press(KeyCode::Down)]);
    let event = reader.next_event(Duration::MAX).unwrap();
    assert_eq!(event, Some(press(KeyCode::Down)));
}

#[test]
fn next_input_skips_releases_and_goes_on_with_the_rest_of_the_wait() {
    let script = ScriptedEvents::new([]);
    script.add(10, [release(KeyCode::Enter)]);
    script.add(20, [release(KeyCode::Char('a'))]);
    script.add(40, [press(KeyCode::Char('b'))]);
    let mut reader = create_reader(&script);

    let input = reader.next_input(Duration::from_millis(30)).unwrap();
    assert_eq!((input, script.elapsed_ms()), (None, 30));

    let input = reader.next_input(Duration::from_millis(30)).unwrap();
    let key = KeyEvent::from(KeyCode::Char('b'));
    assert_eq!(input, Some(KeyOrPaste::Key(key)));
    assert_eq!(script.elapsed_ms(), 40);
}

#[test]
fn next_event_passes_releases_on() {
    let events = [press(KeyCode::Enter), release(KeyCode::Enter)];
    let script = ScriptedEvents::new(events.clone());
    assert_eq!(read_all(&mut create_reader(&script)), events);
}

#[test]
fn next_input_returns_at_once_for_an_event_that_is_no_input() {
    let script = ScriptedEvents::new([Event::Resize(80, 24), press(KeyCode::Esc)]);
    let mut reader = create_reader(&script);
    assert_eq!(reader.next_input(LONG_WAIT).unwrap(), None);
    let key = KeyEvent::from(KeyCode::Esc);
    assert_eq!(
        reader.next_input(LONG_WAIT).unwrap(),
        Some(KeyOrPaste::Key(key))
    );
    assert_eq!(script.elapsed_ms(), 0);
}

#[test]
fn every_line_break_in_a_paste_is_a_line_feed() {
    let script = ScriptedEvents::new([Event::Paste("a\r\nb\rc\nd\n\r".to_owned())]);
    let mut reader = create_reader(&script);
    let input = reader.next_input(LONG_WAIT).unwrap();
    assert_eq!(input, Some(KeyOrPaste::Paste("a\nb\nc\nd\n\n".to_owned())));
}

#[test]
fn a_terminal_that_cannot_be_read_is_an_error_every_time() {
    let script = ScriptedEvents::new([press(KeyCode::Up)]);
    script.0.borrow_mut().is_broken = true;
    let mut reader = create_reader(&script);
    assert!(reader.next_event(LONG_WAIT).is_ok());
    assert!(matches!(
        reader.next_event(LONG_WAIT),
        Err(TermError::Read { .. })
    ));
    assert!(matches!(
        reader.next_input(LONG_WAIT),
        Err(TermError::Read { .. })
    ));
    assert!(matches!(
        reader.discard_pending(|_| false),
        Err(TermError::Read { .. })
    ));
}

#[test]
fn discarding_goes_on_after_the_key_that_asks_to_quit() {
    let is_force_quit =
        |key: &KeyEvent| key.code == KeyCode::Char('q') && key.modifiers == KeyModifiers::CONTROL;
    let script = ScriptedEvents::new(press_each("ab"));
    script.add(0, [press_with(KeyCode::Char('q'), KeyModifiers::CONTROL)]);
    script.add(0, press_each("cd"));
    script.add(5, press_each("e"));
    let mut reader = create_reader(&script);

    let mut seen_keys = String::new();
    let has_force_quit = reader
        .discard_pending(|key| {
            seen_keys.extend(key.code.as_char());
            is_force_quit(key)
        })
        .unwrap();
    assert!(has_force_quit);
    assert_eq!(seen_keys, "abqcd");
    assert_eq!(script.elapsed_ms(), 0, "it waited for more");

    // What is typed afterwards stays.
    assert_eq!(
        reader.next_event(LONG_WAIT).unwrap(),
        Some(press(KeyCode::Char('e')))
    );
    assert!(!reader.discard_pending(is_force_quit).unwrap());
}

#[test]
fn a_discarded_release_is_not_a_key() {
    let script = ScriptedEvents::new([release(KeyCode::Char('q'))]);
    let mut reader = create_reader(&script);
    assert!(!reader.discard_pending(|_| true).unwrap());
}

#[test]
fn debug_never_shows_what_was_typed() {
    let cases = [
        (
            KeyOrPaste::Key(KeyCode::Char('x').into()),
            "Key(a character)",
        ),
        (KeyOrPaste::Key(KeyCode::Up.into()), "Key(Up)"),
        (
            KeyOrPaste::Key(KeyEvent::new(KeyCode::F(5), KeyModifiers::SHIFT)),
            "Key(F(5) with Shift)",
        ),
        (
            KeyOrPaste::Paste("é 界 🦀".to_owned()),
            "Paste(5 characters)",
        ),
    ];
    for (input, text) in cases {
        assert_eq!(format!("{input:?}"), text);
    }
}

#[test]
fn a_long_wait_is_taken_in_steps_that_add_up_to_it() {
    let day = Duration::from_secs(24 * 60 * 60);
    let cases = [
        (Duration::ZERO, Duration::ZERO, Duration::ZERO),
        (LONG_WAIT, Duration::ZERO, LONG_WAIT),
        (day * 3, Duration::ZERO, day),
        (
            day * 3,
            day * 2 + LONG_WAIT,
            day.checked_sub(LONG_WAIT).unwrap(),
        ),
        (LONG_WAIT, LONG_WAIT * 2, Duration::ZERO),
        (Duration::MAX, Duration::ZERO, day),
        (Duration::MAX, day * 30_000, day),
    ];
    for (wait, elapsed, step) in cases {
        assert_eq!(
            source::calculate_step(wait, elapsed),
            step,
            "{wait:?} after {elapsed:?}"
        );
    }
}

/// Whether each waiting console record is an event to crossterm.
fn poll_records(records: impl IntoIterator<Item = bool>) -> (bool, usize) {
    let records = RefCell::new(records.into_iter().collect::<VecDeque<_>>());
    let has_event = source::poll_past_records(
        || Ok(records.borrow_mut().pop_front().unwrap_or(false)),
        || Ok(u32::try_from(records.borrow().len()).unwrap()),
    )
    .unwrap();
    (has_event, records.into_inner().len())
}

#[test]
fn records_that_are_no_event_do_not_hide_the_ones_behind_them() {
    // Shift going down and the first half of an emoji are such records.
    assert_eq!(poll_records([false, false, true, false]), (true, 1));
    assert_eq!(poll_records([false, false]), (false, 0));
    assert_eq!(poll_records([]), (false, 0));
}
