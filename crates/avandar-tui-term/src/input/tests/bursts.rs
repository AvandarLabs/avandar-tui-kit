use super::*;

fn create_joining_reader(script: &ScriptedEvents) -> InputReader<ScriptedEvents> {
    let settings = InputSettings {
        paste_burst: Some(PasteBurstSettings::default()),
    };
    InputReader::with_source(script.clone(), settings)
}

/// The press and the release of each character, as the Windows console types a
/// paste.
fn paste_as_keys(text: &str) -> Vec<Event> {
    let codes = text.chars().map(|character| match character {
        '\r' => KeyCode::Enter,
        '\t' => KeyCode::Tab,
        character => KeyCode::Char(character),
    });
    codes
        .flat_map(|code| [press(code), release(code)])
        .collect()
}

fn read_without_waiting(events: impl IntoIterator<Item = Event>) -> Vec<Event> {
    read_all(&mut create_joining_reader(&ScriptedEvents::new(events)))
}

fn create_paste(text: &str) -> Event {
    Event::Paste(text.to_owned())
}

#[test]
fn eight_characters_at_once_are_a_paste_and_seven_are_keys() {
    let events = read_without_waiting(paste_as_keys("abcdefgh"));
    assert_eq!(events, [create_paste("abcdefgh")]);

    let keys = paste_as_keys("abcdefg");
    assert_eq!(read_without_waiting(keys.clone()), keys);
}

#[test]
fn a_typed_key_is_never_delayed() {
    let script = ScriptedEvents::new([]);
    let keys = [
        (100, press(KeyCode::Char('a'))),
        (103, release(KeyCode::Char('a'))),
        (104, press(KeyCode::Enter)),
        (106, release(KeyCode::Enter)),
    ];
    for (milliseconds, key) in keys.clone() {
        script.add(milliseconds, [key]);
    }
    let mut reader = create_joining_reader(&script);
    for (milliseconds, key) in keys {
        assert_eq!(reader.next_event(LONG_WAIT).unwrap(), Some(key));
        assert_eq!(script.elapsed_ms(), u128::from(milliseconds));
    }
}

#[test]
fn a_run_of_one_held_key_is_not_a_paste() {
    let keys = vec![press(KeyCode::Char('j')); 200];
    assert_eq!(read_without_waiting(keys.clone()), keys);

    let mut mixed_keys = vec![press(KeyCode::Char('j')); 7];
    mixed_keys.push(press(KeyCode::Char('k')));
    assert_eq!(read_without_waiting(mixed_keys), [create_paste("jjjjjjjk")]);
}

#[test]
fn shift_and_alt_gr_belong_to_a_paste_and_one_modifier_alone_ends_it() {
    let alt_gr = KeyModifiers::CONTROL | KeyModifiers::ALT;
    let mut keys = press_each("abcdef");
    keys.push(press_with(KeyCode::Char('G'), KeyModifiers::SHIFT));
    keys.push(press_with(KeyCode::Char('@'), alt_gr));
    keys.push(press_with(KeyCode::Char('{'), alt_gr | KeyModifiers::SHIFT));
    for ending in [
        press_with(KeyCode::Char('c'), KeyModifiers::CONTROL),
        press_with(KeyCode::Char('x'), KeyModifiers::ALT),
        press(KeyCode::Up),
        press(KeyCode::Esc),
        create_key(KeyCode::Char('g'), KeyModifiers::NONE, KeyEventKind::Repeat),
        Event::Resize(80, 24),
        Event::Mouse(MouseEvent {
            kind: MouseEventKind::Moved,
            column: 1,
            row: 1,
            modifiers: KeyModifiers::NONE,
        }),
    ] {
        let events = read_without_waiting(keys.iter().chain([&ending]).cloned());
        assert_eq!(events, [create_paste("abcdefG@{"), ending]);
    }
}

#[test]
fn a_long_paste_may_pause_and_then_ends() {
    let script = ScriptedEvents::new(paste_as_keys("abcdefgh"));
    script.add(10, paste_as_keys("ijk"));
    script.add(20, paste_as_keys("lm"));
    script.add(31, press_each("n"));
    let mut reader = create_joining_reader(&script);

    let paste = reader.next_event(LONG_WAIT).unwrap();
    assert_eq!(paste, Some(create_paste("abcdefghijklm")));
    assert_eq!(script.elapsed_ms(), 30, "the gap after the last character");
    assert_eq!(
        reader.next_event(LONG_WAIT).unwrap(),
        Some(press(KeyCode::Char('n')))
    );
}

#[test]
fn a_character_that_is_only_released_belongs_to_a_paste() {
    let mut keys = paste_as_keys("abc");
    keys.push(release(KeyCode::Char('界')));
    keys.extend(paste_as_keys("def"));
    keys.push(release(KeyCode::Char('é')));
    assert_eq!(read_without_waiting(keys), [create_paste("abc界defé")]);
}

#[test]
fn a_release_after_its_press_adds_nothing() {
    // Shift is let go before the letter.
    let mut keys = vec![
        press_with(KeyCode::Char('A'), KeyModifiers::SHIFT),
        release(KeyCode::Char('a')),
    ];
    keys.extend(paste_as_keys("bcdefgh"));
    assert_eq!(read_without_waiting(keys), [create_paste("Abcdefgh")]);

    // The press came with an earlier call.
    let script = ScriptedEvents::new([press(KeyCode::Char('x'))]);
    script.add(5, [release(KeyCode::Char('x'))]);
    script.add(5, paste_as_keys("abcdefgh"));
    let mut reader = create_joining_reader(&script);
    assert_eq!(
        reader.next_event(LONG_WAIT).unwrap(),
        Some(press(KeyCode::Char('x')))
    );
    assert_eq!(
        reader.next_event(LONG_WAIT).unwrap(),
        Some(release(KeyCode::Char('x')))
    );
    assert_eq!(
        reader.next_event(LONG_WAIT).unwrap(),
        Some(create_paste("abcdefgh"))
    );
}

