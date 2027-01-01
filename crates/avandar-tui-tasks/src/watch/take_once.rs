//! A slot for requests that one thread leaves and another takes.

use std::{fmt, sync::Arc};

use crate::slot::Slot;

/// A request one thread leaves and another takes, once. Clones share it.
///
/// Requests that add up travel as a list, and [`Self::append`] adds to it in
/// one step:
///
/// ```
/// use avandar_tui_tasks::TakeOnce;
///
/// let to_send = TakeOnce::new();
/// to_send.append(vec!["first", "second"]);
/// to_send.append(vec!["third"]);
///
/// assert_eq!(to_send.take(), Some(vec!["first", "second", "third"]));
/// assert_eq!(to_send.take(), None);
/// ```
pub struct TakeOnce<T> {
    slot: Arc<Slot<T>>,
}

impl<T> TakeOnce<T> {
    /// An empty slot.
    #[must_use]
    pub fn new() -> Self {
        Self {
            slot: Arc::new(Slot::new(None)),
        }
    }

    /// Leaves a request. Returns the one it replaced, if nobody took it.
    pub fn put(&self, request: T) -> Option<T> {
        self.slot.put(request)
    }

    /// Takes the request, leaving the slot empty.
    #[must_use]
    pub fn take(&self) -> Option<T> {
        self.slot.take()
    }

    /// Whether a request is waiting.
    #[must_use]
    pub fn is_waiting(&self) -> bool {
        self.slot.is_full()
    }
}

/// A slot for requests that add up.
///
/// However producers and takers interleave: a take gets all of a batch or none
/// of it, and every appended item is returned by exactly one take, unless a
/// [`TakeOnce::put`] replaces it first and returns it. Items keep their order
/// within a call, and calls keep theirs within a thread.
impl<T> TakeOnce<Vec<T>> {
    /// Adds `items` behind those still waiting, in one step. An empty batch
    /// changes nothing.
    pub fn append(&self, items: Vec<T>) {
        self.slot.append(items);
    }
}

impl<T> Clone for TakeOnce<T> {
    fn clone(&self) -> Self {
        Self {
            slot: Arc::clone(&self.slot),
        }
    }
}

impl<T> Default for TakeOnce<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> fmt::Debug for TakeOnce<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TakeOnce")
            .field("is_waiting", &self.is_waiting())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use std::{
        panic::{AssertUnwindSafe, catch_unwind},
        sync::{
            Barrier,
            mpsc::{self, TryRecvError},
        },
        thread,
    };

    use super::*;

    const NUM_BATCHES: usize = 20_000;

    /// An item of a numbered batch.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct Item {
        producer: usize,
        batch: usize,
        position: usize,
    }

    fn build_batch(producer: usize, batch: usize) -> Vec<Item> {
        (0..3)
            .map(|position| Item {
                producer,
                batch,
                position,
            })
            .collect()
    }

    /// Takes without a pause until every producer is gone, then once more.
    fn take_everything(slot: &TakeOnce<Vec<Item>>, producers: &mpsc::Receiver<()>) -> Vec<Item> {
        let mut taken = Vec::new();
        loop {
            // Asked first: only a take that comes after the last producer may
            // find the slot empty for good.
            let is_last_take = producers.try_recv() == Err(TryRecvError::Disconnected);
            match slot.take() {
                Some(mut items) => {
                    // Looked at per take: joined up, a split batch would pass.
                    assert_eq!(items.len() % 3, 0, "a take split a batch");
                    taken.append(&mut items);
                }
                None if is_last_take => return taken,
                None => {}
            }
        }
    }

    #[test]
    fn a_request_is_taken_once_and_a_replaced_one_comes_back() {
        let slot = TakeOnce::new();
        let producer = slot.clone();
        assert!(!slot.is_waiting());

        assert_eq!(producer.put("first"), None);
        assert_eq!(producer.put("second"), Some("first"));

        assert!(slot.is_waiting());
        assert_eq!(slot.take(), Some("second"));
        assert_eq!(slot.take(), None);
    }

    #[test]
    fn put_replaces_everything_that_was_appended() {
        let slot = TakeOnce::new();
        slot.append(vec![1]);
        slot.append(vec![2]);
        slot.append(Vec::new());

        assert_eq!(slot.put(vec![3]), Some(vec![1, 2]));
        assert_eq!(slot.take(), Some(vec![3]));

        slot.append(Vec::new());
        assert!(!slot.is_waiting());
    }

    #[test]
    fn two_producers_and_a_taker_lose_and_double_nothing() {
        let slot = TakeOnce::new();
        let start = Barrier::new(3);
        let (is_producing, producers) = mpsc::channel::<()>();
        let taken = thread::scope(|scope| {
            for producer in 0..2 {
                let (slot, start) = (&slot, &start);
                let is_producing = is_producing.clone();
                scope.spawn(move || {
                    start.wait();
                    for batch in 0..NUM_BATCHES {
                        slot.append(build_batch(producer, batch));
                    }
                    drop(is_producing);
                });
            }
            drop(is_producing);
            start.wait();
            take_everything(&slot, &producers)
        });

        let mut num_batches = [0, 0];
        for batch in taken.chunks(3) {
            let producer = batch[0].producer;
            // Whole, not doubled, not lost, and in this producer's order.
            assert_eq!(batch, build_batch(producer, num_batches[producer]));
            num_batches[producer] += 1;
        }
        assert_eq!(num_batches, [NUM_BATCHES, NUM_BATCHES]);
    }

    #[test]
    fn a_producer_that_panics_while_making_its_batch_changes_nothing() {
        let slot = TakeOnce::new();
        slot.append(vec![1]);
        let producer = slot.clone();
        let build = |number: i32| {
            assert!(number < 4, "no such item");
            number
        };

        let result = thread::spawn(move || {
            producer.append((2..6).map(build).collect());
        })
        .join();

        assert!(result.is_err());
        slot.append(vec![2]);
        assert_eq!(slot.take(), Some(vec![1, 2]));
    }

    #[test]
    fn an_item_whose_destructor_panics_leaves_the_slot_usable() {
        struct Bomb(bool);
        impl Drop for Bomb {
            fn drop(&mut self) {
                assert!(!self.0, "dropped");
            }
        }
        let slot = TakeOnce::new();
        slot.append(vec![Bomb(true)]);

        let result = catch_unwind(AssertUnwindSafe(|| drop(slot.put(vec![Bomb(false)]))));

        assert!(result.is_err());
        assert_eq!(slot.take().map(|items| items.len()), Some(1));
    }

    #[test]
    fn debug_shows_only_whether_a_request_waits() {
        let slot = TakeOnce::new();
        let _ = slot.put("private words");

        assert_eq!(format!("{slot:?}"), "TakeOnce { is_waiting: true }");
    }
}
