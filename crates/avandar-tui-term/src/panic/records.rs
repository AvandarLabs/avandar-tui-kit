//! What is kept of a panic on a background thread.

use std::any::Any;
use std::fmt;
use std::panic::PanicHookInfo;
use std::thread;

use crate::char_boundary::find_char_boundary_at_or_before;

/// The most panics kept until they are taken. Later ones reach the previous
/// hook and are not kept.
pub const MAX_BACKGROUND_PANICS: usize = 16;

/// The most bytes kept of one message.
const MAX_MESSAGE_BYTES: usize = 4096;

/// A panic on a thread that did not own the terminal while a guard was active.
/// `Debug` gives the message's length only, because a panic may quote anything.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct BackgroundPanic {
    /// The thread's name, when it has one.
    pub thread_name: Option<String>,
    /// `file:line:column`.
    pub location: Option<String>,
    /// The panic's text, when it had any. At most 4,096 bytes are kept.
    pub message: Option<String>,
}

impl BackgroundPanic {
    /// Describes the panic of the current thread.
    pub(super) fn from_hook_info(info: &PanicHookInfo<'_>) -> Self {
        Self {
            thread_name: thread::current().name().map(str::to_owned),
            location: info.location().map(ToString::to_string),
            message: find_message(info.payload()).map(shorten_message),
        }
    }
}

/// The thread and the place, on one line, without the message.
impl fmt::Display for BackgroundPanic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.thread_name {
            Some(name) => write!(formatter, "Thread '{name}' panicked")?,
            None => formatter.write_str("A thread panicked")?,
        }
        self.location
            .as_ref()
            .map_or(Ok(()), |location| write!(formatter, " at {location}"))
    }
}

impl fmt::Debug for BackgroundPanic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("BackgroundPanic")
            .field("thread_name", &self.thread_name)
            .field("location", &self.location)
            .field("message_bytes", &self.message.as_ref().map(String::len))
            .finish()
    }
}

/// The text of a panic. `panic!` with arguments carries a `String`, and without
/// them a `&str`. Anything else has none.
fn find_message(payload: &(dyn Any + Send)) -> Option<&str> {
    payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied())
}

fn shorten_message(message: &str) -> String {
    let length = find_char_boundary_at_or_before(message, MAX_MESSAGE_BYTES);
    message[..length].to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_string_and_a_str_have_a_message_and_another_payload_has_none() {
        assert_eq!(find_message(&"text"), Some("text"));
        assert_eq!(find_message(&String::from("text")), Some("text"));
        assert_eq!(find_message(&7_i32), None);
    }

    #[test]
    fn a_long_message_is_cut_between_characters() {
        assert_eq!(shorten_message("short"), "short");
        let shortened = shorten_message(&"界".repeat(2000));
        assert_eq!(shortened.len(), 4095);
        assert!(shortened.chars().all(|character| character == '界'));
    }

    #[test]
    fn display_and_debug_show_no_message() {
        let background_panic = BackgroundPanic {
            thread_name: Some("worker".to_owned()),
            location: Some("src/main.rs:7:9".to_owned()),
            message: Some("marker-7f3a".to_owned()),
        };
        assert_eq!(
            background_panic.to_string(),
            "Thread 'worker' panicked at src/main.rs:7:9"
        );
        let debug_text = format!("{background_panic:?}");
        assert!(!debug_text.contains("marker-7f3a"), "{debug_text}");
        assert!(
            debug_text.contains("message_bytes: Some(11)"),
            "{debug_text}"
        );

        let unnamed_panic = BackgroundPanic {
            thread_name: None,
            location: None,
            message: None,
        };
        assert_eq!(unnamed_panic.to_string(), "A thread panicked");
    }
}
