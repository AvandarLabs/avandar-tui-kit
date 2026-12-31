//! An app makes each settings type from its default and changes the fields.

use std::time::Duration;

use avandar_tui_tasks::WatchSettings;

const SHORT: Duration = Duration::from_millis(50);

#[test]
fn a_watcher_runs_every_second_unless_told_otherwise() {
    let mut settings = WatchSettings::default();
    assert_eq!(settings.interval, Duration::from_secs(1));
    assert_eq!(settings.stop_wait, Duration::from_secs(2));

    settings.interval = SHORT;

    assert_ne!(settings, WatchSettings::default());
}