#[test]
fn line_breaks_and_tabs_of_a_paste_are_kept() {
    let line_feed = press_with(KeyCode::Char('j'), KeyModifiers::CONTROL);
    let control_enter = press_with(KeyCode::Enter, KeyModifiers::CONTROL);
    let mut keys = paste_as_keys("\tone\r\r");
    keys.extend([line_feed.clone()]);
    keys.extend(paste_as_keys("two"));
    keys.extend([line_feed]);
    keys.extend(paste_as_keys("three"));
    keys.extend([control_enter]);
    assert_eq!(
        read_without_waiting(keys),
        [create_paste("\tone\n\ntwo\nthree\n")]
    );
}

#[test]
fn a_paste_over_the_limit_arrives_in_pieces() {
    let script = ScriptedEvents::new(paste_as_keys("abcdefghijklmnopqrstuv"));
    let mut reader = create_joining_reader(&script);
    let settings = reader.settings_mut().paste_burst.as_mut().unwrap();
    settings.max_characters = 10;
    // The last piece is a paste too, however short it is.
    script.add(200, press_each("w"));
    let events: Vec<_> = std::iter::from_fn(|| reader.next_event(LONG_WAIT).unwrap()).collect();
    let mut expected_events = ["abcdefghij", "klmnopqrst", "uv"]
        .map(create_paste)
        .to_vec();
    expected_events.push(press(KeyCode::Char('w')));
    assert_eq!(events, expected_events);
}

#[test]
fn a_key_typed_after_a_paste_of_exactly_the_limit_is_a_key() {
    let script = ScriptedEvents::new(paste_as_keys("abcdefghij"));
    script.add(100, press_each("k"));
    let mut reader = create_joining_reader(&script);
    reader
        .settings_mut()
        .paste_burst
        .as_mut()
        .unwrap()
        .max_characters = 10;
    assert_eq!(
        reader.next_event(LONG_WAIT).unwrap(),
        Some(create_paste("abcdefghij"))
    );
    assert_eq!(
        reader.next_event(LONG_WAIT).unwrap(),
        Some(press(KeyCode::Char('k')))
    );
}

#[test]
fn an_app_turns_pastes_on_and_off_while_it_runs() {
    let script = ScriptedEvents::new(press_each("abcdefgh"));
    let mut reader = create_joining_reader(&script);
    reader.settings_mut().paste_burst = None;
    assert_eq!(read_all(&mut reader), press_each("abcdefgh"));

    reader.settings_mut().paste_burst = Some(PasteBurstSettings::default());
    script.add(0, press_each("abcdefgh"));
    assert_eq!(read_all(&mut reader), [create_paste("abcdefgh")]);
}

#[test]
fn discarding_empties_what_was_held_back() {
    let script = ScriptedEvents::new(press_each("abc"));
    script.add(0, [press(KeyCode::Up)]);
    let mut reader = create_joining_reader(&script);
    // `b` and `c` were read with `a`, and the arrow key ended the run.
    assert_eq!(
        reader.next_event(LONG_WAIT).unwrap(),
        Some(press(KeyCode::Char('a')))
    );
    assert_eq!(
        format!("{reader:?}"),
        "InputReader { num_held_events: 3, .. }"
    );

    let mut seen_codes = Vec::new();
    reader
        .discard_pending(|key| {
            seen_codes.push(key.code);
            false
        })
        .unwrap();
    assert_eq!(
        seen_codes,
        [KeyCode::Char('b'), KeyCode::Char('c'), KeyCode::Up]
    );
    assert_eq!(reader.next_event(Duration::ZERO).unwrap(), None);
}

#[test]
fn what_was_read_before_a_failure_is_passed_on_first() {
    let script = ScriptedEvents::new(press_each("abcdefgh"));
    script.0.borrow_mut().is_broken = true;
    let mut reader = create_joining_reader(&script);
    assert_eq!(
        reader.next_event(LONG_WAIT).unwrap(),
        Some(create_paste("abcdefgh"))
    );
    assert!(reader.next_event(LONG_WAIT).is_err());
}

#[test]
fn a_symbol_whose_modifier_is_let_go_first_adds_one_character() {
    let alt_gr = KeyModifiers::CONTROL | KeyModifiers::ALT;
    for (symbol, modifiers, released) in
        [('!', KeyModifiers::SHIFT, '1'), ('@', alt_gr, 'q')]
    {
        let mut keys = paste_as_keys("Wow");
        keys.push(press_with(KeyCode::Char(symbol), modifiers));
        keys.push(release(KeyCode::Char(released)));
        keys.extend(paste_as_keys(" nice"));
        // No key is left down, so a release alone is still a character.
        keys.push(release(KeyCode::Char('界')));
        let expected_text = format!("Wow{symbol} nice界");
        assert_eq!(read_without_waiting(keys), [create_paste(&expected_text)]);
    }
}

#[test]
fn a_character_with_no_release_does_not_stay_down() {
    // crossterm gives a character above U+FFFF as a press alone.
    let mut keys = paste_as_keys("abcdefg");
    keys.push(press(KeyCode::Char('🦀')));
    keys.push(release(KeyCode::Char('界')));
    assert_eq!(read_without_waiting(keys), [create_paste("abcdefg🦀界")]);
}
