//! Settings that the tests of real children share. It stands apart from
//! `mod.rs`, which the library's own tests include too.

use avandar_tui_tasks::ProcessSettings;

use crate::common::LONG;

/// Settings whose waits a test only runs into when it has failed.
pub fn create_patient_settings() -> ProcessSettings {
    let mut settings = ProcessSettings::default();
    settings.stream_grace = LONG;
    settings.cleanup_budget = LONG;
    settings
}
