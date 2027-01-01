//! What the way `/proc` is mounted shows of other users' processes.

use std::io;

use super::ListEvidence;

/// What `/proc` shows the app of the processes of other users.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mount {
    /// All of them, as far as is known.
    Open,
    /// That they are there. Reading the entry of one fails.
    Refusing,
    /// Nothing. They are not even listed.
    Hiding,
    /// `/proc` is not mounted.
    Absent,
    /// The system did not say, or said something that is not known here.
    Untold,
}

/// Reads `/proc/self/mounts`, where the last entry for a place counts. `groups`
/// are the app's own, or `None` when they could not be read, and `group_map` is
/// `/proc/self/gid_map`.
pub fn read_mount(
    mounts: Result<&[u8], &io::Error>,
    groups: Option<&[u32]>,
    group_map: Result<&str, &io::Error>,
) -> Mount {
    let mounts = match mounts {
        // Not every mount point has a name in UTF-8.
        Ok(mounts) => String::from_utf8_lossy(mounts),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Mount::Absent,
        Err(_) => return Mount::Untold,
    };
    let mut lines = mounts.lines().rev();
    let Some((_, mount)) = lines.find_map(|line| line.split_once(" /proc ")) else {
        return Mount::Untold;
    };
    let find = |name: &str| {
        let mut options = mount.split([' ', ',']);
        options.find_map(|option| option.strip_prefix(name))
    };
    let is_exempt = || is_in_group(find("gid=").unwrap_or("0"), groups, group_map);
    // Linux before 5.8 writes the numbers.
    match find("hidepid=") {
        Some("1" | "noaccess") if is_exempt() == Some(false) => Mount::Refusing,
        // `noaccess` lists everybody. To an app that may be exempt it does not
        // account for an entry that cannot be read.
        None | Some("0" | "off" | "1" | "noaccess") => Mount::Open,
        Some("2" | "invisible") => match is_exempt() {
            Some(true) => Mount::Open,
            Some(false) => Mount::Hiding,
            None => Mount::Untold,
        },
        // It exempts no group.
        Some("ptraceable") => Mount::Hiding,
        Some(_) => Mount::Untold,
    }
}

/// Whether one of `groups` is `exempt`, the group that a mount hides nothing
/// from. `None` when that cannot be told.
///
/// The mount names the group by its number outside of every user namespace. In
/// one that renumbers groups the app's own numbers say nothing, and that never
/// changes. What the mount hides is then refused as evidence for good, which is
/// a restriction, and an abandoned run must not wait for it to end. So the
/// answer is no there.
fn is_in_group(
    exempt: &str,
    groups: Option<&[u32]>,
    group_map: Result<&str, &io::Error>,
) -> Option<bool> {
    let groups = groups?;
    let is_renumbered = match group_map {
        Ok(group_map) => !group_map.split_whitespace().eq(["0", "0", "4294967295"]),
        // A kernel without user namespaces has no map, and renumbers nothing.
        Err(error) if error.kind() == io::ErrorKind::NotFound => false,
        Err(_) => return None,
    };
    Some(!is_renumbered && groups.iter().any(|group| group.to_string() == exempt))
}

/// What a list from `/proc` misses, judged by its first process. `first_owner`
/// is the user of that process, or why its entry could not be read, and `user`
/// the app's.
///
/// An entry of another user that can be read proves that everybody is there.
/// The app's own proves nothing, so then the mount has to. Root is taken to see
/// everybody.
pub fn find_gap(
    first_owner: Result<u32, &io::Error>,
    user: u32,
    mount: impl FnOnce() -> Mount,
) -> Option<ListEvidence> {
    match first_owner {
        Ok(owner) if owner != user || user == 0 => None,
        Ok(_) => match mount() {
            Mount::Open | Mount::Refusing => None,
            Mount::Hiding => Some(ListEvidence::Unavailable),
            Mount::Absent | Mount::Untold => Some(ListEvidence::Inconsistent),
        },
        Err(error) => Some(explain_unread_entry(error, mount())),
    }
}

/// Why the entry of a process that exists could not be read. The failure alone
/// does not show that the app lacks access: the mount has to account for it.
pub fn explain_unread_entry(error: &io::Error, mount: Mount) -> ListEvidence {
    let is_accounted_for = match error.kind() {
        io::ErrorKind::NotFound => matches!(mount, Mount::Hiding | Mount::Absent),
        io::ErrorKind::PermissionDenied => matches!(mount, Mount::Refusing | Mount::Hiding),
        _ => false,
    };
    if is_accounted_for {
        ListEvidence::Unavailable
    } else {
        ListEvidence::Inconsistent
    }
}

#[cfg(test)]
pub mod tests {
    use io::ErrorKind::{NotFound, PermissionDenied};

    use super::*;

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
        let mount = read_mount(Ok(mounts.as_bytes()), Some(groups), Ok(group_map));
        find_gap(Ok(APP), APP, || mount).is_none()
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

