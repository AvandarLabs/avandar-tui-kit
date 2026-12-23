//! The lab's only platform split: what setup and teardown write, and how
//! mode replies are read. Windows sets mouse modes through the console API,
//! so it writes no bytes and reads no replies.

use std::io;

/// The setup bytes the lab logs after enabling mouse reporting.
#[cfg(unix)]
pub const SETUP_BYTES: &[u8] = ratatui_mouse::ENABLE_MOUSE_REPORTING;
/// The setup bytes the lab logs after enabling mouse reporting.
#[cfg(not(unix))]
pub const SETUP_BYTES: &[u8] = b"";

/// The teardown bytes the lab logs after disabling mouse reporting.
#[cfg(unix)]
pub const TEARDOWN_BYTES: &[u8] = ratatui_mouse::DISABLE_MOUSE_REPORTING;
/// The teardown bytes the lab logs after disabling mouse reporting.
#[cfg(not(unix))]
pub const TEARDOWN_BYTES: &[u8] = b"";

/// The terminal's raw replies to a mode query, read for at most 250 ms.
#[cfg(unix)]
pub fn read_mode_replies() -> io::Result<Vec<u8>> {
    super::query::read_terminal_replies(std::time::Duration::from_millis(250))
}

/// The terminal's raw replies to a mode query: none without a Unix terminal.
#[cfg(not(unix))]
#[expect(
    clippy::unnecessary_wraps,
    reason = "matches the Unix signature, whose terminal read can fail"
)]
pub const fn read_mode_replies() -> io::Result<Vec<u8>> {
    Ok(Vec::new())
}
