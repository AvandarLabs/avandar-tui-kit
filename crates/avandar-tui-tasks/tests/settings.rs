//! An app makes each settings type from its default and changes the fields.

use std::time::Duration;

use avandar_tui_tasks::{ValueDebounceSettings, WatchSettings};

const SHORT: Duration = Duration::from_millis(50);

#[test]
fn a_watcher_runs_every_second_unless_told_otherwise() {
    let mut settings = WatchSettings::default();
    assert_eq!(settings.interval, Duration::from_secs(1));
    assert_eq!(settings.stop_wait, Duration::from_secs(2));

    settings.interval = SHORT;

    assert_ne!(settings, WatchSettings::default());
}

#[test]
fn a_value_settles_after_three_seconds_unless_told_otherwise() {
    let mut settings = ValueDebounceSettings::default();
    assert_eq!(settings.window, Duration::from_secs(3));
    assert_eq!(settings.retry_delay, Duration::from_secs(3));

    settings.window = SHORT;

    assert_ne!(settings, ValueDebounceSettings::default());
}
