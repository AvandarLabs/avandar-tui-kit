//! Where text can be cut without splitting a character.

/// The longest start of `text` that is at most `max_bytes` long and ends between
/// two characters, as a length in bytes. Use it to cut text to a size limit,
/// for example a panic message that is kept or one console call.
pub fn find_char_boundary_at_or_before(text: &str, max_bytes: usize) -> usize {
    let mut length = text.len().min(max_bytes);
    while !text.is_char_boundary(length) {
        length -= 1;
    }
    length
}
