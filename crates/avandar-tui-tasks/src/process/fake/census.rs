//! Counts the keepers and the children of one test.

use std::{
    cell::RefCell,
    process::ExitStatus,
    sync::{Arc, Condvar, Mutex, PoisonError},
};

use super::super::{
    common::LONG,
    group::{Group, Left, Look, SignalOutcome},
};

/// What one test has running. Clones share the numbers, and no other test
/// changes them.
#[derive(Clone, Default)]
pub struct Census(Arc<Shared>);

#[derive(Default)]
struct Shared {
    counts: Mutex<Counts>,
    has_changed: Condvar,
}

/// A snapshot of a census, which tests read and wait on to see what keepers
/// did.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    /// Threads that looked at a child and have not ended.
    pub live_keepers: usize,
    /// Children that nobody collected.
    pub uncollected_children: usize,
    /// Children that were collected.
    pub num_collected: usize,
    /// Times a child's group was told to end.
    pub num_signals: usize,
}

thread_local! {
    /// Goes with the thread, and not with what the thread ran.
    static STAY: RefCell<Option<Stay>> = const { RefCell::new(None) };
}

/// A keeper's thread, as long as it is there.
struct Stay(Census);

impl Drop for Stay {
    fn drop(&mut self) {
        self.0.change(|counts| counts.live_keepers -= 1);
    }
}

impl Census {
    /// Counts what is done to this child, and the thread that does it.
    pub fn count(&self, group: Box<dyn Group>) -> Box<dyn Group> {
        self.change(|counts| counts.uncollected_children += 1);
        Box::new(Counted {
            group,
            census: self.clone(),
        })
    }

    /// The numbers as they are now.
    pub fn counts(&self) -> Counts {
        *self.0.counts.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits until `is_true`. Returns whether it is.
    pub fn wait_until(&self, is_true: impl Fn(&Counts) -> bool) -> bool {
        // The wait gives up only while `is_true` still is not.
        !self
            .0
            .has_changed
            .wait_timeout_while(
                self.0.counts.lock().unwrap_or_else(PoisonError::into_inner),
                LONG,
                |counts| !is_true(counts),
            )
            .unwrap_or_else(PoisonError::into_inner)
            .1
            .timed_out()
    }

    /// Waits until every child is collected and every keeper's thread is gone.
    pub fn wait_until_empty(&self) {
        let is_empty =
            |counts: &Counts| counts.live_keepers == 0 && counts.uncollected_children == 0;
        assert!(self.wait_until(is_empty), "left: {:?}", self.counts());
    }

    /// Waits until the only keeper has acted on all it could know when this was
    /// called, or has collected its child.
    ///
    /// The next signal can belong to a pass that began before the call. The one
    /// after it does not, and a third comes only once that pass is over.
    pub fn wait_for_a_whole_pass(&self) {
        let num_signals = self.counts().num_signals + 3;
        let is_over =
            |counts: &Counts| counts.num_signals >= num_signals || counts.uncollected_children == 0;
        assert!(self.wait_until(is_over), "the keeper did nothing");
    }

    fn change(&self, change: impl FnOnce(&mut Counts)) {
        let mut counts = self.0.counts.lock().unwrap_or_else(PoisonError::into_inner);
        change(&mut counts);
        drop(counts);
        self.0.has_changed.notify_all();
    }

    /// Counts the calling thread, once, until it ends.
    fn enter(&self) {
        STAY.with_borrow_mut(|stay| {
            if stay.is_none() {
                self.change(|counts| counts.live_keepers += 1);
                *stay = Some(Stay(self.clone()));
            }
        });
    }
}

struct Counted {
    group: Box<dyn Group>,
    census: Census,
}

impl Group for Counted {
    fn look(&mut self) -> Look {
        self.census.enter();
        self.group.look()
    }

    fn end(&mut self) -> SignalOutcome {
        self.census.change(|counts| counts.num_signals += 1);
        self.group.end()
    }

    fn has_reached_somebody(&self) -> bool {
        self.group.has_reached_somebody()
    }

    fn who_is_left(&mut self) -> Left {
        self.group.who_is_left()
    }

    fn num_looks_needed(&self) -> u32 {
        self.group.num_looks_needed()
    }

    fn collect(&mut self) -> Option<ExitStatus> {
        let status = self.group.collect();
        if status.is_some() {
            self.census.change(|counts| {
                counts.num_collected += 1;
                counts.uncollected_children -= 1;
            });
        }
        status
    }
}
