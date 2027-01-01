//! Stand-ins for a child: one that plays answers, and a gate in front of a
//! real one.

pub mod census;

use std::{
    collections::VecDeque,
    io, mem,
    process::ExitStatus,
    sync::{Arc, Mutex},
};

use super::{
    common::LONG,
    decision::ChildState,
    group::{Group, Left, ListEvidence, Look, SignalOutcome, Started},
};
use crate::cancel::Flag;

/// A child that plays answers and writes down what is asked of it. Clones
/// share the script.
#[derive(Clone)]
pub struct FakeGroup(Arc<Mutex<Script>>);

struct Script {
    looks: VecDeque<ChildState>,
    /// What looks say from the first signal on, when that is something else.
    look_after_signal: Option<ChildState>,
    system: System,
    signals: VecDeque<SignalOutcome>,
    has_reached_somebody: bool,
    left: VecDeque<Left>,
    calls: Vec<&'static str>,
    /// Nobody is told who is left before this is open.
    gate: Option<Arc<Flag>>,
    is_ours: bool,
    /// Whether the last call was a look that found the child.
    is_found: bool,
    num_looks_needed: u32,
}

/// Whose answers to a signal a child plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    /// Takes every signal, also when only the ended child is there.
    Linux,
    /// Takes only a signal that reaches a living process.
    MacOs,
}

/// Takes the next answer. The last one is given again and again.
fn play<T: Copy>(answers: &mut VecDeque<T>) -> T {
    if answers.len() > 1 {
        answers.pop_front().unwrap()
    } else {
        answers[0]
    }
}

impl FakeGroup {
    /// Plays these answers in order.
    pub fn new(looks: &[ChildState], left: &[Left]) -> Self {
        Self(Arc::new(Mutex::new(Script {
            looks: looks.iter().copied().collect(),
            look_after_signal: None,
            system: System::Linux,
            signals: [SignalOutcome::Sent].into(),
            has_reached_somebody: false,
            left: left.iter().copied().collect(),
            calls: Vec::new(),
            gate: None,
            is_ours: true,
            is_found: false,
            num_looks_needed: 2,
        })))
    }

    /// A child that ended, on a system that never shows its list.
    pub fn hidden() -> Self {
        let ended = ChildState::Ended(ExitStatus::default());
        Self::new(&[ended], &[Left::Unclear(ListEvidence::Unavailable)])
    }

    /// Plays these answers to signals, as `system` means them. One that follows
    /// no look that found the child counts for nothing all the same.
    pub fn answer_signals(&self, system: System, signals: &[SignalOutcome]) {
        let mut script = self.0.lock().unwrap();
        script.system = system;
        script.signals = signals.iter().copied().collect();
    }

    /// Lives until the first signal.
    pub fn live_until_signaled(&self) {
        let mut script = self.0.lock().unwrap();
        script.look_after_signal = Some(script.looks[0]);
        script.looks = [ChildState::Alive].into();
    }

    /// Answers like this from now on.
    pub fn answer(&self, look: ChildState, left: Left) {
        let mut script = self.0.lock().unwrap();
        script.looks = [look].into();
        script.left = [left].into();
    }

    /// Takes its time to say who is left: until `gate` is open.
    pub fn answer_late(&self, gate: &Arc<Flag>) {
        self.0.lock().unwrap().gate = Some(Arc::clone(gate));
    }

    /// Something else collects the child before the keeper does.
    pub fn lose_before_the_collection(&self) {
        self.0.lock().unwrap().is_ours = false;
    }

    /// Makes one clean look enough, as with a job object.
    pub fn need_one_look(&self) {
        self.0.lock().unwrap().num_looks_needed = 1;
    }

    /// What was asked so far. Looks that follow each other count as one.
    pub fn calls(&self) -> Vec<&'static str> {
        self.0.lock().unwrap().calls.clone()
    }

    /// A child without streams that this stands for.
    pub fn to_started(&self) -> Started {
        Started {
            group: Box::new(self.clone()),
            id: 42,
            stdin: None,
            stdout: None,
            stderr: None,
        }
    }
}

impl Group for FakeGroup {
    fn look(&mut self) -> Look {
        let mut script = self.0.lock().unwrap();
        if script.calls.last() != Some(&"look") {
            script.calls.push("look");
        }
        let child = play(&mut script.looks);
        script.is_found = matches!(child, ChildState::Alive | ChildState::Ended(_));
        drop(script);
        match child {
            ChildState::Alive => Look::Alive,
            ChildState::Ended(status) => Look::Ended(status),
            ChildState::Unknown => Look::Unknown(io::Error::other("no clear answer")),
            ChildState::Lost => Look::Lost,
        }
    }

    fn end(&mut self) -> SignalOutcome {
        let mut script = self.0.lock().unwrap();
        script.calls.push("end");
        let signal = play(&mut script.signals);
        script.has_reached_somebody =
            script.system == System::MacOs && signal == SignalOutcome::Sent;
        if let Some(look) = script.look_after_signal.take() {
            script.looks = [look].into();
        }
        let is_found = mem::take(&mut script.is_found);
        drop(script);
        if is_found {
            signal
        } else {
            SignalOutcome::Ineligible
        }
    }

    fn has_reached_somebody(&self) -> bool {
        self.0.lock().unwrap().has_reached_somebody
    }

    fn who_is_left(&mut self) -> Left {
        let mut script = self.0.lock().unwrap();
        script.calls.push("ask");
        let gate = script.gate.clone();
        drop(script);
        if let Some(gate) = gate {
            assert!(gate.wait_timeout(LONG), "nobody opened the gate");
        }
        play(&mut self.0.lock().unwrap().left)
    }

    fn num_looks_needed(&self) -> u32 {
        self.0.lock().unwrap().num_looks_needed
    }

    fn collect(&mut self) -> Option<ExitStatus> {
        let mut script = self.0.lock().unwrap();
        script.calls.push("collect");
        script.is_ours.then(ExitStatus::default)
    }
}

/// A real child whose cleanup cannot be proved until the gate is open, for
/// this reason.
pub struct GatedGroup {
    pub group: Box<dyn Group>,
    pub is_open: Arc<Flag>,
    pub evidence: ListEvidence,
}

impl Group for GatedGroup {
    fn look(&mut self) -> Look {
        self.group.look()
    }

    fn end(&mut self) -> SignalOutcome {
        self.group.end()
    }

    fn has_reached_somebody(&self) -> bool {
        self.group.has_reached_somebody()
    }

    fn who_is_left(&mut self) -> Left {
        if self.is_open.is_set() {
            self.group.who_is_left()
        } else {
            Left::Unclear(self.evidence)
        }
    }

    fn num_looks_needed(&self) -> u32 {
        self.group.num_looks_needed()
    }

    fn collect(&mut self) -> Option<ExitStatus> {
        self.group.collect()
    }
}
