//! Runs whose runtime has no blocking thread left to give them.

use std::{
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use avandar_tui_tasks::{AsyncProcess, ProcessError};
use tokio::runtime::{Builder, Runtime};

use super::{accept_family, start_family, within};
use crate::{
    common::{LONG, Listener, create_fixture_command},
    settings::create_patient_settings,
};

/// A runtime whose only blocking thread is taken until `gate` is dropped.
///
/// The gate stands first. A test that fails opens it before it drops the
/// runtime, which waits for that thread.
struct BusyPool {
    gate: mpsc::Sender<()>,
    runtime: Runtime,
}

fn create_busy_pools() -> [BusyPool; 2] {
    [Builder::new_current_thread(), Builder::new_multi_thread()].map(|mut builder| {
        let runtime = builder
            .enable_time()
            .max_blocking_threads(1)
            .build()
            .unwrap();
        let (gate, gate_receiver) = mpsc::channel::<()>();
        let (say_taken, taken_receiver) = mpsc::channel();
        runtime.spawn_blocking(move || {
            say_taken.send(()).unwrap();
            let _ = gate_receiver.recv();
        });
        taken_receiver
            .recv_timeout(LONG)
            .expect("the pool has no thread");
        BusyPool { gate, runtime }
    })
}

#[test]
fn a_timeout_needs_no_free_blocking_thread() {
    for pool in create_busy_pools() {
        let listener = Listener::new();
        let command = create_fixture_command(&["hold", &listener.address(), "child"]);
        let mut settings = create_patient_settings();
        settings.timeout = Some(Duration::from_millis(1));
        let guard = pool.runtime.enter();
        let process = AsyncProcess::spawn(command, settings).unwrap();
        drop(guard);

        // The child is collected only on evidence that nothing attached to it
        // is left.
        let started = Instant::now();
        while process.child_pid().is_some() {
            assert!(started.elapsed() < LONG, "nobody ended the child");
            thread::yield_now();
        }
        drop(pool.gate);

        let error = pool.runtime.block_on(within(process.finish()));
        assert!(matches!(error, Err(ProcessError::TimedOut { .. })));
    }
}

#[test]
fn a_drop_needs_no_free_blocking_thread() {
    for pool in create_busy_pools() {
        let (process, mut family) = start_family(&pool.runtime, "loud", create_patient_settings());

        drop(process);

        family.wait_until_gone();
    }
}

#[test]
fn the_cleanup_after_a_normal_end_needs_no_free_blocking_thread() {
    for pool in create_busy_pools() {
        let mut settings = create_patient_settings();
        // As above: on Windows the grandchild holds the child's streams.
        if cfg!(windows) {
            settings.stream_grace = Duration::from_millis(100);
        }
        let (process, mut family) = start_family(&pool.runtime, "quiet", settings);

        family.child.end_normally();

        family.wait_until_gone();
        drop(pool.gate);
        let output = pool.runtime.block_on(within(process.finish())).unwrap();
        assert!(output.status.success());
    }
}

#[cfg(unix)]
#[test]
fn a_drop_with_a_stream_held_outside_needs_no_free_blocking_thread() {
    for pool in create_busy_pools() {
        let (process, mut family) = start_family(&pool.runtime, "apart", create_patient_settings());

        drop(process);

        family.child.wait_until_closed();
        assert!(family.grandchild.is_alive());
    }
}

#[test]
fn a_shutdown_ends_the_processes_its_futures_hold_while_no_blocking_thread_is_free() {
    for pool in create_busy_pools() {
        let listener = Listener::new();
        let command = create_fixture_command(&["parent", &listener.address(), "loud"]);
        let _run = pool.runtime.spawn(async {
            AsyncProcess::spawn(command, create_patient_settings())
                .unwrap()
                .finish()
                .await
        });
        let mut family = pool.runtime.block_on(accept_family(listener));

        pool.runtime.shutdown_background();

        family.wait_until_gone();
        drop(pool.gate);
    }
}
