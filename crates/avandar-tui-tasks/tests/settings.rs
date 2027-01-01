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
