//! What the way `/proc` is mounted shows of other users' processes.

/// Whether a list from `/proc` that shows the first process shows those of
/// every user. `first_owner` is the user of that process, and `user` the app's.
///
/// An entry of another user that can be read proves it. The app's own proves
/// nothing, so then the mount has to. Root is taken to see everybody.
pub fn has_every_user(first_owner: u32, user: u32, hides_nobody: impl FnOnce() -> bool) -> bool {
    first_owner != user || user == 0 || hides_nobody()
}

/// Whether `/proc` shows a member of `groups` that other users' processes
/// exist. `mounts` is `/proc/self/mounts`, where the last entry for a place
/// counts, and `group_map` is `/proc/self/gid_map`. Whatever cannot be told
/// from them counts as hidden.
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
