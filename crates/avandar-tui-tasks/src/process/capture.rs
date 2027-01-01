//! What is kept of a stream: its first bytes, or its lines.

/// The first bytes of a stream, up to a limit.
#[derive(Default)]
pub struct Capture {
    bytes: Vec<u8>,
    limit: usize,
    is_truncated: bool,
}

impl Capture {
    /// Keeps at most `limit` bytes.
    pub const fn new(limit: usize) -> Self {
        Self {
            bytes: Vec::new(),
            limit,
            is_truncated: false,
        }
    }

    /// Keeps what fits of `chunk`.
    pub fn push(&mut self, chunk: &[u8]) {
        let num_kept_bytes = chunk.len().min(self.limit - self.bytes.len());
        self.bytes.extend_from_slice(&chunk[..num_kept_bytes]);
        self.is_truncated |= num_kept_bytes < chunk.len();
    }

    /// Whether anything was dropped.
    pub const fn is_truncated(&self) -> bool {
        self.is_truncated
    }

    /// The bytes that were kept.
    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }
}

/// Splits a stream into lines, wherever its chunks happen to end.
pub struct LineSplitter {
    line: Vec<u8>,
    limit: usize,
    /// Whether the line in progress is longer than the limit.
    is_cut: bool,
}

impl LineSplitter {
    /// Keeps at most `limit` bytes of each line.
    pub const fn new(limit: usize) -> Self {
        Self {
            line: Vec::new(),
            limit,
            is_cut: false,
        }
    }

    /// The lines that end in `chunk`.
    pub fn push(&mut self, chunk: &[u8]) -> Vec<String> {
        let mut lines = Vec::new();
        let mut parts = chunk.split(|byte| *byte == b'\n');
        // What stands behind the last line ending starts the next line.
        let start_of_next_line = parts.next_back().unwrap_or_default();
        for part in parts {
            self.extend(part);
            lines.push(self.take_line());
        }
        self.extend(start_of_next_line);
        lines
    }

    /// The last line, when the stream ended without a line ending.
    pub fn finish(&mut self) -> Option<String> {
        let is_empty = self.line.is_empty() && !self.is_cut;
        (!is_empty).then(|| to_text(&std::mem::take(&mut self.line)))
    }

    fn extend(&mut self, part: &[u8]) {
        let num_kept_bytes = part.len().min(self.limit - self.line.len());
        self.line.extend_from_slice(&part[..num_kept_bytes]);
        self.is_cut |= num_kept_bytes < part.len();
    }

    fn take_line(&mut self) -> String {
        // In a line that was cut, the last byte is not the one before its end.
        if !self.is_cut && self.line.last() == Some(&b'\r') {
            self.line.pop();
        }
        self.is_cut = false;
        to_text(&std::mem::take(&mut self.line))
    }
}

fn to_text(line: &[u8]) -> String {
    String::from_utf8_lossy(line).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lines of `text`, read in chunks of `chunk_length` bytes.
    fn split(text: &[u8], chunk_length: usize, limit: usize) -> Vec<String> {
        let mut splitter = LineSplitter::new(limit);
        let mut lines: Vec<_> = text
            .chunks(chunk_length)
            .flat_map(|chunk| splitter.push(chunk))
            .collect();
        lines.extend(splitter.finish());
        lines
    }

    #[test]
    fn the_first_bytes_are_kept_up_to_the_limit() {
        for (chunks, kept, is_truncated) in [
            (&["abc"][..], "abc", false),
            (&["ab", "cd"], "abcd", false),
            (&["abcde"], "abcd", true),
            (&["abcd", "e"], "abcd", true),
            (&["abc", "def", "ghi"], "abcd", true),
        ] {
            let mut capture = Capture::new(4);
            for chunk in chunks {
                capture.push(chunk.as_bytes());
            }

            assert_eq!(capture.is_truncated(), is_truncated, "{chunks:?}");
            assert_eq!(capture.into_bytes(), kept.as_bytes());
        }
    }

    #[test]
    fn lines_do_not_depend_on_where_chunks_end() {
        let text = "one\r\n\ntwo ü\nthree".as_bytes();
        for chunk_length in 1..=text.len() {
            let lines = split(text, chunk_length, 100);

            assert_eq!(lines, ["one", "", "two ü", "three"], "{chunk_length}");
        }
    }

    #[test]
    fn a_final_line_ending_starts_no_line() {
        assert_eq!(split(b"one\n", 100, 100), ["one"]);
        assert_eq!(split(b"one\n\n", 100, 100), ["one", ""]);
        assert_eq!(split(b"", 100, 100), [""; 0]);
    }

    #[test]
    fn the_rest_of_a_long_line_is_dropped() {
        for chunk_length in 1..=8 {
            assert_eq!(split(b"abcdef\r\ngh\n", chunk_length, 4), ["abcd", "gh"]);
            assert_eq!(split(b"abcdef", chunk_length, 4), ["abcd"]);
            assert_eq!(split(b"abc\r\ngh", chunk_length, 4), ["abc", "gh"]);
        }
        assert_eq!(split(b"ab\ncd", 100, 0), ["", ""]);
    }

    #[test]
    fn only_the_carriage_return_before_the_line_ending_is_dropped() {
        assert_eq!(split(b"10%\r20%\r\r\n", 100, 100), ["10%\r20%\r"]);
        assert_eq!(split(b"abc\rdef\n", 100, 4), ["abc\r"]);
    }

    #[test]
    fn bytes_that_are_not_text_are_replaced() {
        assert_eq!(split(b"a\xffb\n", 1, 100), ["a\u{fffd}b"]);
    }
}
