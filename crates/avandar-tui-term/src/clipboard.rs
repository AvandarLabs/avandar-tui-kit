//! Copying to the clipboard, and what is known afterwards.

mod osc52;
mod report;
mod routes;
#[cfg(test)]
mod tests;
mod tmux;

pub use osc52::{Osc52Form, build_osc52};
pub use report::{
    ClipboardError, ClipboardReport, CopyDelivery, NoRouteReason, RouteFailure, RouteFailureKind,
};
pub use routes::{ClipboardPreference, ClipboardRoute, choose_clipboard_routes};
pub use tmux::TmuxClipboard;
