//! Which ways to the clipboard are worth trying, best first.

use super::{ClipboardError, NoRouteReason, Osc52Form, TmuxClipboard};
use crate::environment::{HostSystem, TerminalEnvironment};

/// One way to set the clipboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ClipboardRoute {
    /// macOS's own tool.
    Pbcopy,
    /// The tool of wl-clipboard, for Wayland.
    WlCopy,
    /// For X11.
    Xclip,
    /// For X11.
    Xsel,
    /// Windows PowerShell, which WSL can start too.
    PowerShell,
    /// A sequence that asks the terminal, wherever it runs.
    Osc52(Osc52Form),
}

impl ClipboardRoute {
    /// What a person knows it by.
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Pbcopy => "pbcopy",
            Self::WlCopy => "wl-copy",
            Self::Xclip => "xclip",
            Self::Xsel => "xsel",
            Self::PowerShell => "powershell.exe",
            Self::Osc52(_) => "OSC 52",
        }
    }
}

/// What comes first in a local session.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ClipboardPreference {
    /// The system's own tool, inside tmux too, then OSC 52.
    #[default]
    LocalTool,
    /// Inside tmux, OSC 52 only: whoever is attached may sit at another
    /// machine. Outside tmux the same as `LocalTool`.
    TmuxRoute,
}

/// The routes to try, best first. Never empty. Over SSH, OSC 52 only, whatever
/// the preference.
///
/// # Errors
///
/// [`ClipboardError::NoRoute`] with why nothing can work.
pub fn choose_clipboard_routes(
    environment: &TerminalEnvironment,
    tmux: Option<TmuxClipboard>,
    preference: ClipboardPreference,
) -> Result<Vec<ClipboardRoute>, ClipboardError> {
    let is_terminal_only =
        environment.is_ssh || (environment.is_tmux && preference == ClipboardPreference::TmuxRoute);
    let mut routes = if is_terminal_only {
        Vec::new()
    } else {
        list_local_tools(environment)
    };
    match choose_osc52_form(environment, tmux) {
        Ok(form) => routes.push(ClipboardRoute::Osc52(form)),
        Err(reason) if routes.is_empty() => return Err(ClipboardError::NoRoute { reason }),
        Err(_) => {}
    }
    Ok(routes)
}

/// The tools of the system the app runs on.
fn list_local_tools(environment: &TerminalEnvironment) -> Vec<ClipboardRoute> {
    match environment.host {
        HostSystem::MacOs => return vec![ClipboardRoute::Pbcopy],
        HostSystem::Windows => return vec![ClipboardRoute::PowerShell],
        HostSystem::Linux | HostSystem::Wsl | HostSystem::OtherUnix => {}
    }
    let mut tools = Vec::new();
    if environment.host == HostSystem::Wsl {
        tools.push(ClipboardRoute::PowerShell);
    }
    if environment.displays.has_wayland {
        tools.push(ClipboardRoute::WlCopy);
    }
    if environment.displays.has_x11 {
        tools.extend([ClipboardRoute::Xclip, ClipboardRoute::Xsel]);
    }
    tools
}

/// The form that tmux lets through, or why no form can work.
fn choose_osc52_form(
    environment: &TerminalEnvironment,
    tmux: Option<TmuxClipboard>,
) -> Result<Osc52Form, NoRouteReason> {
    if environment.is_dumb() {
        return Err(NoRouteReason::DumbTerminal);
    }
    if !environment.is_tmux {
        return Ok(Osc52Form::Plain);
    }
    // No answer is not a block.
    let Some(tmux) = tmux else {
        return Ok(Osc52Form::PlainAndPassthrough);
    };
    match (tmux.is_passthrough_allowed, tmux.is_set_clipboard_on) {
        (true, true) => Ok(Osc52Form::PlainAndPassthrough),
        (true, false) => Ok(Osc52Form::TmuxPassthrough),
        (false, true) => Ok(Osc52Form::Plain),
        (false, false) if tmux.has_control_client => Ok(Osc52Form::Plain),
        (false, false) => Err(NoRouteReason::BlockedByTmux),
    }
}
