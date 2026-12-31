//! A value computed again and again on a thread, with the latest one there to
//! read, and a slot for one-off requests between threads.

mod latest;
mod take_once;

pub use latest::LatestValue;
pub use take_once::TakeOnce;
