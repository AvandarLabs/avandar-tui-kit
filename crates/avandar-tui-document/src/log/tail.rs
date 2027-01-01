//! The end of a log file.

use std::borrow::Cow;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

use crate::error::DocumentError;

/// How much of a file's end is read.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TailSettings {
    /// The most bytes kept from the end of the file. Default: 262,144.
    pub max_bytes: u64,
    /// The most lines kept, counted from the end. With 0 the text is empty.
    /// Default: 2,000.
    pub max_lines: usize,
}

impl Default for TailSettings {
    fn default() -> Self {
        Self {
            max_bytes: 262_144,
            max_lines: 2_000,
        }
    }
}

/// The end of a text file. `Debug` shows the number of bytes and the two flags.
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq)]
pub struct LogTail {
    /// Whole lines, except when one line is longer than `max_bytes`.
    pub text: String,
    /// Whether earlier content was left out.
    pub is_truncated: bool,
    /// Whether bytes that are not UTF-8 were replaced.
    pub is_lossy: bool,
}

impl LogTail {
    /// Reads the end of the file at `path`. An empty file gives empty text.
    ///
    /// # Errors
    ///
    /// [`DocumentError::NotAFile`] for anything but a regular file, which is
    /// checked before it is opened, and [`DocumentError::ReadLog`] when
    /// reading fails.
    pub fn read(path: &Path, settings: &TailSettings) -> Result<Self, DocumentError> {
        let to_error = |source| DocumentError::ReadLog {
            path: path.to_owned(),
            source,
        };
        // Checked before opening: opening a pipe blocks until it has a writer.
        if !fs::metadata(path).map_err(to_error)?.is_file() {
            return Err(DocumentError::NotAFile {
                path: path.to_owned(),
            });
        }
        let (bytes, has_earlier_content) = read_end(path, settings.max_bytes).map_err(to_error)?;
        Ok(Self::from_bytes(&bytes, has_earlier_content, settings))
    }

    /// The end of `bytes`. `has_earlier_content` says that they start in the
    /// middle of a file, so a first partial line is dropped, unless it is the
    /// only line. Then only the rest of a broken character is dropped.
    ///
    /// ```
    /// use avandar_tui_document::{LogTail, TailSettings};
    ///
    /// let tail = LogTail::from_bytes(b"rtial\none\ntwo\n", true, &TailSettings::default());
    /// assert_eq!(tail.text, "one\ntwo\n");
    /// assert!(tail.is_truncated);
    /// ```
    #[must_use]
    pub fn from_bytes(bytes: &[u8], has_earlier_content: bool, settings: &TailSettings) -> Self {
        let max_bytes = usize::try_from(settings.max_bytes).unwrap_or(usize::MAX);
        let start = bytes.len().saturating_sub(max_bytes);
        let is_cut = has_earlier_content || start > 0;
        let is_line_start = start > 0 && bytes[start - 1] == b'\n';
        let mut end_bytes = &bytes[start..];
        if is_cut && !is_line_start {
            end_bytes = drop_partial_line(end_bytes);
        }
        let last_lines = keep_last_lines(end_bytes, settings.max_lines);
        let text = String::from_utf8_lossy(last_lines);
        Self {
            is_truncated: is_cut || last_lines.len() < end_bytes.len(),
            is_lossy: matches!(text, Cow::Owned(_)),
            text: text.into_owned(),
        }
    }
}

impl fmt::Debug for LogTail {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LogTail")
            .field("num_bytes", &self.text.len())
            .field("is_truncated", &self.is_truncated)
            .field("is_lossy", &self.is_lossy)
            .finish_non_exhaustive()
    }
}

/// The last `max_bytes` of a file, with the byte before them when there is
/// one, and whether more came earlier.
fn read_end(path: &Path, max_bytes: u64) -> io::Result<(Vec<u8>, bool)> {
    let mut file = File::open(path)?;
    // One extra byte, so that a cut exactly between two lines loses neither.
    let max_read = max_bytes.saturating_add(1);
    let start = file.metadata()?.len().saturating_sub(max_read);
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::new();
    file.take(max_read).read_to_end(&mut bytes)?;
    Ok((bytes, start > 0))
}

/// `bytes` from their second line on. When there is none, all of it but the
/// rest of a broken character.
fn drop_partial_line(bytes: &[u8]) -> &[u8] {
    let line_end = bytes.iter().position(|byte| *byte == b'\n');
    match line_end.map(|end| &bytes[end + 1..]) {
        Some(rest) if !rest.is_empty() => rest,
        _ => {
            let is_continuation = |byte: &&u8| **byte & 0b1100_0000 == 0b1000_0000;
            let num_broken = bytes.iter().take(3).take_while(is_continuation).count();
            &bytes[num_broken..]
        }
    }
}

fn keep_last_lines(bytes: &[u8], max_lines: usize) -> &[u8] {
    if max_lines == 0 {
        return &[];
    }
    let without_last_ending = bytes.strip_suffix(b"\n").unwrap_or(bytes);
    let line_ends = without_last_ending.iter().enumerate().rev();
    let start = line_ends
        .filter(|(_, byte)| **byte == b'\n')
        .nth(max_lines - 1)
        .map_or(0, |(end, _)| end + 1);
    &bytes[start..]
}
