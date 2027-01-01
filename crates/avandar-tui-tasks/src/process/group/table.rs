//! Reading the system's list of processes.
//!
//! The answer to a signal cannot say whether a group is empty: Linux reports
//! success while the ended child is uncollected, and macOS says "not permitted"
//! both for that child alone and for a survivor of another user.

#[cfg(any(not(target_os = "macos"), test))]
use std::io;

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

/// What `left` is worth. macOS reports success only for a signal that reached
/// a living process, so a list that shows nobody right after one was read
/// before that process was gone.
pub fn discount_early_list(left: Left, is_macos: bool, has_reached_somebody: bool) -> Left {
    if is_macos && left == Left::Nobody && has_reached_somebody {
        Left::Unclear
    } else {
        left
    }
}

/// Whether reading the entry of a process failed because it was collected while
/// the list was being read. `no_such_process` is the system's number for that.
#[cfg(any(not(target_os = "macos"), test))]
pub fn is_already_collected(error: &io::Error, no_such_process: i32) -> bool {
    error.kind() == io::ErrorKind::NotFound || error.raw_os_error() == Some(no_such_process)
}

/// Reads the output of `ps -A -o pid=,pgid=,stat=`. `None` when a line is not
/// what it should be.
#[cfg(any(target_os = "macos", test))]
pub fn read_entries_from_ps(output: &str) -> Option<Vec<Entry>> {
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

/// Whether a list from `/proc` that shows the first process shows those of
/// every user. `first_owner` is the user of that process, and `user` the app's.
///
/// An entry of another user that can be read proves it. The app's own proves
/// nothing, so then the mount has to. Root is taken to see everybody.
#[cfg(any(not(target_os = "macos"), test))]
pub fn has_every_user(first_owner: u32, user: u32, hides_nobody: impl FnOnce() -> bool) -> bool {
    first_owner != user || user == 0 || hides_nobody()
}

/// Whether `/proc` shows a member of `groups` that other users' processes
/// exist. `mounts` is `/proc/self/mounts`, where the last entry for a place
/// counts, and `group_map` is `/proc/self/gid_map`. Whatever cannot be told
/// from them counts as hidden.
#[cfg(any(not(target_os = "macos"), test))]
pub fn hides_nobody(mounts: &str, groups: &[u32], group_map: &str) -> bool {
    let mut lines = mounts.lines().rev();
    let Some((_, mount)) = lines.find_map(|line| line.split_once(" /proc ")) else {
        return false;
    };
    let find = |name: &str| {
        let mut options = mount.split([' ', ',']);
        options.find_map(|option| option.strip_prefix(name))
    };
    // Linux before 5.8 writes the numbers.
    match find("hidepid=") {
        // `noaccess` lists everybody, and reading the entry of another user
        // fails.
        None | Some("0" | "off" | "1" | "noaccess") => true,
        // One group is exempt. Its number is the one outside of every user
        // namespace, so inside of one the app's own numbers say nothing,
        // unless the namespace keeps them all.
        Some("2" | "invisible") => {
            let exempt = find("gid=").unwrap_or("0");
            group_map.split_whitespace().eq(["0", "0", "4294967295"])
                && groups.iter().any(|group| group.to_string() == exempt)
        }
        // `ptraceable` exempts no group.
        Some(_) => false,
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    const CHILD: i32 = 4242;

    fn left_in_ps(output: &str) -> Left {
        read_entries_from_ps(output).map_or(Left::Unclear, |entries| who_is_left(&entries, CHILD))
    }

    fn left_in_stats(stats: &[&str]) -> Left {
        stats
            .iter()
            .map(|stat| read_entry_from_stat(stat))
            .collect::<Option<Vec<_>>>()
            .map_or(Left::Unclear, |entries| who_is_left(&entries, CHILD))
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
        assert_eq!(left_in_ps(""), Left::Unclear);
        assert_eq!(left_in_ps(" 4243  4242 S   \n"), Left::Unclear);
        assert_eq!(
            left_in_stats(&[&build_stat(4243, "fixture", 'S', CHILD, 1)]),
            Left::Unclear
        );
    }

    #[test]
    fn only_macos_doubts_an_empty_group_after_a_signal_that_reached_somebody() {
        for left in [Left::Nobody, Left::Somebody, Left::Unclear] {
            for (is_macos, has_reached_somebody) in
                [(false, false), (false, true), (true, false), (true, true)]
            {
                let expected = if is_macos && has_reached_somebody && left == Left::Nobody {
                    Left::Unclear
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
        assert_eq!(left_in_ps(" 4242  4242 Z   \n 4243\n"), Left::Unclear);
        assert_eq!(left_in_ps("ps: illegal option\n"), Left::Unclear);
        assert_eq!(read_entry_from_stat("4243 (fixture"), None);
        assert_eq!(read_entry_from_stat("4243 (fixture) S 1 4242"), None);
        assert_eq!(read_entry_from_stat(""), None);
    }

    const APP: u32 = 1500;
    /// `/proc/self/gid_map` outside of any user namespace.
    pub const ALL_GROUPS: &str = "         0          0 4294967295\n";

    /// `/proc/self/mounts` in a container, with these options after those that
    /// `/proc` always has.
    pub fn build_mounts(options: &str) -> String {
        format!(
            "overlay / overlay rw,relatime 0 0\n\
             proc /proc proc rw,nosuid,nodev,noexec,relatime{options} 0 0\n\
             tmpfs /dev tmpfs rw,nosuid,size=65536k,mode=755 0 0\n\
             devpts /dev/pts devpts rw,nosuid,noexec,relatime,gid=5,mode=620,ptmxmode=666 0 0\n\
             proc /proc/bus proc ro,nosuid,nodev,noexec,relatime 0 0\n\
             proc /proc/sys proc ro,nosuid,nodev,noexec,relatime 0 0\n\
             tmpfs /proc/kcore tmpfs rw,nosuid,size=65536k,mode=755 0 0\n"
        )
    }

    /// Whether a list is evidence for an app whose user also owns process 1.
    fn is_evidence(mounts: &str, groups: &[u32], group_map: &str) -> bool {
        has_every_user(APP, APP, || hides_nobody(mounts, groups, group_map))
    }

    #[test]
    fn a_mount_that_hides_others_from_the_app_is_no_evidence() {
        let rows: [(&str, &[u32], bool); 18] = [
            ("", &[APP], true),
            (",hidepid=invisible", &[APP], false),
            (",hidepid=ptraceable", &[APP], false),
            // Others are listed. Reading the entry of one fails, and with it
            // the whole list.
            (",hidepid=noaccess", &[APP], true),
            (",gid=1700,hidepid=invisible", &[APP, 1700], true),
            (",hidepid=invisible", &[0], true),
            (",hidepid=invisible", &[APP, 0], true),
            // The numbers are what Linux wrote before 5.8.
            (",hidepid=1", &[APP], true),
            (",hidepid=2", &[APP], false),
            (",hidepid=2", &[0], true),
            (",gid=1700,hidepid=2", &[1700, APP], true),
            // Only the one group is exempt, and from `ptraceable` none is.
            (",gid=1700,hidepid=invisible", &[APP], false),
            (",gid=1700,hidepid=invisible", &[0], false),
            (",gid=1700,hidepid=invisible", &[170, 17000], false),
            (",hidepid=ptraceable", &[0], false),
            (",gid=1700,hidepid=ptraceable", &[APP, 1700], false),
            // Options that do not exist yet count as hiding.
            (",hidepid=7", &[0], false),
            (",hidepid=everything", &[0], false),
        ];
        for (options, groups, expected) in rows {
            let is_evidence = is_evidence(&build_mounts(options), groups, ALL_GROUPS);
            assert_eq!(is_evidence, expected, "{options} for {groups:?}");
        }
    }

    #[test]
    fn a_first_process_of_another_user_is_evidence_by_itself() {
        let ask = || unreachable!("the mount does not matter");

        assert!(has_every_user(0, APP, ask));
        assert!(has_every_user(APP + 1, APP, ask));
        assert!(has_every_user(0, 0, ask));
        assert!(has_every_user(APP, APP, || true));
        assert!(!has_every_user(APP, APP, || false));
    }

    #[test]
    fn only_the_last_mount_on_proc_itself_counts() {
        let hiding = build_mounts(",hidepid=invisible");
        let open = build_mounts("");
        let build_others = |options: &str| {
            format!(
                "proc /proc/bus proc rw,relatime{options} 0 0\n\
                 proc /mnt/proc proc rw,relatime{options} 0 0\n\
                 /proc /mnt/bound proc rw,relatime{options} 0 0\n\
                 proc /proc\\040old proc rw,relatime{options} 0 0\n"
            )
        };
        let hiding_others = build_others(",hidepid=invisible");
        let open_others = build_others("");
        // The system writes an empty source as nothing at all.
        let build_nameless = |options: &str| format!(" /proc proc rw{options} 0 0\n");

        let rows = [
            (format!("{open}{hiding}"), false),
            (format!("{hiding}{open}"), true),
            (format!("{open}{hiding_others}"), true),
            (format!("{hiding}{open_others}"), false),
            (build_nameless(",hidepid=invisible"), false),
            (build_nameless(""), true),
        ];
        for (mounts, expected) in rows {
            let is_evidence = is_evidence(&mounts, &[APP], ALL_GROUPS);
            assert_eq!(is_evidence, expected, "{mounts}");
        }
    }

    #[test]
    fn without_an_entry_for_proc_there_is_no_evidence() {
        let elsewhere = build_mounts("").replace(" /proc ", " /mnt/proc ");

        assert!(!is_evidence(&elsewhere, &[0], ALL_GROUPS));
        // Text that could not be read is empty.
        assert!(!is_evidence("", &[0], ALL_GROUPS));
    }

    #[test]
    fn a_group_of_a_user_namespace_is_not_known_to_be_the_exempt_one() {
        let hiding = build_mounts(",hidepid=invisible");
        let open = build_mounts("");

        for group_map in ["         0     100000      65536\n", "0 0 65536\n", ""] {
            assert!(!is_evidence(&hiding, &[0], group_map), "{group_map}");
            assert!(is_evidence(&open, &[0], group_map), "{group_map}");
        }
    }
}
