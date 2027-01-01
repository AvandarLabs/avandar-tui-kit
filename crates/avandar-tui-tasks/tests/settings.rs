//! An app makes each settings type from its default and changes the fields.

use std::time::Duration;

use avandar_tui_tasks::{JobSettings, ValueDebounceSettings, WatchSettings};

const SHORT: Duration = Duration::from_millis(50);

#[test]
fn watch_settings_default_to_one_second_between_runs_and_a_two_second_stop_wait() {
    let mut settings = WatchSettings::default();
    assert_eq!(settings.interval, Duration::from_secs(1));
    assert_eq!(settings.stop_wait, Duration::from_secs(2));

    settings.interval = SHORT;

    assert_ne!(settings, WatchSettings::default());
}

#[test]
fn value_debounce_settings_default_to_three_second_waits() {
    let mut settings = ValueDebounceSettings::default();
    assert_eq!(settings.window, Duration::from_secs(3));
    assert_eq!(settings.retry_delay, Duration::from_secs(3));

    settings.window = SHORT;

    assert_ne!(settings, ValueDebounceSettings::default());
}

#[test]
fn job_settings_default_to_a_two_second_drop_wait() {
    let mut settings = JobSettings::default();
    assert_eq!(settings.drop_wait, Duration::from_secs(2));

    settings.drop_wait = SHORT;

    assert_ne!(settings, JobSettings::default());
}

#[cfg(feature = "process")]
#[test]
fn a_child_has_limits_unless_told_otherwise() {
    use avandar_tui_tasks::{OutputOverflow, ProcessInput, ProcessSettings, StreamMode};

    let mut settings = ProcessSettings::default();
    assert_eq!(settings.stdin, ProcessInput::Empty);
    assert_eq!(settings.stdout, StreamMode::Capture);
    assert_eq!(settings.stderr, StreamMode::Capture);
    assert_eq!(settings.output_limit, 65_536);
    assert_eq!(settings.overflow, OutputOverflow::Truncate);
    assert_eq!(settings.line_limit, 8_192);
    assert_eq!(settings.num_lines_kept, 1_000);
    assert_eq!(settings.timeout, None);
    assert_eq!(settings.stream_grace, Duration::from_secs(2));
    assert_eq!(settings.cleanup_budget, Duration::from_secs(1));

    settings.timeout = Some(SHORT);

    assert_ne!(settings, ProcessSettings::default());
}
