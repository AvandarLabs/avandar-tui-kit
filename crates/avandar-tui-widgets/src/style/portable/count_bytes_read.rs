//! A count of the bytes of clusters read while settling, so that a test can
//! bound the work without a clock.

#[cfg(test)]
thread_local! {
    /// The bytes counted on this thread.
    pub static NUM_BYTES_READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Counts `num_bytes` more as read.
#[cfg(test)]
pub fn count_bytes_read(num_bytes: usize) {
    NUM_BYTES_READ.with(|count| count.set(count.get() + num_bytes));
}

/// Counts nothing outside tests.
#[cfg(not(test))]
pub const fn count_bytes_read(_num_bytes: usize) {}
