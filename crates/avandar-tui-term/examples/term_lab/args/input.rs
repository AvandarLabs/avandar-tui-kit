//! The options that change how the laboratory reads, asks and copies.

use std::time::Duration;

use avandar_tui_term::clipboard::ClipboardPreference;
use avandar_tui_term::colors::BackgroundSettings;
use avandar_tui_term::input::InputSettings;

/// How much longer than its own wait the laboratory listens for a late answer,
/// so that a busy machine loses none.
const LATE_ANSWER_WINDOW: Duration = Duration::from_secs(10);

/// What `c` copies, by the name an option has for it.
const COPIED_TEXTS: [(&str, &str); 4] = [
    ("lines", "term_lab copy: é 界 🦀\nand a second line"),
    ("accent", "é"),
    ("letter", "a"),
    (
        "blank",
        "term_lab copy: a blank line\n\nand one at the end\n",
    ),
];

/// How the laboratory reads, asks and copies.
#[derive(Debug, Clone)]
pub struct InputOptions {
    pub should_ask_background: bool,
    background_wait: Option<Duration>,
    paste_gap: Option<Duration>,
    pub clipboard_preference: ClipboardPreference,
    pub copied_text: &'static str,
    /// How many typed keys have to wait before `d` throws them away.
    pub drain_after: u64,
}

impl Default for InputOptions {
    fn default() -> Self {
        Self {
            should_ask_background: false,
            background_wait: None,
            paste_gap: None,
            clipboard_preference: ClipboardPreference::LocalTool,
            copied_text: COPIED_TEXTS[0].1,
            drain_after: 0,
        }
    }
}

impl InputOptions {
    /// Whether `flag` is one of these and has a value.
    pub fn takes_value(flag: &str) -> bool {
        [
            "--background-wait",
            "--paste-gap",
            "--clipboard-preference",
            "--clipboard-text",
            "--drain-after",
        ]
        .contains(&flag)
    }

    /// Applies `flag`, or says that it is none of these.
    pub fn apply_flag(&mut self, flag: &str, value: &str) -> Result<bool, String> {
        match flag {
            "--ask-background" => self.should_ask_background = true,
            "--background-wait" => self.background_wait = Some(read_milliseconds(value)?),
            "--paste-gap" => self.paste_gap = Some(read_milliseconds(value)?),
            "--drain-after" => self.drain_after = read_number(value)?,
            "--clipboard-preference" => {
                self.clipboard_preference = match value {
                    "local-tool" => ClipboardPreference::LocalTool,
                    "tmux-route" => ClipboardPreference::TmuxRoute,
                    _ => return Err(format!("unknown preference '{value}'")),
                }
            }
            "--clipboard-text" => {
                self.copied_text = COPIED_TEXTS
                    .iter()
                    .find(|(name, _)| *name == value)
                    .map(|(_, text)| *text)
                    .ok_or_else(|| format!("unknown text '{value}'"))?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    pub fn create_background_settings(&self) -> BackgroundSettings {
        let mut settings = BackgroundSettings::default();
        settings.wait = self.background_wait.unwrap_or(settings.wait);
        settings.listen_window = settings.wait + LATE_ANSWER_WINDOW;
        settings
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