        for (first_owner, user) in [(0, APP), (APP + 1, APP), (0, 0)] {
            assert_eq!(find_gap(Ok(first_owner), user, ask), None);
        }
    }

    #[test]
    fn a_first_process_of_the_app_leaves_it_to_the_mount() {
        for (mount, gap) in [
            (Mount::Open, None),
            (Mount::Refusing, None),
            (Mount::Hiding, Some(ListEvidence::Unavailable)),
            (Mount::Absent, Some(ListEvidence::Inconsistent)),
            (Mount::Untold, Some(ListEvidence::Inconsistent)),
        ] {
            assert_eq!(find_gap(Ok(APP), APP, || mount), gap, "{mount:?}");
        }
    }

    #[test]
    fn an_entry_that_cannot_be_read_needs_a_mount_that_accounts_for_it() {
        let mounts = [
            Mount::Open,
            Mount::Refusing,
            Mount::Hiding,
            Mount::Absent,
            Mount::Untold,
        ];
        for (kind, accounting) in [
            (NotFound, &[Mount::Hiding, Mount::Absent][..]),
            (PermissionDenied, &[Mount::Refusing, Mount::Hiding]),
            (io::ErrorKind::Other, &[]),
        ] {
            for mount in mounts {
                let evidence = if accounting.contains(&mount) {
                    ListEvidence::Unavailable
                } else {
                    ListEvidence::Inconsistent
                };
                let error = io::Error::from(kind);

                let context = format!("{kind} {mount:?}");
                assert_eq!(explain_unread_entry(&error, mount), evidence, "{context}");
                let gap = find_gap(Err(&error), APP, || mount);
                assert_eq!(gap, Some(evidence), "{context}");
            }
        }
    }

    #[test]
    fn only_options_that_are_known_restrict_the_app() {
        let rows: [(&str, &[u32], Mount); 10] = [
            ("", &[APP], Mount::Open),
            (",hidepid=off", &[APP], Mount::Open),
            (",hidepid=noaccess", &[APP], Mount::Refusing),
            (",hidepid=1", &[APP], Mount::Refusing),
            (",hidepid=noaccess", &[0], Mount::Open),
            (",hidepid=invisible", &[APP], Mount::Hiding),
            (",hidepid=2", &[APP], Mount::Hiding),
            (",hidepid=invisible", &[0], Mount::Open),
            (",hidepid=ptraceable", &[0], Mount::Hiding),
            (",hidepid=everything", &[APP], Mount::Untold),
        ];
        for (options, groups, expected) in rows {
            let mounts = build_mounts(options);
            let mount = read_mount(Ok(mounts.as_bytes()), Some(groups), Ok(ALL_GROUPS));
            assert_eq!(mount, expected, "{options} for {groups:?}");
        }
    }

    #[test]
    fn an_exemption_that_cannot_be_told_leaves_the_restriction_open() {
        let groups: &[u32] = &[APP];
        let refused = io::Error::from(PermissionDenied);
        let missing = io::Error::from(NotFound);
        for (options, expected) in [
            ("", Mount::Open),
            (",hidepid=noaccess", Mount::Open),
            (",hidepid=invisible", Mount::Untold),
            (",hidepid=2", Mount::Untold),
            (",hidepid=ptraceable", Mount::Hiding),
        ] {
            for (groups, group_map) in [
                (None, Ok(ALL_GROUPS)),
                (None, Err(&missing)),
                (Some(groups), Err(&refused)),
                (None, Err(&refused)),
            ] {
                let mounts = build_mounts(options);
                let mount = read_mount(Ok(mounts.as_bytes()), groups, group_map);
                assert_eq!(mount, expected, "{options} {groups:?} {group_map:?}");
            }
        }
    }

    #[test]
    fn a_system_without_a_group_map_keeps_the_numbers_of_all_groups() {
        let missing = io::Error::from(NotFound);
        let rows: [(&str, &[u32], Mount); 5] = [
            (",hidepid=invisible", &[APP], Mount::Hiding),
            (",hidepid=invisible", &[0], Mount::Open),
            (",gid=1500,hidepid=invisible", &[APP], Mount::Open),
            (",hidepid=noaccess", &[APP], Mount::Refusing),
            (",hidepid=noaccess", &[0], Mount::Open),
        ];
        for (options, groups, expected) in rows {
            let mounts = build_mounts(options);
            let mount = read_mount(Ok(mounts.as_bytes()), Some(groups), Err(&missing));
            assert_eq!(mount, expected, "{options} for {groups:?}");
        }
    }

    #[test]
    fn mounts_that_cannot_be_read_are_not_a_restriction() {
        let read = |kind: io::ErrorKind| {
            let error = io::Error::from(kind);
            read_mount(Err(&error), Some(&[APP]), Ok(ALL_GROUPS))
        };

        assert_eq!(read(NotFound), Mount::Absent);
        assert_eq!(read(PermissionDenied), Mount::Untold);
        assert_eq!(read(io::ErrorKind::Other), Mount::Untold);
        let empty = read_mount(Ok(b""), Some(&[APP]), Ok(ALL_GROUPS));
        assert_eq!(empty, Mount::Untold);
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
        for group_map in ["         0     100000      65536\n", "0 0 65536\n", ""] {
            for (options, expected) in [
                ("", Mount::Open),
                (",hidepid=invisible", Mount::Hiding),
                (",hidepid=noaccess", Mount::Refusing),
                (",hidepid=ptraceable", Mount::Hiding),
            ] {
                let mounts = build_mounts(options);
                let mount = read_mount(Ok(mounts.as_bytes()), Some(&[0]), Ok(group_map));
                assert_eq!(mount, expected, "{options} with {group_map}");
            }
        }
    }
}
