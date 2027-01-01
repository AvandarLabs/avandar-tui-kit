//! Whether an editor should open a file.

use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

/// How much of a file is looked at.
const MAX_BYTES: u64 = 8 * 1024;
/// The byte order marks of UTF-8 and of both kinds of UTF-16. The mark of
/// little-endian UTF-32 starts with the last one.
const BYTE_ORDER_MARKS: [&[u8]; 3] = [b"\xEF\xBB\xBF", b"\xFE\xFF", b"\xFF\xFE"];

/// Whether the bytes at the start of a file look like text: a byte order
/// mark, or no zero byte.
#[must_use]
pub fn is_probably_text(bytes: &[u8]) -> bool {
    BYTE_ORDER_MARKS.iter().any(|mark| bytes.starts_with(mark)) || !bytes.contains(&0)
}

/// Whether an editor should open `path`. A missing, empty or unreadable file
/// counts as text. Anything else that is not a regular file, such as a
/// directory or a pipe, does not. Reads at most 8 KiB.
#[must_use]
pub fn is_text_file(path: &Path) -> bool {
    let Ok(metadata) = fs::metadata(path) else {
        return true;
    };
    if !metadata.is_file() {
        return false;
    }
    let mut bytes = Vec::new();
    let result = File::open(path).and_then(|file| file.take(MAX_BYTES).read_to_end(&mut bytes));
    result.is_err() || is_probably_text(&bytes)
}
