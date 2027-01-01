//! A count of the span ends compared while styling clusters, so that a test
//! can bound the work without a clock.

#[cfg(test)]
thread_local! {
    /// The span ends compared on this thread.
    pub static NUM_SPAN_ENDS_READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Counts one more span end as compared.
#[cfg(test)]
pub fn count_span_end_read() {
    NUM_SPAN_ENDS_READ.with(|count| count.set(count.get() + 1));
}

/// Counts nothing outside tests.
#[cfg(not(test))]
pub const fn count_span_end_read() {}
