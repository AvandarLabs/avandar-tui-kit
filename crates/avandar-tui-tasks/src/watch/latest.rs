//! A slot that always holds the newest value.

use std::{fmt, sync::Arc};

use crate::slot::Slot;

/// A shared slot holding the latest value. Clones share it.
///
/// Values are handed out as [`Arc`], so reading a large one on every frame
/// copies nothing, and two reads can be compared with [`Arc::ptr_eq`].
pub struct LatestValue<T> {
    slot: Arc<Slot<Arc<T>>>,
}

impl<T> LatestValue<T> {
    /// A slot with a starting value, which no watcher needs to feed.
    #[must_use]
    pub fn new(value: Option<T>) -> Self {
        Self {
            slot: Arc::new(Slot::new(value.map(Arc::new))),
        }
    }

    /// The latest value.
    #[must_use]
    pub fn latest(&self) -> Option<Arc<T>> {
        self.slot.share()
    }

    /// Replaces the value.
    pub fn publish(&self, value: T) {
        drop(self.slot.put(Arc::new(value)));
    }
}

impl<T> Clone for LatestValue<T> {
    fn clone(&self) -> Self {
        Self {
            slot: Arc::clone(&self.slot),
        }
    }
}

impl<T> Default for LatestValue<T> {
    fn default() -> Self {
        Self::new(None)
    }
}

impl<T> fmt::Debug for LatestValue<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LatestValue")
            .field("has_value", &self.slot.is_full())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clones_see_what_one_of_them_publishes() {
        let latest = LatestValue::new(Some(1));
        let reader = latest.clone();
        assert_eq!(reader.latest().as_deref(), Some(&1));

        latest.publish(2);

        assert_eq!(reader.latest().as_deref(), Some(&2));
    }

    #[test]
    fn two_reads_without_a_change_share_one_value() {
        let latest = LatestValue::new(Some(String::from("large")));
        let first = latest.latest().unwrap();

        assert!(Arc::ptr_eq(&first, &latest.latest().unwrap()));
        latest.publish(String::from("large"));
        assert!(!Arc::ptr_eq(&first, &latest.latest().unwrap()));
    }

    #[test]
    fn an_empty_slot_has_no_value() {
        let latest = LatestValue::<i32>::default();

        assert!(latest.latest().is_none());
        assert_eq!(format!("{latest:?}"), "LatestValue { has_value: false }");
    }
}
