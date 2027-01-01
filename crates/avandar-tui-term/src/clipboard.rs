//! Copying to the clipboard, and what is known afterwards.
//!
//! ```no_run
//! use avandar_tui_term::clipboard::{
//!     ClipboardPreference, ClipboardSettings, CopyDelivery, choose_clipboard_routes,
//!     copy_to_clipboard,
//! };
//! use avandar_tui_term::environment::TerminalEnvironment;
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let environment = TerminalEnvironment::detect();
//! let routes = choose_clipboard_routes(&environment, None, ClipboardPreference::default())?;
//! let settings = ClipboardSettings::default();
//! let report = copy_to_clipboard("text", &routes, &mut std::io::stdout(), &settings)?;
//! println!("{}", match report.delivery {
//!     CopyDelivery::Confirmed => "copied",
//!     CopyDelivery::SentUnconfirmed => "sent to the terminal, not confirmed",
//! });
//! # Ok(())
//! # }
//! ```
//!
//! Inside tmux, ask it first with [`probe_tmux_clipboard`] and pass on what it
//! says.

use std::io::{self, Write};
use std::time::Duration;

mod osc52;
mod report;
mod routes;
#[cfg(test)]
mod tests;
mod tmux;
mod tools;

pub use osc52::{Osc52Form, build_osc52};
pub use report::{
    ClipboardError, ClipboardReport, CopyDelivery, NoRouteReason, RouteFailure, RouteFailureKind,
};
pub use routes::{ClipboardPreference, ClipboardRoute, choose_clipboard_routes};
pub use tmux::{TmuxClipboard, probe_tmux_clipboard};

use tools::Tool;

/// The limits of one copy.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ClipboardSettings {
    /// How long one tool may take before it is ended. 2 s.
    pub command_timeout: Duration,
    /// The most text OSC 52 carries, before encoding. 74,000 bytes.
    pub max_osc52_bytes: usize,
}

impl Default for ClipboardSettings {
    fn default() -> Self {
        Self {
            command_timeout: Duration::from_secs(2),
            max_osc52_bytes: 74_000,
        }
    }
}

/// Tries `routes` in order until a tool confirms the copy or an OSC 52 sequence
/// has been written.
///
/// `writer` is the terminal, used only by OSC 52. Blocks for at most
/// `command_timeout` per tool. Text over `max_osc52_bytes` is refused for an
/// OSC 52 route before its first byte is written.
///
/// # Errors
///
/// [`ClipboardError::AllRoutesFailed`] with every failure, in order.
pub fn copy_to_clipboard(
    text: &str,
    routes: &[ClipboardRoute],
    writer: &mut impl Write,
    settings: &ClipboardSettings,
) -> Result<ClipboardReport, ClipboardError> {
    copy_with_tools(text, routes, writer, settings, tools::find_tool)
}

/// The same over any set of tools.
fn copy_with_tools(
    text: &str,
    routes: &[ClipboardRoute],
    writer: &mut impl Write,
    settings: &ClipboardSettings,
    find_tool: impl Fn(ClipboardRoute) -> Option<Tool>,
) -> Result<ClipboardReport, ClipboardError> {
    let mut failures = Vec::new();
    for &route in routes {
        let result = match (route, find_tool(route)) {
            (ClipboardRoute::Osc52(form), _) => {
                write_osc52(text, form, writer, settings).map(|()| CopyDelivery::SentUnconfirmed)
            }
            (_, Some(tool)) => tool
                .copy(text, settings.command_timeout)
                .map(|()| CopyDelivery::Confirmed),
            (_, None) => Err(RouteFailureKind::NotInstalled),
        };
        match result {
            Ok(delivery) => {
                return Ok(ClipboardReport {
                    route,
                    delivery,
                    failures,
                });
            }
            Err(kind) => failures.push(RouteFailure { route, kind }),
        }
    }
    Err(ClipboardError::AllRoutesFailed { failures })
}

fn write_osc52(
    text: &str,
    form: Osc52Form,
    writer: &mut impl Write,
    settings: &ClipboardSettings,
) -> Result<(), RouteFailureKind> {
    let limit = settings.max_osc52_bytes;
    if text.len() > limit {
        return Err(RouteFailureKind::TooLarge {
            bytes: text.len(),
            limit,
        });
    }
    writer
        .write_all(&build_osc52(text, form))
        .and_then(|()| writer.flush())
        .map_err(|source: io::Error| RouteFailureKind::Failed { source })
}
