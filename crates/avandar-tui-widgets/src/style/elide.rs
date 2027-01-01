//! Shortening file names and paths in the middle, where they say least.

use super::fit::{ELLIPSIS, take_cells, truncate_to_width};
use super::width::{cell_width, text_to_portable};

#[cfg(test)]
mod tests;

/// A file name cut in the middle, keeping its start and its whole extension:
/// `quarterly-re….pdf`.
///
/// When not one character of the name fits beside the extension, the name is
/// cut at its end.
///
/// ```
/// use avandar_tui_widgets::style::elide::elide_file_name;
///
/// assert_eq!(elide_file_name("quarterly-report.pdf", 17), "quarterly-re….pdf");
/// ```
#[must_use]
pub fn elide_file_name(name: &str, width: usize) -> String {
    let name = text_to_portable(name);
    if cell_width(&name) <= width {
        return name.into_owned();
    }
    let (stem, extension) = split_extension(&name);
    let start = width
        .checked_sub(cell_width(extension) + 1)
        .map_or("", |room| take_cells(stem, room));
    if start.is_empty() || extension.is_empty() {
        return truncate_to_width(&name, width).into_owned();
    }
    format!("{start}{ELLIPSIS}{extension}")
}

/// A directory path cut in the middle, keeping its first part and as much of
/// its end as fits: `notes/…/2026/june`. Separators are `/`.
///
/// When the first part and one character of the last do not fit, the path is
/// cut at its end.
///
/// ```
/// use avandar_tui_widgets::style::elide::elide_directory;
///
/// let path = "notes/archive/meetings/2026/june";
/// assert_eq!(elide_directory(path, 17), "notes/…/2026/june");
/// ```
#[must_use]
pub fn elide_directory(path: &str, width: usize) -> String {
    let path = text_to_portable(path);
    if cell_width(&path) <= width {
        return path.into_owned();
    }
    elide_middle(&path, width).unwrap_or_else(|| truncate_to_width(&path, width).into_owned())
}

/// `None` when nothing between the first and the last part can be left out, or
/// when that is not enough.
fn elide_middle(path: &str, width: usize) -> Option<String> {
    let (first_end, _) = path
        .char_indices()
        .skip(1)
        .find(|(_, character)| *character == '/')?;
    let head = &path[..first_end];
    let room = width.checked_sub(cell_width(head) + cell_width("/…/"))?;
    // Where a part after the first starts, from the last one back.
    let starts = path
        .trim_end_matches('/')
        .rmatch_indices('/')
        .map(|(position, _)| position + 1)
        .take_while(|&start| start > first_end + 1);
    // Each part is measured once, with the slashes after it.
    let (mut tail_start, mut last_start) = (path.len(), None);
    let mut num_used_cells = 0;
    for start in starts {
        last_start.get_or_insert(start);
        num_used_cells += cell_width(&path[start..tail_start]);
        if num_used_cells > room {
            break;
        }
        tail_start = start;
    }
    let tail = if tail_start < path.len() {
        path[tail_start..].to_owned()
    } else {
        truncate_last_part(&path[last_start?..], room)?
    };
    Some(format!("{head}/{ELLIPSIS}/{tail}"))
}

/// The start of the last part, when at least one character of it fits.
fn truncate_last_part(part: &str, room: usize) -> Option<String> {
    let start = take_cells(part, room.checked_sub(1)?);
    (!start.is_empty()).then(|| format!("{start}{ELLIPSIS}"))
}

/// `name` before and from the dot of its extension. A name that starts with
/// its only dot has none.
fn split_extension(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(dot) if dot > 0 && dot + 1 < name.len() => name.split_at(dot),
        _ => (name, ""),
    }
}
