//! Copying a text, and logging everything that is known about it.

use std::io::{self, Write};
use std::time::{Duration, Instant};

use avandar_tui_term::clipboard::{
    ClipboardError, ClipboardPreference, ClipboardReport, ClipboardRoute, ClipboardSettings,
    CopyDelivery, Osc52Form, RouteFailure, choose_clipboard_routes, copy_to_clipboard,
    probe_tmux_clipboard,
};
use avandar_tui_term::environment::TerminalEnvironment;
use serde_json::{Value, json};

use super::log::Log;

/// One byte more than OSC 52 may carry.
pub const TOO_LONG_LENGTH: usize = 74_001;

/// Longer than tmux or a tool needs on a busy machine.
const PATIENT: Duration = Duration::from_secs(20);

/// Copies `text` by the routes that `preference` leads to, as an app would.
pub fn copy_text(
    text: &str,
    preference: ClipboardPreference,
    writer: &mut impl Write,
    log: &Log,
) -> io::Result<()> {
    let environment = TerminalEnvironment::detect();
    let tmux = environment
        .is_tmux
        .then(|| probe_tmux_clipboard(PATIENT))
        .flatten();
    let mut settings = ClipboardSettings::default();
    let routes = choose_clipboard_routes(&environment, tmux, preference);
    let mut names = Vec::new();
    let mut elapsed = Duration::ZERO;
    let result = routes.and_then(|routes| {
        names.extend(routes.iter().copied().map(route_to_name));
        // A copy by PowerShell is held to the library's own limit: a longer one
        // would show nothing about what an app gets.
        if !routes.contains(&ClipboardRoute::PowerShell) {
            settings.command_timeout = PATIENT;
        }
        let started_at = Instant::now();
        let result = copy_to_clipboard(text, &routes, writer, &settings);
        // Through the end of the tool and of its writer.
        elapsed = started_at.elapsed();
        result
    });
    let mut record = create_clipboard_record(&names, &result);
    record["timeout_ms"] = json!(settings.command_timeout.as_millis());
    record["elapsed_ms"] = json!(elapsed.as_millis());
    log.record(record)
}

fn create_clipboard_record(
    routes: &[&str],
    result: &Result<ClipboardReport, ClipboardError>,
) -> Value {
    match result {
        Ok(report) => json!({
            "kind": "clipboard",
            "routes": routes,
            "route": route_to_name(report.route),
            "delivery": match report.delivery {
                CopyDelivery::Confirmed => "confirmed",
                CopyDelivery::SentUnconfirmed => "sent-unconfirmed",
            },
            "failures": list_failures(&report.failures),
            "error": null,
        }),
        Err(error) => json!({
            "kind": "clipboard",
            "routes": routes,
            "route": null,
            "delivery": null,
            "failures": match error {
                ClipboardError::AllRoutesFailed { failures } => list_failures(failures),
                _ => Vec::new(),
            },
            "error": error.to_string(),
        }),
    }
}

fn list_failures(failures: &[RouteFailure]) -> Vec<String> {
    failures.iter().map(ToString::to_string).collect()
}

const fn route_to_name(route: ClipboardRoute) -> &'static str {
    match route {
        ClipboardRoute::Pbcopy => "pbcopy",
        ClipboardRoute::WlCopy => "wl-copy",
        ClipboardRoute::Xclip => "xclip",
        ClipboardRoute::Xsel => "xsel",
        ClipboardRoute::PowerShell => "powershell.exe",
        ClipboardRoute::Osc52(Osc52Form::Plain) => "osc52-plain",
        ClipboardRoute::Osc52(Osc52Form::TmuxPassthrough) => "osc52-passthrough",
        ClipboardRoute::Osc52(Osc52Form::PlainAndPassthrough) => "osc52-both",
        _ => "unknown",
    }
}
