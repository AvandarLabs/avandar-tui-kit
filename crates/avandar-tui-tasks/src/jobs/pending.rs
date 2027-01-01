//! Changes shown before they are known to be saved.

use std::collections::BTreeMap;

use super::request::JobId;

/// Changes shown before they are known to be saved, laid over the last data
/// the app read.
///
/// Call [`Self::mark_uncertain`] for a settlement whose result is an error. A
/// snapshot covers the jobs before it only when they ran one after another, so
/// changes that share one of these go through one lane.
#[derive(Debug, Clone)]
pub struct PendingChanges<C> {
    /// In the order of the jobs, oldest first.
    changes: BTreeMap<JobId, PendingChange<C>>,
    /// The newest job whose effect the data is known to show.
    shown_through: Option<JobId>,
}

#[derive(Debug, Clone)]
struct PendingChange<C> {
    change: C,
    is_running: bool,
}

impl<C> PendingChanges<C> {
    /// No change is pending.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            changes: BTreeMap::new(),
            shown_through: None,
        }
    }

    /// Shows `change` for a job that was just accepted.
    pub fn insert(&mut self, id: JobId, change: C) {
        self.changes.insert(
            id,
            PendingChange {
                change,
                is_running: true,
            },
        );
    }

    /// The job succeeded. The change stays until the data shows it.
    pub fn confirm(&mut self, id: JobId) {
        self.settle(id);
    }

    /// The job failed and changed nothing: the change disappears.
    pub fn roll_back(&mut self, id: JobId) {
        self.changes.remove(&id);
    }

    /// Nobody knows whether the job took effect. The change stays until the
    /// data answers.
    pub fn mark_uncertain(&mut self, id: JobId) {
        self.settle(id);
    }

    /// The app read fresh data on its own. Confirmed and uncertain changes
    /// disappear, and jobs still running keep theirs.
    ///
    /// The data must have been read after every job whose change was confirmed
    /// or marked uncertain had ended.
    pub fn observe_reload(&mut self) {
        self.changes.retain(|_, pending| pending.is_running);
    }

    /// Data arrived that was read after job `through` finished. Confirmed and
    /// uncertain changes up to that job disappear, including ones confirmed
    /// later.
    pub fn observe_snapshot(&mut self, through: JobId) {
        self.shown_through = self.shown_through.max(Some(through));
        let shown_through = self.shown_through;
        self.changes
            .retain(|id, pending| pending.is_running || Some(*id) > shown_through);
    }

    /// `data` with every pending change applied, oldest job first.
    ///
    /// `data` may already include a pending change, so applying that change
    /// again must leave it as it is.
    pub fn apply_to<D>(&self, data: D, mut apply: impl FnMut(D, &C) -> D) -> D {
        self.changes
            .values()
            .fold(data, |data, pending| apply(data, &pending.change))
    }

    /// Whether no change is pending.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }

    /// The job ended. Its change goes when the data shows the job already,
    /// and waits for the data otherwise.
    fn settle(&mut self, id: JobId) {
        if Some(id) <= self.shown_through {
            self.changes.remove(&id);
        } else if let Some(pending) = self.changes.get_mut(&id) {
            pending.is_running = false;
        }
    }
}

impl<C> Default for PendingChanges<C> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Three changes of three running jobs.
    fn create_three_changes() -> PendingChanges<&'static str> {
        let mut changes = PendingChanges::new();
        changes.insert(JobId(2), "b");
        changes.insert(JobId(1), "a");
        changes.insert(JobId(3), "c");
        changes
    }

    fn build_shown_text(changes: &PendingChanges<&'static str>) -> String {
        changes.apply_to(String::from("data"), |shown, change| {
            format!("{shown} {change}")
        })
    }

    #[test]
    fn changes_apply_from_the_oldest_job_to_the_newest() {
        assert_eq!(build_shown_text(&create_three_changes()), "data a b c");
        assert_eq!(build_shown_text(&PendingChanges::default()), "data");
    }

    #[test]
    fn a_confirmed_change_stays_until_a_snapshot_shows_it() {
        let mut changes = create_three_changes();
        changes.confirm(JobId(1));
        changes.confirm(JobId(2));
        assert_eq!(build_shown_text(&changes), "data a b c");

        changes.observe_snapshot(JobId(1));

        assert_eq!(build_shown_text(&changes), "data b c");
    }

    #[test]
    fn a_change_confirmed_after_its_snapshot_goes_at_once() {
        let mut changes = create_three_changes();
        changes.observe_snapshot(JobId(2));
        assert_eq!(build_shown_text(&changes), "data a b c");

        changes.confirm(JobId(1));
        changes.mark_uncertain(JobId(2));

        assert_eq!(build_shown_text(&changes), "data c");
    }

    #[test]
    fn a_failed_change_disappears_and_an_uncertain_one_waits() {
        let mut changes = create_three_changes();
        changes.roll_back(JobId(1));
        changes.mark_uncertain(JobId(2));
        assert_eq!(build_shown_text(&changes), "data b c");

        changes.observe_snapshot(JobId(2));

        assert_eq!(build_shown_text(&changes), "data c");
        assert!(!changes.is_empty());
    }

    #[test]
    fn a_reload_of_its_own_keeps_what_still_runs() {
        let mut changes = create_three_changes();
        changes.confirm(JobId(1));
        changes.mark_uncertain(JobId(2));

        changes.observe_reload();

        assert_eq!(build_shown_text(&changes), "data c");
        changes.confirm(JobId(3));
        assert_eq!(build_shown_text(&changes), "data c");
        changes.observe_reload();
        assert!(changes.is_empty());
    }

    #[test]
    fn a_late_old_snapshot_moves_nothing_backward() {
        let mut changes = create_three_changes();
        changes.observe_snapshot(JobId(3));
        changes.observe_snapshot(JobId(1));

        changes.confirm(JobId(3));

        assert_eq!(build_shown_text(&changes), "data a b");
    }
}
