//! What to do about a child that ended. Pure decisions: no clock, no process,
//! no pane.

use std::{
    collections::HashSet,
    hash::Hash,
    time::{Duration, Instant},
};

use crate::PaneStatus;

/// When a child counts as started, and what follows an ordinary end.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SupervisorSettings {
    /// How long a child must be seen running to count as started. Default: 5 s.
    pub startup_grace: Duration,
    /// Whether a started child that ended is started again. Default: `false`.
    pub should_relaunch: bool,
}

impl Default for SupervisorSettings {
    fn default() -> Self {
        Self {
            startup_grace: Duration::from_secs(5),
            should_relaunch: false,
        }
    }
}

/// Watches one pane. `Id` names a conversation that can be resumed. An app
/// that resumes nothing uses `()`.
///
/// ```
/// use std::time::Instant;
///
/// use avandar_tui_pty::{
///     PaneEnding, PaneExit, PaneStatus, PaneSupervisor, SupervisorSettings,
/// };
///
/// let mut supervisor = PaneSupervisor::<()>::new(SupervisorSettings::default());
/// let now = Instant::now();
/// supervisor.note_spawned(None, now);
///
/// let status = PaneStatus::Exited(PaneExit::new(Some(1), None));
/// let ending = supervisor.observe(Some(&status), false, now);
///
/// assert_eq!(ending, Some(PaneEnding::StartupFailed));
/// ```
#[derive(Debug, Clone)]
pub struct PaneSupervisor<Id> {
    settings: SupervisorSettings,
    phase: Phase<Id>,
    refused_ids: HashSet<Id>,
}

/// How far the latest child got.
#[derive(Debug, Clone)]
enum Phase<Id> {
    /// There is nothing to decide: no child, or its end was reported.
    Settled,
    Starting {
        resumed: Option<Id>,
        /// `None` when the grace is too long for the clock to reach.
        grace_ends_at: Option<Instant>,
        was_submitted_to: bool,
    },
    Started,
}

impl<Id: Clone + Eq + Hash> PaneSupervisor<Id> {
    /// A supervisor that has seen no child yet.
    #[must_use]
    pub fn new(settings: SupervisorSettings) -> Self {
        Self {
            settings,
            phase: Phase::Settled,
            refused_ids: HashSet::new(),
        }
    }

    /// A child was started. `resumed` is the conversation it was asked to
    /// continue.
    pub fn note_spawned(&mut self, resumed: Option<Id>, now: Instant) {
        self.phase = Phase::Starting {
            resumed,
            grace_ends_at: now.checked_add(self.settings.startup_grace),
            was_submitted_to: false,
        };
    }

    /// Something was submitted to the child. From here on its output can hold
    /// the user's own words, so no refusal is believed.
    pub const fn note_submitted(&mut self) {
        if let Phase::Starting {
            was_submitted_to, ..
        } = &mut self.phase
        {
            *was_submitted_to = true;
        }
    }

    /// The app ended the child itself. There is nothing to decide.
    pub fn note_stopped(&mut self) {
        self.phase = Phase::Settled;
    }

    /// What to do now. Each end is reported once. `is_refusal_proven` says
    /// that something besides the exit shows the child refused to resume.
    pub fn observe(
        &mut self,
        status: Option<&PaneStatus>,
        is_refusal_proven: bool,
        now: Instant,
    ) -> Option<PaneEnding<Id>> {
        let is_success = match status? {
            PaneStatus::Running => {
                self.note_running(now);
                return None;
            }
            // The child may still be running, so its pane stays open.
            PaneStatus::Unknown => return None,
            PaneStatus::Lost => {
                return match std::mem::replace(&mut self.phase, Phase::Settled) {
                    Phase::Settled => None,
                    Phase::Starting { .. } | Phase::Started => Some(PaneEnding::Lost),
                };
            }
            PaneStatus::Exited(exit) => exit.is_success(),
        };
        match std::mem::replace(&mut self.phase, Phase::Settled) {
            Phase::Settled => None,
            Phase::Started if self.settings.should_relaunch => Some(PaneEnding::Relaunch),
            Phase::Started => Some(PaneEnding::Close),
            Phase::Starting { .. } if is_success => Some(PaneEnding::Close),
            Phase::Starting {
                resumed: Some(refused),
                was_submitted_to: false,
                ..
            } if is_refusal_proven => {
                self.refuse(refused.clone());
                Some(PaneEnding::RelaunchFresh { refused })
            }
            Phase::Starting { .. } => Some(PaneEnding::StartupFailed),
        }
    }

    /// When a starting child will count as started. `None` when no child is
    /// starting, or when the grace is too long for the clock to reach. Such a
    /// child never counts as started.
    ///
    /// It stays in the past until the child is seen running or its end is
    /// observed, so do not wait on it alone.
    #[must_use]
    pub const fn next_deadline(&self) -> Option<Instant> {
        match self.phase {
            Phase::Starting { grace_ends_at, .. } => grace_ends_at,
            Phase::Settled | Phase::Started => None,
        }
    }

    /// Remembers that `id` cannot be resumed.
    pub fn refuse(&mut self, id: Id) {
        self.refused_ids.insert(id);
    }

    /// Whether `id` was refused before.
    #[must_use]
    pub fn was_refused(&self, id: &Id) -> bool {
        self.refused_ids.contains(id)
    }

    fn note_running(&mut self, now: Instant) {
        if self.next_deadline().is_some_and(|deadline| now >= deadline) {
            self.phase = Phase::Started;
        }
    }
}

/// What the end of a child calls for.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaneEnding<Id> {
    /// An ordinary end. Close the pane, or show that it ended.
    Close,
    /// An ordinary end, and the settings ask for a new child in place.
    Relaunch,
    /// It refused to resume. Start a new conversation. `refused` is already
    /// remembered here. Pass it to the supervisors of other panes that share
    /// conversations.
    RelaunchFresh {
        /// The conversation it would not continue.
        refused: Id,
    },
    /// It never got going. Starting it again would likely fail again.
    StartupFailed,
    /// Something else collected it, so how it ended is not known. Tell the
    /// user, and do not start it again by itself.
    Lost,
}

#[cfg(test)]
mod tests;
