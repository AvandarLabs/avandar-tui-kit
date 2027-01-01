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
    pub entries: Vec<Entry>,
    /// Why some are missing. `None` when everybody is there.
    pub gap: Option<ListEvidence>,
}

impl Listing {
    /// A list that shows nobody, for this reason.
    pub const fn without_entries(gap: ListEvidence) -> Self {
        Self {
            entries: Vec::new(),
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
        if self.gap != Some(ListEvidence::Inconsistent) {
            self.gap = Some(gap);
        }
    }
}

/// Who is left of the group of `child`, which has ended and is uncollected.
///
/// The child is there until it is collected, so a list that claims to be whole
/// and misses it is wrong, and nothing in it counts. One with a gap may miss the
/// child as it misses others, so a survivor that it does show counts. Showing
/// others, but neither the child nor a survivor, stays inconsistent: nothing
/// tells that the gap is why.
pub fn who_is_left(listing: &Listing, child: i32) -> Left {
    let mut members = listing.entries.iter().filter(|entry| entry.group == child);
    let has_child = members.clone().any(|entry| entry.id == child);
    match listing.gap {
        None if !has_child => Left::Unclear(ListEvidence::Inconsistent),
        _ if members.any(|entry| !entry.has_ended) => Left::Somebody,
        None => Left::Nobody,
        Some(gap) if has_child || listing.entries.is_empty() => Left::Unclear(gap),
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

/// Why the system gave no list at all. One that is refused or does not exist is
/// out of reach. Anything else, such as too many open files, may pass.
pub fn explain_missing_list(error: &io::Error) -> ListEvidence {
    match error.kind() {
        io::ErrorKind::PermissionDenied | io::ErrorKind::NotFound => ListEvidence::Unavailable,
        _ => ListEvidence::Inconsistent,
    }
}

/// Whether reading the entry of a process failed because it was collected while
/// the list was being read. `no_such_process` is the system's number for that.
#[cfg(any(not(target_os = "macos"), test))]
pub fn is_already_collected(error: &io::Error, no_such_process: i32) -> bool {
    error.kind() == io::ErrorKind::NotFound || error.raw_os_error() == Some(no_such_process)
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
pub mod tests {
    use super::*;

    const CHILD: i32 = 4242;
    /// The ended child alone, as `ps` shows it.
    const CHILD_IN_PS: &str = " 4242  4242 Z   \n";

    const UNAVAILABLE: Left = Left::Unclear(ListEvidence::Unavailable);
    const INCONSISTENT: Left = Left::Unclear(ListEvidence::Inconsistent);

    fn create_listing(entries: impl Iterator<Item = Option<Entry>>) -> Listing {
        let mut listing = Listing::default();
        for entry in entries {
            listing.add(entry);
        }
        listing
    }

    fn left_in_ps(output: &str) -> Left {
        let listing = create_listing(output.lines().map(read_entry_from_ps));
        who_is_left(&listing, CHILD)
    }

    fn left_in_stats(stats: &[&str]) -> Left {
        let listing = create_listing(stats.iter().map(|stat| read_entry_from_stat(stat)));
        who_is_left(&listing, CHILD)
    }

    /// Who is left by this output of `ps`, when something is missing from it.
    fn left_with_gap(output: &str, gap: ListEvidence) -> Left {
        let mut listing = create_listing(output.lines().map(read_entry_from_ps));
        listing.add_gap(gap);
        who_is_left(&listing, CHILD)
    }

    /// A line of `/proc/<id>/stat` as Linux 6 writes it.
    pub fn build_stat(id: i32, name: &str, state: char, group: i32, num_threads: u32) -> String {
        format!(
            "{id} ({name}) {state} 1 {group} {group} 0 -1 4228108 141 0 0 0 0 0 0 0 20 0 \
             {num_threads} 0 8161 0 0 18446744073709551615 0 0 0 0 0 0 0 0 0 0 0 0 17 5 0 0 0 0 0\n"
        )
    }

    #[test]
    fn only_the_ended_child_is_nobody() {
        assert_eq!(
            left_in_ps("    1     1 Ss  \n 4242  4242 Z   \n  977   977 S+  \n"),
            Left::Nobody
        );
        assert_eq!(
            left_in_stats(&[
                &build_stat(1, "init", 'S', 1, 1),
                &build_stat(CHILD, "fixture", 'Z', CHILD, 1)
            ]),
            Left::Nobody
        );
    }

    #[test]
    fn a_living_member_is_somebody() {
        assert_eq!(
            left_in_ps(" 4242  4242 Z+  \n 4243  4242 S   \n"),
            Left::Somebody
        );
        assert_eq!(
            left_in_stats(&[
                &build_stat(CHILD, "fixture", 'Z', CHILD, 1),
                &build_stat(4243, "fixture", 'S', CHILD, 1)
            ]),
            Left::Somebody
        );
    }

    #[test]
    fn a_member_that_ended_too_is_nobody() {
        assert_eq!(
            left_in_ps(" 4242  4242 Z   \n 4243  4242 Z   \n"),
            Left::Nobody
        );
        assert_eq!(
            left_in_stats(&[
                &build_stat(CHILD, "fixture", 'Z', CHILD, 1),
                &build_stat(4243, "fixture", 'X', CHILD, 1)
            ]),
            Left::Nobody
        );
    }

    #[test]
    fn a_member_with_living_threads_is_somebody() {
        assert_eq!(
            left_in_stats(&[
                &build_stat(CHILD, "fixture", 'Z', CHILD, 1),
                &build_stat(4243, "fixture", 'Z', CHILD, 2)
            ]),
            Left::Somebody
        );
    }

    #[test]
    fn a_list_without_the_child_is_unclear() {
        assert_eq!(left_in_ps(""), INCONSISTENT);
        assert_eq!(left_in_ps(" 4243  4242 S   \n"), INCONSISTENT);
        assert_eq!(
            left_in_stats(&[&build_stat(4243, "fixture", 'S', CHILD, 1)]),
            INCONSISTENT
        );
    }

    #[test]
    fn the_one_thing_missing_from_a_list_is_why_it_is_unclear() {
        for gap in [ListEvidence::Unavailable, ListEvidence::Inconsistent] {
            assert_eq!(left_with_gap(CHILD_IN_PS, gap), Left::Unclear(gap));
            // No list at all does not have to show the child.
            assert_eq!(left_with_gap("", gap), Left::Unclear(gap));
            // One that shows others does.
            assert_eq!(left_with_gap("  977   977 S+  \n", gap), INCONSISTENT);
        }
    }

    #[test]
    fn a_survivor_counts_in_a_list_that_misses_others() {
        const SURVIVOR: &str = " 4243  4242 S   \n";

        for gap in [ListEvidence::Unavailable, ListEvidence::Inconsistent] {
            let with_child = format!("{CHILD_IN_PS}{SURVIVOR}");
            assert_eq!(left_with_gap(&with_child, gap), Left::Somebody);
            assert_eq!(left_with_gap(SURVIVOR, gap), Left::Somebody);
        }
        let malformed = format!("{CHILD_IN_PS}{SURVIVOR} 4244\n");
        assert_eq!(left_in_ps(&malformed), Left::Somebody);
    }

    #[test]
    fn a_lack_of_access_does_not_outweigh_anything_else_that_is_wrong() {
        use ListEvidence::{Inconsistent, Unavailable};

        for (gaps, expected) in [
            ([Unavailable, Unavailable], Unavailable),
            ([Unavailable, Inconsistent], Inconsistent),
            ([Inconsistent, Unavailable], Inconsistent),
        ] {
            let mut listing = Listing::default();
            for gap in gaps {
                listing.add_gap(gap);
            }
            assert_eq!(listing.gap, Some(expected), "{gaps:?}");
        }
        let malformed = format!("{CHILD_IN_PS} 4243\n");
        assert_eq!(left_with_gap(&malformed, Unavailable), INCONSISTENT);
    }

    #[test]
    fn only_a_list_that_is_refused_or_does_not_exist_is_unavailable() {
        for (kind, expected) in [
            (io::ErrorKind::PermissionDenied, UNAVAILABLE),
            (io::ErrorKind::NotFound, UNAVAILABLE),
            (io::ErrorKind::WouldBlock, INCONSISTENT),
            (io::ErrorKind::OutOfMemory, INCONSISTENT),
            (io::ErrorKind::Other, INCONSISTENT),
        ] {
            let listing = Listing::without_entries(explain_missing_list(&kind.into()));
            assert_eq!(who_is_left(&listing, CHILD), expected, "{kind}");
        }
    }

    #[test]
    fn only_macos_doubts_an_empty_group_after_a_signal_that_reached_somebody() {
        for left in [Left::Nobody, Left::Somebody, UNAVAILABLE, INCONSISTENT] {
            for (is_macos, has_reached_somebody) in
                [(false, false), (false, true), (true, false), (true, true)]
            {
                let expected = if is_macos && has_reached_somebody && left == Left::Nobody {
                    INCONSISTENT
                } else {
                    left
                };
                let judged = discount_early_list(left, is_macos, has_reached_somebody);
                assert_eq!(
                    judged, expected,
                    "{left:?} {is_macos} {has_reached_somebody}"
                );
            }
        }
    }

    #[test]
    fn only_a_missing_entry_or_process_counts_as_collected() {
        const NO_SUCH_PROCESS: i32 = 3;
        let is_collected = |error| is_already_collected(&error, NO_SUCH_PROCESS);

        assert!(is_collected(io::Error::from(io::ErrorKind::NotFound)));
        assert!(is_collected(io::Error::from_raw_os_error(NO_SUCH_PROCESS)));
        assert!(!is_collected(io::Error::from(
            io::ErrorKind::PermissionDenied
        )));
        assert!(!is_collected(io::Error::other("something else")));
    }

    #[test]
    fn a_name_may_hold_spaces_and_brackets() {
        let stat = build_stat(4243, "a) Z 1 (b", 'S', CHILD, 3);

        assert_eq!(
            read_entry_from_stat(&stat),
            Some(Entry {
                id: 4243,
                group: CHILD,
                has_ended: false
            })
        );
    }

    #[test]
    fn text_that_cannot_be_read_is_unclear() {
        assert_eq!(left_in_ps(" 4242  4242 Z   \n 4243\n"), INCONSISTENT);
        assert_eq!(left_in_ps("ps: illegal option\n"), INCONSISTENT);
        assert_eq!(read_entry_from_stat("4243 (fixture"), None);
        assert_eq!(read_entry_from_stat("4243 (fixture) S 1 4242"), None);
        assert_eq!(read_entry_from_stat(""), None);
    }
}
