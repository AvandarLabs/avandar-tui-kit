//! The keys, the frames, and the ways to go wrong between them.

use std::error::Error;
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, PoisonError};
use std::thread;

use avandar_tui_term::guard::{TerminalGuard, TerminalStep};
use avandar_tui_term::panic::take_background_panics;
use avandar_tui_term::screen::TerminalOutput;
use crossterm::event::{Event, KeyCode, KeyEventKind};
use serde_json::json;

use super::LabResult;
use super::args::LabOptions;
use super::canvas::Canvas;
use super::log::Log;
use super::record::{create_background_panic_record, create_event_record, create_guard_record};
use super::terminal_state::record_terminal_state;
use super::writers::{InterruptedWriter, LoggedWriter};

/// Printed on standard output after a clean exit.
pub const RESULT_LINE: &str = "term_lab result: é 界 🦀";
/// Printed by the program that `s` starts.
const CHILD_LINE: &str = "term_lab child: é 界 🦀";
const INTERFACE_PANIC: &str = "the interface was told to panic";
const BACKGROUND_PANIC: &str = "the worker was told to panic";

/// The interface and everything it changes.
pub struct Interface<'a> {
    guard: &'a Mutex<TerminalGuard>,
    log: &'static Log,
    canvas: Canvas,
    is_interrupt_due: Arc<AtomicBool>,
    frame_number: u32,
    fence_number: u32,
    last_event: String,
}

/// Draws and reads keys until `q`, or fails as a key says.
pub fn run_interface(
    options: &LabOptions,
    guard: &Mutex<TerminalGuard>,
    log: &'static Log,
) -> LabResult<()> {
    let is_interrupt_due = Arc::new(AtomicBool::new(false));
    let output = TerminalOutput::open(options.screen)?;
    let writer = InterruptedWriter::new(
        LoggedWriter::new(output, options.should_log_output.then_some("frame")),
        panic_on_worker,
        Arc::clone(&is_interrupt_due),
    );
    let mut interface = Interface {
        guard,
        log,
        canvas: Canvas::new(options.profile, writer)?,
        is_interrupt_due,
        frame_number: 0,
        fence_number: 0,
        last_event: "none".to_owned(),
    };
    interface.draw(false)?;
    log.record_ready()?;
    while interface.handle_event(&crossterm::event::read()?)? {}
    interface.canvas.finish()?;
    Ok(())
}

/// Panics on a thread of its own, as a background job would, and collects it.
fn panic_on_worker() {
    let worker = thread::Builder::new().name("worker".to_owned());
    let handle = worker.spawn(|| panic!("{BACKGROUND_PANIC}"));
    let _ = handle.map(thread::JoinHandle::join);
}

impl Interface<'_> {
    /// Does what one event asks for, and says whether to go on.
    fn handle_event(&mut self, event: &Event) -> LabResult<bool> {
        let record = create_event_record(event);
        let name = record["event"]["code"].as_str();
        self.last_event = String::from(name.unwrap_or("not a key"));
        self.log.record(record)?;
        let mut is_repaint_due = matches!(event, Event::Resize(..));
        if let Event::Key(key) = event
            && key.kind == KeyEventKind::Press
        {
            match key.code {
                KeyCode::Char('q') => return Ok(false),
                KeyCode::Char('e') => return Err("the interface was told to fail".into()),
                KeyCode::Char('!') => panic!("{INTERFACE_PANIC}"),
                KeyCode::Char('t') => self.is_interrupt_due.store(true, Ordering::SeqCst),
                KeyCode::Char('p') => self.switch_paste()?,
                KeyCode::Char('s') => {
                    self.run_child()?;
                    is_repaint_due = true;
                }
                KeyCode::F(2) => self.write_fence()?,
                _ => {}
            }
        }
        self.draw(is_repaint_due)?;
        self.repaint_after_background_panics()?;
        Ok(true)
    }

    fn draw(&mut self, is_repaint: bool) -> LabResult<()> {
        self.frame_number += 1;
        if is_repaint {
            self.canvas.forget_screen()?;
        }
        let lines = [
            format!("term_lab frame {}", self.frame_number),
            format!(" last event: {}", self.last_event),
        ];
        let rows = self.canvas.draw(&lines)?;
        self.log.record(json!({
            "kind": "frame",
            "number": self.frame_number,
            "is_repaint": is_repaint,
            "rows": rows,
        }))?;
        Ok(())
    }

    /// What an app does with a panic on another thread: repaint, and tell.
    fn repaint_after_background_panics(&mut self) -> LabResult<()> {
        let background_panics = take_background_panics();
        if background_panics.is_empty() {
            return Ok(());
        }
        for background_panic in &background_panics {
            self.log
                .record(create_background_panic_record(background_panic))?;
        }
        record_terminal_state(self.log, "after-background-panic")?;
        self.draw(true)
    }

    fn run_child(&self) -> LabResult<()> {
        self.with_guard("restored", TerminalGuard::restore)?;
        record_terminal_state(self.log, "restored")?;
        Command::new(std::env::current_exe()?)
            .args(["--print-line", CHILD_LINE])
            .status()?;
        self.with_guard("resumed", TerminalGuard::resume)?;
        record_terminal_state(self.log, "resumed")?;
        Ok(())
    }

    fn switch_paste(&self) -> LabResult<()> {
        self.with_guard("paste-switched", |guard| {
            // Windows never takes the step: there it is wanted while it is
            // listed as skipped.
            let report = guard.report();
            let is_paste_wanted = report.active_steps.contains(&TerminalStep::Paste)
                || (report.skipped_steps.iter())
                    .any(|skipped| skipped.step == TerminalStep::Paste);
            guard.set_paste_enabled(!is_paste_wanted)
        })?;
        record_terminal_state(self.log, "paste-switched")?;
        Ok(())
    }

    fn write_fence(&mut self) -> LabResult<()> {
        self.fence_number += 1;
        self.log
            .record(json!({"kind": "fence", "number": self.fence_number}))?;
        Ok(())
    }

    /// Changes the guard and logs what it holds then.
    fn with_guard<E: Error + Send + Sync + 'static>(
        &self,
        phase: &str,
        change: impl FnOnce(&mut TerminalGuard) -> Result<(), E>,
    ) -> LabResult<()> {
        let mut guard = self.guard.lock().unwrap_or_else(PoisonError::into_inner);
        change(&mut guard)?;
        let record = create_guard_record(phase, guard.is_active(), &guard.report());
        drop(guard);
        self.log.record(record)?;
        Ok(())
    }
}
