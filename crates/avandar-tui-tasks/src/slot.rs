//! One value behind a lock.
//!
//! Under the lock a value is only moved in or out. What a call replaces is
//! handed back, so the app's destructor runs after the lock is free. A lock is
//! therefore never poisoned halfway through a change, and a poisoned one is
//! simply used again.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// A value that one thread leaves and another takes.
pub struct Slot<T>(Mutex<Option<T>>);

impl<T> Slot<T> {
    /// A slot that holds `value`.
    pub const fn new(value: Option<T>) -> Self {
        Self(Mutex::new(value))
    }

    /// Leaves `value` and returns the one it replaced.
    pub fn put(&self, value: T) -> Option<T> {
        self.lock().replace(value)
    }

    /// Takes the value, leaving the slot empty.
    pub fn take(&self) -> Option<T> {
        self.lock().take()
    }

    /// Whether the slot holds a value.
    pub fn is_full(&self) -> bool {
        self.lock().is_some()
    }

    fn lock(&self) -> MutexGuard<'_, Option<T>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<T> Slot<Arc<T>> {
    /// Another handle to the value. The value itself stays.
    pub fn share(&self) -> Option<Arc<T>> {
        self.lock().clone()
    }
}

impl<T> Slot<Vec<T>> {
    /// Adds `items` behind the ones that wait, in one step.
    pub fn append(&self, mut items: Vec<T>) {
        if items.is_empty() {
            return;
        }
        let mut waiting = self.lock();
        match waiting.as_mut() {
            Some(batch) => batch.append(&mut items),
            None => *waiting = Some(items),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_replaced_and_taken_once() {
        let slot = Slot::new(None);
        assert!(!slot.is_full());

        assert_eq!(slot.put(1), None);
        assert_eq!(slot.put(2), Some(1));

        assert!(slot.is_full());
        assert_eq!(slot.take(), Some(2));
        assert_eq!(slot.take(), None);
    }

    #[test]
    fn a_shared_value_stays_in_the_slot() {
        let slot = Slot::new(Some(Arc::new(7)));

        assert_eq!(slot.share().as_deref(), Some(&7));
        assert!(slot.is_full());
    }

    #[test]
    fn appended_items_stand_behind_the_ones_that_wait() {
        let slot = Slot::new(None);
        slot.append(Vec::new());
        assert!(!slot.is_full());

        slot.append(vec![1, 2]);
        slot.append(vec![3]);

        assert_eq!(slot.take(), Some(vec![1, 2, 3]));
    }
}
