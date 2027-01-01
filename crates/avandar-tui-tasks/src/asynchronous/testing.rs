//! What the tests of the async forms share.

use std::time::{Duration, Instant};

use tokio::{
    runtime::Builder,
    sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
    task::yield_now,
    time::timeout,
};

/// Only a test that has failed waits this long.
pub const LONG: Duration = Duration::from_secs(600);

/// Runs a test on a runtime with one thread and on one with several. One that
/// waits for what never comes fails.
pub fn on_both_runtimes<Test: Future<Output = ()>>(test: impl Fn() -> Test) {
    for mut builder in [Builder::new_current_thread(), Builder::new_multi_thread()] {
        let runtime = builder.enable_time().build().unwrap();
        runtime.block_on(async { timeout(LONG, test()).await.expect("gave up") });
    }
}

/// Lets the runtime work until this is true.
pub async fn wait_until(is_true: impl Fn() -> bool) {
    let started = Instant::now();
    while !is_true() {
        assert!(started.elapsed() < LONG, "gave up");
        yield_now().await;
    }
}

/// Says that the future it was moved into is gone.
pub struct DropSignal(UnboundedSender<()>);

impl DropSignal {
    /// The signal, and where its drop is heard.
    pub fn new() -> (Self, UnboundedReceiver<()>) {
        let (sender, receiver) = unbounded_channel();
        (Self(sender), receiver)
    }
}

impl Drop for DropSignal {
    fn drop(&mut self) {
        let _ = self.0.send(());
    }
}
