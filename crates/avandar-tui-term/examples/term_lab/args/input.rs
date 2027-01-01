//! The options that change how the laboratory reads.

use std::time::Duration;

use avandar_tui_term::input::InputSettings;

/// How the laboratory reads.
#[derive(Debug, Clone, Default)]
pub struct InputOptions {
    paste_gap: Option<Duration>,
    /// How many typed keys have to wait before `d` throws them away.
    pub drain_after: u64,
}

impl InputOptions {
    /// Whether `flag` is one of these and has a value.
    pub fn takes_value(flag: &str) -> bool {
        ["--paste-gap", "--drain-after"].contains(&flag)
    }

    /// Applies `flag`, or says that it is none of these.
    pub fn apply_flag(&mut self, flag: &str, value: &str) -> Result<bool, String> {
        match flag {
            "--paste-gap" => self.paste_gap = Some(read_milliseconds(value)?),
            "--drain-after" => self.drain_after = read_number(value)?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    pub fn create_input_settings(&self) -> InputSettings {
        let mut settings = InputSettings::default();
        if let Some(gap) = self.paste_gap {
            settings.paste_burst.get_or_insert_default().max_gap = gap;
        }
        settings
    }
}

fn read_number(value: &str) -> Result<u64, String> {
    value
        .parse()
        .map_err(|_| format!("'{value}' is not a whole number"))
}

fn read_milliseconds(value: &str) -> Result<Duration, String> {
    read_number(value).map(Duration::from_millis)
}
