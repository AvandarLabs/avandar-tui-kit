//! Reading the system's list of processes.
//!
//! The answer to a signal cannot say whether a group is empty: Linux reports
//! success while the ended child is uncollected, and macOS says "not permitted"
//! both for that child alone and for a survivor of another user.

use super::Left;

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

/// Who is left of the group of `child`, which has ended and is uncollected.
///
/// A list without the child cannot be trusted. It is there until it is
/// collected, so the list hides something.
pub fn who_is_left(entries: &[Entry], child: i32) -> Left {
    let mut members = entries.iter().filter(|entry| entry.group == child);
    if !members.clone().any(|entry| entry.id == child) {
        Left::Unclear
    } else if members.any(|entry| !entry.has_ended) {
        Left::Somebody
    } else {
        Left::Nobody
    }
}

/// Reads the output of `ps -A -o pid=,pgid=,stat=`. `None` when a line is not
/// what it should be.
#[cfg(any(target_os = "macos", test))]
pub fn read_ps(output: &str) -> Option<Vec<Entry>> {
    output
        .lines()
        .map(|line| {
            let mut fields = line.split_whitespace();
            Some(Entry {
                id: fields.next()?.parse().ok()?,
                group: fields.next()?.parse().ok()?,
                has_ended: fields.next()?.starts_with('Z'),
            })
        })
        .collect()
}

/// Reads one `/proc/<id>/stat`. `None` when it is not what it should be.
///
/// The name stands in brackets and may itself hold spaces and brackets, so
/// the fields are counted from the last closing one.
#[cfg(any(not(target_os = "macos"), test))]
pub fn read_stat(stat: &str) -> Option<Entry> {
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
mod tests {
    use super::*;

    const CHILD: i32 = 4242;

    fn left_in_ps(output: &str) -> Left {
        read_ps(output).map_or(Left::Unclear, |entries| who_is_left(&entries, CHILD))
    }

    fn left_in_stats(stats: &[&str]) -> Left {
        stats
            .iter()
            .map(|stat| read_stat(stat))
            .collect::<Option<Vec<_>>>()
            .map_or(Left::Unclear, |entries| who_is_left(&entries, CHILD))
    }

    /// A line of `/proc/<id>/stat` as Linux 6 writes it.
    fn build_stat(id: i32, name: &str, state: char, group: i32, num_threads: u32) -> String {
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
        assert_eq!(left_in_ps(""), Left::Unclear);
        assert_eq!(left_in_ps(" 4243  4242 S   \n"), Left::Unclear);
        assert_eq!(
            left_in_stats(&[&build_stat(4243, "fixture", 'S', CHILD, 1)]),
            Left::Unclear
        );
    }

    #[test]
    fn a_name_may_hold_spaces_and_brackets() {
        let stat = build_stat(4243, "a) Z 1 (b", 'S', CHILD, 3);

        assert_eq!(
            read_stat(&stat),
            Some(Entry {
                id: 4243,
                group: CHILD,
                has_ended: false
            })
        );
    }

    #[test]
    fn text_that_cannot_be_read_is_unclear() {
        assert_eq!(left_in_ps(" 4242  4242 Z   \n 4243\n"), Left::Unclear);
        assert_eq!(left_in_ps("ps: illegal option\n"), Left::Unclear);
        assert_eq!(read_stat("4243 (fixture"), None);
        assert_eq!(read_stat("4243 (fixture) S 1 4242"), None);
        assert_eq!(read_stat(""), None);
    }
}
