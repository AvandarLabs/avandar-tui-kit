//! What the presets hold, and what each change does to them.

use super::*;
use crossterm::event::KeyboardEnhancementFlags;

fn list_steps(settings: &TerminalSettings) -> Vec<TerminalStep> {
    plan_steps(settings, UNIX_RULES).0
}

fn write_nothing(writer: &mut dyn Write) -> std::io::Result<()> {
    writer.flush()
}

#[test]
fn the_presets_hold_what_their_names_say() {
    assert_eq!(
        list_steps(&TerminalSettings::full_screen()),
        EVERY_COMMON_STEP[..4]
    );
    assert_eq!(
        list_steps(&TerminalSettings::inline_prompt()),
        [TerminalStep::RawMode, TerminalStep::Paste]
    );
}

#[test]
fn steps_are_added_and_left_out_one_by_one() {
    let settings =
        EVERY_COMMON_STEP
            .into_iter()
            .fold(TerminalSettings::inline_prompt(), |settings, step| {
                let settings = settings.with_step(step);
                assert!(settings.has_step(step));
                assert!(!settings.without_step(step).has_step(step));
                settings
            });
    assert_eq!(list_steps(&settings), EVERY_COMMON_STEP);
}

#[test]
fn the_app_step_needs_its_two_halves() {
    let settings = TerminalSettings::inline_prompt().with_step(TerminalStep::App);
    assert!(!settings.has_step(TerminalStep::App));
    let settings = settings.with_app_step(write_nothing, write_nothing);
    assert!(settings.has_step(TerminalStep::App));
    assert_eq!(list_steps(&settings).last(), Some(&TerminalStep::App));
    assert!(
        !settings
            .without_step(TerminalStep::App)
            .has_step(TerminalStep::App)
    );
}

#[test]
fn keyboard_flags_come_with_their_step() {
    let settings = TerminalSettings::inline_prompt().with_step(TerminalStep::KeyboardFlags);
    assert_eq!(
        settings.keyboard_flags,
        crate::keyboard::DEFAULT_KEYBOARD_FLAGS
    );
    let flags = KeyboardEnhancementFlags::REPORT_EVENT_TYPES;
    let settings = TerminalSettings::inline_prompt().with_keyboard_flags(flags);
    assert!(settings.has_step(TerminalStep::KeyboardFlags));
    assert_eq!(settings.keyboard_flags, flags);
}

#[cfg(feature = "mouse")]
fn create_mouse_settings() -> TerminalSettings {
    TerminalSettings::full_screen()
        .with_step(TerminalStep::Mouse)
        .with_step(TerminalStep::KeyboardFlags)
}

#[cfg(feature = "mouse")]
#[test]
fn the_mouse_comes_after_the_keyboard_flags() {
    let settings = create_mouse_settings();
    let steps = list_steps(&settings);
    assert_eq!(
        steps[steps.len() - 2..],
        [TerminalStep::KeyboardFlags, TerminalStep::Mouse]
    );
}

#[cfg(feature = "mouse")]
#[test]
fn the_mouse_is_never_undone_untried_on_windows() {
    let settings = create_mouse_settings();
    assert!(UNIX_RULES.is_armed_early(TerminalStep::Mouse));
    assert!(!WINDOWS_RULES.is_armed_early(TerminalStep::Mouse));

    let _terminal = lock_terminal();
    let recording = Recording::default();
    recording.fail_takes(&[TerminalStep::Mouse]);
    recording.enter_on(&settings, WINDOWS_RULES).unwrap_err();
    let events = recording.take_events();
    assert!(
        !events.contains(&"-mouse reporting".to_owned()),
        "{events:?}"
    );
    recording.enter_on(&settings, UNIX_RULES).unwrap_err();
    assert!(
        recording
            .take_events()
            .contains(&"-mouse reporting".to_owned())
    );
}
