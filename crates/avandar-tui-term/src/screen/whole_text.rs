//! A writer for a sink that takes text and not bytes.

use std::io::{self, Write};
use std::str;

/// The most bytes given to the sink at once. A console refuses a call that is
/// too large for its buffer.
const MAX_CALL_BYTES: usize = 4096;

/// What takes the text.
pub(super) trait TextSink {
    fn write_text(&mut self, text: &str) -> io::Result<()>;
}

/// Passes whole characters on, and keeps one that is split across two writes
/// until the rest arrives.
#[derive(Debug)]
pub(super) struct WholeText<S> {
    sink: S,
    /// The start of a character: at most three bytes between two writes.
    pending: Vec<u8>,
}

impl<S: TextSink> WholeText<S> {
    pub(super) const fn new(sink: S) -> Self {
        Self {
            sink,
            pending: Vec::new(),
        }
    }

    fn write_pending(&mut self) -> io::Result<()> {
        let bytes = std::mem::take(&mut self.pending);
        let whole_length = find_whole_length(&bytes)?;
        let (whole, rest) = bytes.split_at(whole_length);
        let mut text = str::from_utf8(whole).map_err(io::Error::other)?;
        while !text.is_empty() {
            let (call, later) = text.split_at(find_call_length(text));
            self.sink.write_text(call)?;
            text = later;
        }
        self.pending = rest.to_vec();
        Ok(())
    }
}

impl<S: TextSink> Write for WholeText<S> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.pending.extend_from_slice(bytes);
        self.write_pending()?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// How much of `text` one call takes without splitting a character.
fn find_call_length(text: &str) -> usize {
    let mut length = text.len().min(MAX_CALL_BYTES);
    while !text.is_char_boundary(length) {
        length -= 1;
    }
    length
}

/// How many bytes at the start are whole characters. What follows them is the
/// start of one more.
fn find_whole_length(bytes: &[u8]) -> io::Result<usize> {
    match str::from_utf8(bytes) {
        Ok(_) => Ok(bytes.len()),
        Err(error) if error.error_len().is_none() => Ok(error.valid_up_to()),
        Err(error) => Err(io::Error::new(io::ErrorKind::InvalidData, error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct RecordingSink {
        calls: Vec<String>,
    }

    impl TextSink for RecordingSink {
        fn write_text(&mut self, text: &str) -> io::Result<()> {
            self.calls.push(text.to_owned());
            Ok(())
        }
    }

    #[test]
    fn a_character_split_at_every_byte_arrives_whole() {
        let text = "a é 界 🦀 z";
        for piece_length in 1..=text.len() {
            let mut writer = WholeText::new(RecordingSink::default());
            for piece in text.as_bytes().chunks(piece_length) {
                writer.write_all(piece).unwrap();
            }
            assert_eq!(writer.sink.calls.concat(), text, "{piece_length}");
            assert_eq!(writer.pending, b"");
        }
    }

    #[test]
    fn long_text_is_passed_on_in_pieces_that_keep_characters_whole() {
        let text = "界".repeat(3000);
        let mut writer = WholeText::new(RecordingSink::default());
        writer.write_all(text.as_bytes()).unwrap();
        assert_eq!(writer.sink.calls.concat(), text);
        assert_eq!(writer.sink.calls.len(), 3);
        assert!(
            writer
                .sink
                .calls
                .iter()
                .all(|call| call.len() <= MAX_CALL_BYTES)
        );
    }

    #[test]
    fn bytes_that_can_never_be_text_are_refused_and_not_kept() {
        let mut writer = WholeText::new(RecordingSink::default());
        let error = writer.write(b"\xff").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        writer.write_all("é".as_bytes()).unwrap();
        assert_eq!(writer.sink.calls, ["é"]);
    }
}
