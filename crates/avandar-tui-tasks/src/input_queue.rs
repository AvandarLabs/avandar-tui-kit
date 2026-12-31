//! Input typed before the question it answers.

use std::{collections::VecDeque, fmt};

/// Input kept until a question is ready for it, with the last frame kept on
/// screen between questions.
///
/// One [`Self::show`] allows one [`Self::take`], so an answer typed for the
/// second question never reaches the first. Nothing typed is dropped. End a
/// finished conversation by replacing the queue with a new one.
///
/// ```
/// use avandar_tui_tasks::InputQueue;
///
/// let mut queue = InputQueue::new();
/// queue.push('y');
/// assert_eq!(queue.take(), None);
///
/// queue.show("Go on?");
/// assert_eq!(queue.take(), Some('y'));
/// assert_eq!(queue.frame(), Some(&"Go on?"));
/// ```
#[derive(Clone)]
pub struct InputQueue<I, F> {
    inputs: VecDeque<I>,
    frame: Option<F>,
    is_waiting: bool,
}

impl<I, F> InputQueue<I, F> {
    /// Nothing typed and nothing shown.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            inputs: VecDeque::new(),
            frame: None,
            is_waiting: false,
        }
    }

    /// A question is ready, and this is how it looks.
    pub fn show(&mut self, frame: F) {
        self.frame = Some(frame);
        self.is_waiting = true;
    }

    /// Keeps input. A paste is one item.
    pub fn push(&mut self, input: I) {
        self.inputs.push_back(input);
    }

    /// The oldest input, if a question is waiting. The question is answered
    /// then, and its frame stays.
    pub fn take(&mut self) -> Option<I> {
        if !self.is_waiting {
            return None;
        }
        let input = self.inputs.pop_front()?;
        self.is_waiting = false;
        Some(input)
    }

    /// The last frame shown.
    #[must_use]
    pub const fn frame(&self) -> Option<&F> {
        self.frame.as_ref()
    }

    /// Whether a question is waiting.
    #[must_use]
    pub const fn is_waiting(&self) -> bool {
        self.is_waiting
    }

    /// Whether input is queued. An animation asks this before its next step.
    #[must_use]
    pub fn has_input(&self) -> bool {
        !self.inputs.is_empty()
    }
}

impl<I, F> Default for InputQueue<I, F> {
    fn default() -> Self {
        Self::new()
    }
}

impl<I, F> fmt::Debug for InputQueue<I, F> {
    /// What was typed is never shown, only how much waits.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("InputQueue")
            .field("num_inputs", &self.inputs.len())
            .field("is_waiting", &self.is_waiting)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame that is not text.
    #[derive(Debug, PartialEq, Eq)]
    struct Drawing(u8);

    #[test]
    fn each_question_takes_one_answer_that_was_typed_ahead() {
        let mut queue = InputQueue::default();
        queue.push("first");
        queue.push("second");
        assert!(queue.has_input());
        assert_eq!(queue.take(), None);

        queue.show(Drawing(1));
        assert_eq!(queue.take(), Some("first"));
        assert_eq!(queue.take(), None);

        queue.show(Drawing(2));
        assert_eq!(queue.take(), Some("second"));
        assert!(!queue.has_input());
    }

    #[test]
    fn a_question_waits_until_something_is_typed() {
        let mut queue = InputQueue::new();
        queue.show(Drawing(1));
        assert_eq!(queue.take(), None);
        assert!(queue.is_waiting());

        queue.push("late");

        assert_eq!(queue.take(), Some("late"));
        assert!(!queue.is_waiting());
    }

    #[test]
    fn a_frame_stays_between_questions() {
        let mut queue = InputQueue::new();
        assert_eq!(queue.frame(), None);
        queue.show(Drawing(1));
        queue.push("answer");
        assert_eq!(queue.take(), Some("answer"));

        assert_eq!(queue.frame(), Some(&Drawing(1)));
        queue.show(Drawing(2));
        assert_eq!(queue.frame(), Some(&Drawing(2)));
    }

    #[test]
    fn debug_counts_what_was_typed() {
        let mut queue = InputQueue::<_, Drawing>::new();
        queue.push("private words");

        assert_eq!(
            format!("{queue:?}"),
            "InputQueue { num_inputs: 1, is_waiting: false, .. }"
        );
    }
}
