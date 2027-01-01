//! One borrowed terminal, from entering the guard to giving it back.

use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use avandar_tui_term::error::TermError;
use avandar_tui_term::guard::{TerminalGuard, TerminalSettings, TerminalStep};
use avandar_tui_term::panic::{claim_terminal_for_current_thread, take_background_panics};
use avandar_tui_term::screen::TerminalOutput;

use super::LabResult;
use super::app_step::add_app_step;
use super::args::{AppStep, InterfaceThread, LabOptions, Profile};
use super::hook;
use super::interface::run_interface;
use super::log::{self, Log};
use super::record::{create_background_panic_record, create_error_record, create_guard_record};
use super::steps::step_to_last_bytes;
use super::terminal_state::{record_line_settings, record_terminal_state};
use super::writers::{FailingWriter, LoggedWriter};

/// Runs the interface over a guard until it ends or fails.
pub fn run_session(options: &LabOptions) -> LabResult<()> {
    let log = log::open(&options.log_path, "lab", false)?;
    hook::install_hooks();
    let guard = Arc::new(Mutex::new(enter_guard(options)?));
    hook::watch_guard(&guard);
    record_guard(log, "entered", &guard)?;
    record_line_settings(log, "held")?;
    record_terminal_state(log, "entered")?;

    run_on_chosen_thread(options, &guard, log)?;

    let result = lock(&guard).restore();
    match result {
        // The one failure that is asked for. Dropping the guard tries it again.
        Err(error) if options.app_step == Some(AppStep::FirstLeaveFails) => {
            log.record(create_error_record(&error))?;
        }
        other => other?,
    }
    record_guard(log, "restored", &guard)?;
    Ok(())
}

fn build_settings(options: &LabOptions) -> TerminalSettings {
    let settings = match options.profile {
        Profile::Full => TerminalSettings::full_screen()
            .with_step(TerminalStep::Focus)
            .with_step(TerminalStep::KeyboardFlags)
            .with_step(TerminalStep::Mouse),
        Profile::Inline => TerminalSettings::inline_prompt(),
    };
    let settings = options
        .left_out_steps
        .iter()
        .fold(settings, |settings, step| settings.without_step(*step));
    options.app_step.map_or(settings, |app_step| {
        // One way to set up the mouse, never both.
        add_app_step(settings.without_step(TerminalStep::Mouse), app_step)
    })
}

/// Enters over the chosen screen, or over a writer when one has to watch or to
/// fail.
fn enter_guard(options: &LabOptions) -> Result<TerminalGuard, TermError> {
    let settings = build_settings(options);
    if !options.should_log_output && options.failing_after.is_none() {
        return TerminalGuard::enter(options.screen, &settings);
    }
    let output = TerminalOutput::open(options.screen)?;
    let writer_name = options.should_log_output.then_some("guard");
    let awaited_bytes = options.failing_after.map(step_to_last_bytes);
    let writer = FailingWriter::new(LoggedWriter::new(output, writer_name), awaited_bytes);
    TerminalGuard::enter_with(writer, &settings)
}

fn run_on_chosen_thread(
    options: &LabOptions,
    guard: &Arc<Mutex<TerminalGuard>>,
    log: &'static Log,
) -> LabResult<()> {
    if options.interface_thread == InterfaceThread::Same {
        return run_interface(options, guard, log);
    }
    let result = thread::scope(|scope| {
        let interface = thread::Builder::new().name("interface".to_owned());
        interface
            .spawn_scoped(scope, || {
                if options.interface_thread == InterfaceThread::OtherClaimed {
                    claim_terminal_for_current_thread();
                }
                run_interface(options, guard, log)
            })
            .map(thread::ScopedJoinHandle::join)
    })?;
    result.unwrap_or_else(|_| report_dead_interface(guard, log))
}

/// What the thread with the guard does when the interface's thread has died:
/// give the terminal back, and then say why.
fn report_dead_interface(guard: &Mutex<TerminalGuard>, log: &'static Log) -> LabResult<()> {
    *lock(guard) = TerminalGuard::inactive();
    record_guard(log, "dropped", guard)?;
    for background_panic in take_background_panics() {
        log.record(create_background_panic_record(&background_panic))?;
        eprintln!("{background_panic}");
        eprintln!("{}", background_panic.message.unwrap_or_default());
    }
    Err("the interface's thread panicked".into())
}

fn record_guard(log: &Log, phase: &str, guard: &Mutex<TerminalGuard>) -> std::io::Result<()> {
    let (is_active, report) = {
        let guard = lock(guard);
        (guard.is_active(), guard.report())
    };
    log.record(create_guard_record(phase, is_active, &report))
}

/// Locks the guard, also after a thread panicked while it held the lock.
pub fn lock(guard: &Mutex<TerminalGuard>) -> std::sync::MutexGuard<'_, TerminalGuard> {
    guard.lock().unwrap_or_else(PoisonError::into_inner)
}
