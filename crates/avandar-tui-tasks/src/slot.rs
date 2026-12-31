//! One value behind a lock.
//!
//! Under the lock a value is only moved in or out. What a call replaces is
//! handed back, so the app's destructor runs after the lock is free. A lock is
//! therefore never poisoned halfway through a change, and a poisoned one is
//! simply used again.

use std::sync::{Mutex, MutexGuard, PoisonError};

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

    fn lock(&self) -> MutexGuard<'_, Option<T>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_replaced_and_taken_once() {
        let slot = Slot::new(None);
        assert_eq!(slot.put(1), None);
        assert_eq!(slot.put(2), Some(1));

        assert_eq!(slot.take(), Some(2));
        assert_eq!(slot.take(), None);
    }
}
