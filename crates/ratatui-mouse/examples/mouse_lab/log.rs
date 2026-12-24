//! Flushed, sequenced JSONL observability, private to the laboratory.
use std::io::{self, Write};
use std::time::Duration;

use crossterm::event::Event;
use ratatui_mouse::{HitAreas, MouseOutcome, MouseReport, PointerPress, Selection};
use serde_json::{Value, json};

use super::app::Target;

/// The lab's JSONL log: every event, report and decision, one numbered
/// record per line, which the test rigs read to assert what the lab received.
pub struct Log<W> {
    writer: W,
    sequence: u64,
}
impl<W: Write> Log<W> {
    /// A log that writes to `writer`, numbering records from one.
    pub const fn new(writer: W) -> Self {
        Self {
            writer,
            sequence: 0,
        }
    }
    /// Logs readiness, then writes the `marker` file a test rig waits on
    /// before it sends any input.
    pub fn ready(&mut self, marker: &std::path::Path) -> io::Result<()> {
        self.record(json!({"kind":"ready"}))?;
        let mut file = std::fs::File::create(marker)?;
        file.write_all(b"ready\n")?;
        file.flush()
    }
    /// Appends `value` as the next numbered record and flushes it, so a test
    /// rig can follow the lab live.
    pub fn record(&mut self, mut value: Value) -> io::Result<()> {
        self.sequence += 1;
        value["sequence"] = json!(self.sequence);
        // One write per record: serializing straight into the file issues a
        // system call per JSON token, and on a shared folder those round trips
        // delay the next input read enough to split a double click.
        let mut line = serde_json::to_vec(&value)?;
        line.push(b'\n');
        self.writer.write_all(&line)?;
        self.writer.flush()
    }
}

/// The log record of one controller report.
pub fn create_record_from_report(report: &MouseReport<Target>) -> Value {
    json!({"kind":"report", "outcome":create_record_from_outcome(&report.outcome), "pressed_target":report.pressed_target.map(Target::name), "is_redraw_due":report.is_redraw_due})
}

/// The log record of a frame's hit areas, which rigs use to aim the pointer.
pub fn create_layout_record_from_areas(areas: &HitAreas<Target>) -> Value {
    let areas: Vec<Value> = areas.iter().map(|(area,target)|json!({"target":target.name(),"x":area.x,"y":area.y,"width":area.width,"height":area.height})).collect();
    json!({"kind":"layout","areas":areas})
}

/// The log record of one input event as the lab read it. `at` is when the
/// event was read, relative to the start of the event loop.
pub fn create_record_from_event(event: &Event, at: Duration) -> Value {
    let event = match event {
        Event::Mouse(mouse) => {
            json!({"kind":"Mouse","mouse_kind":format!("{:?}",mouse.kind),"column":mouse.column,"row":mouse.row,"modifiers":format!("{:?}",mouse.modifiers)})
        }
        Event::Key(key) => {
            json!({"kind":"Key","code":format!("{:?}",key.code),"key_kind":format!("{:?}",key.kind),"modifiers":format!("{:?}",key.modifiers)})
        }
        Event::Resize(width, height) => json!({"kind":"Resize","width":width,"height":height}),
        _ => json!({"kind":format!("{event:?}")}),
    };
    json!({"kind":"event","at_ms":at.as_millis(),"event":event})
}

/// The log record of the current selection, or of none.
pub fn create_record_from_selection(selection: Option<&Selection<Target>>) -> Value {
    let selection = selection.map(|selection| {
        let range = selection.range();
        json!({"target":selection.target().name(), "range":{"start":{"line":range.start.line,"column":range.start.column},"end":{"line":range.end.line,"column":range.end.column}},"unit":format!("{:?}",selection.unit()),"stage":format!("{:?}",selection.stage())})
    });
    json!({"kind":"selection","selection":selection})
}

fn create_record_from_press(press: &PointerPress) -> Value {
    json!({"button":format!("{:?}",press.button),"position":{"x":press.position.x,"y":press.position.y},"content_point":press.content_point.map(|point| json!({"line":point.line,"column":point.column})),"clicks":press.clicks,"modifiers":format!("{:?}",press.modifiers)})
}

fn create_record_from_outcome(outcome: &MouseOutcome<Target>) -> Value {
    match outcome {
        MouseOutcome::Ignored => json!({"kind":"Ignored","target":null}),
        MouseOutcome::Consumed => json!({"kind":"Consumed","target":null}),
        MouseOutcome::Pressed { target, press } => {
            json!({"kind":"Pressed","target":target.name(),"press":create_record_from_press(press)})
        }
        MouseOutcome::Clicked { target, press } => {
            json!({"kind":"Clicked","target":target.name(),"press":create_record_from_press(press)})
        }
        MouseOutcome::Dragged {
            target,
            button,
            from,
            to,
        } => {
            json!({"kind":"Dragged","target":target.name(),"button":format!("{button:?}"),"from":{"x":from.x,"y":from.y},"to":{"x":to.x,"y":to.y}})
        }
        MouseOutcome::DragEnded {
            target,
            button,
            from,
            to,
        } => {
            json!({"kind":"DragEnded","target":target.name(),"button":format!("{button:?}"),"from":{"x":from.x,"y":from.y},"to":{"x":to.x,"y":to.y}})
        }
        MouseOutcome::Wheel {
            target,
            rows,
            columns,
            modifiers,
        } => {
            json!({"kind":"Wheel","target":target.name(),"rows":rows,"columns":columns,"modifiers":format!("{modifiers:?}")})
        }
        MouseOutcome::Copy { target, text } => {
            json!({"kind":"Copy","target":target.name(),"text":text})
        }
        MouseOutcome::Forward { target, bytes } => {
            json!({"kind":"Forward","target":target.name(),"bytes":bytes})
        }
        _ => json!({"kind":"Unknown","target":null}),
    }
}
