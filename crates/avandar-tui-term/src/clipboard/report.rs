//! What is known about a copy, and why one failed.

use std::error::Error;
use std::{fmt, io};

use super::ClipboardRoute;

/// What is known about a copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CopyDelivery {
    /// The system's tool took the text and ended without an error.
    Confirmed,
    /// An OSC 52 sequence was written. Whether a terminal or tmux acted on it
    /// cannot be known. The most OSC 52 ever gets, over SSH or not.
    SentUnconfirmed,
}

/// How a copy went.
#[derive(Debug)]
#[non_exhaustive]
pub struct ClipboardReport {
    /// The route that worked.
    pub route: ClipboardRoute,
    /// What is known about it.
    pub delivery: CopyDelivery,
    /// Routes tried before this one.
    pub failures: Vec<RouteFailure>,
}

/// One route that did not work.
#[derive(Debug)]
#[non_exhaustive]
pub struct RouteFailure {
    /// The route.
    pub route: ClipboardRoute,
    /// Why it did not work.
    pub kind: RouteFailureKind,
}

/// Why a route did not work.
#[derive(Debug)]
#[non_exhaustive]
pub enum RouteFailureKind {
    /// There is no such program on this machine.
    NotInstalled,
    /// Starting the tool or writing the text failed.
    Failed {
        /// Why it failed.
        source: io::Error,
    },
    /// The tool ended with this code, or by a signal.
    Exit {
        /// `None` for a signal.
        code: Option<i32>,
    },
    /// The tool did not end in time, and was ended.
    TimedOut,
    /// The text is longer than OSC 52 may carry. Nothing was written.
    TooLarge {
        /// The length of the text.
        bytes: usize,
        /// The longest that is allowed.
        limit: usize,
    },
}

/// Why nothing was copied.
#[derive(Debug)]
#[non_exhaustive]
pub enum ClipboardError {
    /// No route can work here. Nothing was tried.
    NoRoute {
        /// Why not.
        reason: NoRouteReason,
    },
    /// Every route was tried, and none worked.
    AllRoutesFailed {
        /// One for each route, in order. Empty when there was no route.
        failures: Vec<RouteFailure>,
    },
}

/// Why no route can work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum NoRouteReason {
    /// `TERM=dumb` and no local tool.
    DumbTerminal,
    /// tmux answered that it passes neither form on, no client is in control
    /// mode, and no local tool may be used. An app can name `set-clipboard on`
    /// as a way to allow it. The toolkit changes no setting.
    BlockedByTmux,
}

impl fmt::Display for RouteFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} ", self.route.name())?;
        match &self.kind {
            RouteFailureKind::NotInstalled => formatter.write_str("is not installed"),
            RouteFailureKind::Failed { .. } => formatter.write_str("failed"),
            RouteFailureKind::Exit { code: Some(code) } => {
                write!(formatter, "ended with exit code {code}")
            }
            RouteFailureKind::Exit { code: None } => formatter.write_str("was ended by a signal"),
            RouteFailureKind::TimedOut => formatter.write_str("did not end in time"),
            RouteFailureKind::TooLarge { bytes, limit } => {
                write!(formatter, "takes {limit} bytes and the text has {bytes}")
            }
        }
    }
}

impl fmt::Display for ClipboardError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoRoute {
                reason: NoRouteReason::DumbTerminal,
            } => formatter.write_str("This terminal cannot set the clipboard"),
            Self::NoRoute {
                reason: NoRouteReason::BlockedByTmux,
            } => formatter.write_str("tmux does not let an app set the clipboard"),
            Self::AllRoutesFailed { failures } if failures.is_empty() => {
                formatter.write_str("There is no way to set the clipboard")
            }
            Self::AllRoutesFailed { failures } => {
                let failures: Vec<String> = failures.iter().map(ToString::to_string).collect();
                write!(
                    formatter,
                    "Could not set the clipboard: {}",
                    failures.join(", ")
                )
            }
        }
    }
}

impl Error for ClipboardError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        let Self::AllRoutesFailed { failures } = self else {
            return None;
        };
        failures.iter().find_map(|failure| match &failure.kind {
            RouteFailureKind::Failed { source } => Some(source as &(dyn Error + 'static)),
            _ => None,
        })
    }
}
