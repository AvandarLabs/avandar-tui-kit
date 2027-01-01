//! Reading the system's list of processes.
//!
//! The answer to a signal cannot say whether a group is empty: Linux reports
//! success while the ended child is uncollected, and macOS says "not permitted"
//! both for that child alone and for a survivor of another user.

use std::io;

use super::{Left, ListEvidence};

/// One process in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    /// Its id.
    id: i32,
    /// The id of its process group.
    group: i32,
    /// Whether it ended and waits for its parent to collect it.
    has_ended: bool,
}

/// What the system shows of its processes.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Listing {
    /// The processes whose entry was read and understood.
    pub entries: Vec<Entry>,
    /// Processes that are there, and whose entry was not read this time.
    pub unread: Vec<i32>,
    /// Why some are missing. `None` when everybody is there.
    pub gap: Option<ListEvidence>,
}

impl Listing {
    /// A list that shows nobody, for this reason.
    pub const fn without_entries(gap: ListEvidence) -> Self {
        Self {
            entries: Vec::new(),
            unread: Vec::new(),
            gap: Some(gap),
        }
    }

    /// Adds an entry, or the gap in its place when it could not be understood.
    pub fn add(&mut self, entry: Option<Entry>) {
        match entry {
            Some(entry) => self.entries.push(entry),
            None => self.add_gap(ListEvidence::Inconsistent),
        }
    }

    /// Something is missing. That the app lacks access is the reason only when
    /// it is the one reason.
    pub fn add_gap(&mut self, gap: ListEvidence) {
        self.gap = self.gap.max(Some(gap));
    }

    /// The entry of `process` is missing, for this reason.
    #[cfg(any(not(target_os = "macos"), test))]
    pub fn add_unread(&mut self, process: i32, gap: ListEvidence) {
        if gap == ListEvidence::Unread {
            self.unread.push(process);
        }
        self.add_gap(gap);
    }
}

/// Who is left of the group of `child`, which has ended and is uncollected.
///
/// The child is there until it is collected, so a list that claims to be whole
/// and misses it is wrong, and nothing in it counts. One with a gap may miss the
/// child as it misses others, so a survivor that it does show counts. Showing
/// others, but neither the child nor a survivor, stays inconsistent: nothing
/// tells that the gap is why, unless it was the child's own entry that was not
/// read.
pub fn who_is_left(listing: &Listing, child: i32) -> Left {
    let mut members = listing.entries.iter().filter(|entry| entry.group == child);
    let has_child = members.clone().any(|entry| entry.id == child);
    let is_child_listed = has_child || listing.unread.contains(&child);
    match listing.gap {
        None if !has_child => Left::Unclear(ListEvidence::Inconsistent),
        _ if members.any(|entry| !entry.has_ended) => Left::Somebody,
        None => Left::Nobody,
        Some(gap) if is_child_listed || listing.entries.is_empty() => Left::Unclear(gap),
        Some(_) => Left::Unclear(ListEvidence::Inconsistent),
    }
}

/// What `left` is worth. macOS reports success only for a signal that reached
/// a living process, so a list that shows nobody right after one was read
/// before that process was gone.
pub fn discount_early_list(left: Left, is_macos: bool, has_reached_somebody: bool) -> Left {
    if is_macos && left == Left::Nobody && has_reached_somebody {
        Left::Unclear(ListEvidence::Inconsistent)
    } else {
        left
    }
}

/// Whether something was not read for a reason that lies in the moment, such as
/// too many open files. That it is refused, does not exist or is no text is
/// what the system says about the thing itself.
#[cfg(any(not(target_os = "macos"), test))]
pub fn may_pass(error: &io::Error) -> bool {
    use io::ErrorKind::{InvalidData, NotFound, PermissionDenied};

    !matches!(error.kind(), InvalidData | NotFound | PermissionDenied)
}

/// Why the system gave no list at all. One that is refused or does not exist is
/// out of reach. Otherwise nothing was read that could be wrong.
pub fn explain_missing_list(error: &io::Error) -> ListEvidence {
    match error.kind() {
        io::ErrorKind::PermissionDenied | io::ErrorKind::NotFound => ListEvidence::Unavailable,
        _ => ListEvidence::Unread,
    }
}

/// Why a list broke off. The app had access to it until then.
#[cfg(any(not(target_os = "macos"), test))]
pub fn explain_cut_list(error: &io::Error) -> ListEvidence {
    if may_pass(error) {
        ListEvidence::Unread
    } else {
        ListEvidence::Inconsistent
    }
}

/// Whether reading the entry of a process failed because it was collected while
/// the list was being read. `no_such_process` is the system's number for that.
#[cfg(any(not(target_os = "macos"), test))]
pub fn is_already_collected(error: &io::Error, no_such_process: i32) -> bool {
    error.kind() == io::ErrorKind::NotFound || error.raw_os_error() == Some(no_such_process)
}

/// Reads all that `ps -A -o pid=,pgid=,stat=` writes. It writes plain text only,
/// so a list with other bytes is wrong, even when every line can be understood.
#[cfg(any(target_os = "macos", test))]
pub fn read_list_from_ps(output: &[u8]) -> Listing {
    use std::borrow::Cow;

    let text = String::from_utf8_lossy(output);
    let mut listing = Listing::default();
    for line in text.lines() {
        listing.add(read_entry_from_ps(line));
    }
    // Only text in which something was replaced is a new one.
    if matches!(text, Cow::Owned(_)) {
        listing.add_gap(ListEvidence::Inconsistent);
    }
    listing
}

/// Reads a line of `ps -A -o pid=,pgid=,stat=`. `None` when it is not what it
/// should be.
#[cfg(any(target_os = "macos", test))]
pub fn read_entry_from_ps(line: &str) -> Option<Entry> {
    let mut fields = line.split_whitespace();
    Some(Entry {
        id: fields.next()?.parse().ok()?,
        group: fields.next()?.parse().ok()?,
        has_ended: fields.next()?.starts_with('Z'),
    })
}

/// Reads one `/proc/<id>/stat`. `None` when it is not what it should be.
///
/// The name stands in brackets and may itself hold spaces and brackets, so
/// the fields are counted from the last closing one.
#[cfg(any(not(target_os = "macos"), test))]
pub fn read_entry_from_stat(stat: &str) -> Option<Entry> {
    /// Fields between the group and the number of threads.
    const NUM_FIELDS_BETWEEN: usize = 14;

    let id = stat.split_whitespace().next()?.parse().ok()?;
    let (_, fields) = stat.rsplit_once(')')?;
    let mut fields = fields.split_whitespace();
    let state = fields.next()?;
    let group = fields.nth(1)?.parse().ok()?;
    // A process whose first thread ended looks like one that ended, while its
    // other threads go on.
    let num_threads: u32 = fields.nth(NUM_FIELDS_BETWEEN)?.parse().ok()?;
    Some(Entry {
        id,
        group,
        has_ended: matches!(state, "Z" | "X") && num_threads <= 1,
    })
}

#[cfg(test)]
pub mod tests;
