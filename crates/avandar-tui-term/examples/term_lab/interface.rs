//! The keys, the frames, and the ways to go wrong between them.

use std::error::Error;
use std::process::Command;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use avandar_tui_term::guard::{TerminalGuard, TerminalStep};
use avandar_tui_term::input::{CrosstermEvents, InputReader};
use avandar_tui_term::panic::take_background_panics;
use avandar_tui_term::screen::TerminalOutput;
use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use serde_json::json;

use super::LabResult;
use super::args::LabOptions;
use super::canvas::Canvas;
use super::copying::{TOO_LONG_LENGTH, copy_text};
use super::log::Log;
use super::record::{
    create_background_panic_record, create_background_record, create_event_record,
    create_guard_record,
};
use super::session::lock;
use super::terminal_state::{count_typed_keys, record_terminal_state};
use super::writers::{InterruptedWriter, LoggedWriter};

/// Printed on standard output after a clean exit.
pub const RESULT_LINE: &str = "term_lab result: é 界 🦀";
/// Printed by the program that `s` starts.
const CHILD_LINE: &str = "term_lab child: é 界 🦀";
const INTERFACE_PANIC: &str = "the interface was told to panic";
const BACKGROUND_PANIC: &str = "the worker was told to panic";
/// How long the interface waits for an event before it looks around.
const TICK: Duration = Duration::from_millis(250);
/// How long `d` waits for the keys it is to throw away.
const LONGEST_DRAIN_WAIT: Duration = Duration::from_secs(20);

/// The interface and everything it changes.
pub struct Interface<'a> {
    options: &'a LabOptions,
    reader: InputReader,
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
        options,
        reader: InputReader::with_source(CrosstermEvents, options.input.create_input_settings()),
        guard,
        log,
        canvas: Canvas::new(options.profile, writer)?,
        is_interrupt_due,
        frame_number: 0,
        fence_number: 0,
        last_event: "none".to_owned(),
    };
    if options.input.should_ask_background {
        interface.ask_background("first")?;
    }
    interface.draw(false)?;
    log.record_ready()?;
    while interface.handle_next_event()? {}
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
    /// Waits a while for one event, and says whether to go on.
    fn handle_next_event(&mut self) -> LabResult<bool> {
        let event = self.reader.next_event(TICK)?;
        if let Some(color) = self.reader.take_late_background() {
            self.log
                .record(create_background_record("late", Some(color)))?;
        }
        event.map_or(Ok(true), |event| self.handle_event(&event))
    }

    /// Does what one event asks for, and says whether to go on.
    fn handle_event(&mut self, event: &Event) -> LabResult<bool> {
        let record = create_event_record(event);
        let key_code = record["event"]["code"].as_str();
        self.last_event = String::from(key_code.unwrap_or("not a key"));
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
                KeyCode::Char('b') => self.ask_background("again")?,
                KeyCode::Char('c') => self.copy(self.options.input.copied_text)?,
                KeyCode::Char('C') => self.copy(&"x".repeat(TOO_LONG_LENGTH))?,
                KeyCode::Char('d') if self.discard_typed_keys()? => return Ok(false),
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

    /// Asks the terminal, and logs what it said and how long that took.
    fn ask_background(&mut self, phase: &str) -> LabResult<()> {
        self.log
            .record(json!({"kind": "background_query", "phase": phase}))?;
        let mut writer = self.open_writer("background")?;
        let settings = self.options.input.create_background_settings();
        let started_at = Instant::now();
        let color = self.reader.request_background(&mut writer, &settings)?;
        let mut record = create_background_record(phase, color);
        record["waited_ms"] = json!(started_at.elapsed().as_millis());
        self.log.record(record)?;
        Ok(())
    }

    fn copy(&self, text: &str) -> LabResult<()> {
        let mut writer = self.open_writer("clipboard")?;
        let preference = self.options.input.clipboard_preference;
        copy_text(text, preference, &mut writer, self.log)?;
        Ok(())
    }

    /// Waits until the keys to throw away were typed, as a busy app would, and
    /// says whether Ctrl+Q was among them.
    fn discard_typed_keys(&mut self) -> LabResult<bool> {
        self.log.record(json!({"kind": "drain_waiting"}))?;
        let deadline = Instant::now() + LONGEST_DRAIN_WAIT;
        while count_typed_keys()? < self.options.input.drain_after {
            if Instant::now() > deadline {
                return Err("the keys to throw away were not typed".into());
            }
            thread::sleep(Duration::from_millis(5));
        }
        let mut discarded_codes = Vec::new();
        let is_force_quit = |key: &KeyEvent| {
            discarded_codes.push(format!("{:?}", key.code));
            key.code == KeyCode::Char('q') && key.modifiers == KeyModifiers::CONTROL
        };
        let has_force_quit = self.reader.discard_pending(is_force_quit)?;
        self.log.record(json!({
            "kind": "drained",
            "codes": discarded_codes,
            "has_force_quit": has_force_quit,
        }))?;
        Ok(has_force_quit)
    }

    /// Another writer for the same screen, logged under a name of its own.
    fn open_writer(&self, name: &'static str) -> LabResult<LoggedWriter<TerminalOutput>> {
        let output = TerminalOutput::open(self.options.screen)?;
        Ok(LoggedWriter::new(
            output,
            self.options.should_log_output.then_some(name),
        ))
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
                || (report.skipped_steps.iter()).any(|skipped| skipped.step == TerminalStep::Paste);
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
        let mut guard = lock(self.guard);
        change(&mut guard)?;
        let record = create_guard_record(phase, guard.is_active(), &guard.report());
        drop(guard);
        self.log.record(record)?;
        Ok(())
    }
}
