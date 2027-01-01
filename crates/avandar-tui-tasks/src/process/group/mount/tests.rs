//! How the options of a mount are read, and what they account for.

use io::ErrorKind::{InvalidData, NotFound, OutOfMemory, PermissionDenied};

use super::{super::table::tests::TOO_MANY_OPEN_FILES, *};

/// The app's user and its effective group.
const APP: u32 = 1500;
const MOUNTS: [Mount; 7] = [
    Mount::Open,
    Mount::Refusing,
    Mount::MaybeRefusing,
    Mount::Hiding,
    Mount::Absent,
    Mount::Unread,
    Mount::Untold,
];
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

/// Failures to read that the next attempt may not meet.
fn create_passing_failures() -> [io::Error; 2] {
    let too_many_open_files = io::Error::from_raw_os_error(TOO_MANY_OPEN_FILES);
    [too_many_open_files, OutOfMemory.into()]
}

/// Whether a list is evidence for an app whose user also owns process 1.
fn is_evidence(mounts: &str, groups: &[u32], group_map: &str) -> bool {
    let mount = read_mount(Ok(mounts.as_bytes()), APP, Some(groups), Ok(group_map));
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
        // A value that is not known here is no evidence either.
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
        (Mount::MaybeRefusing, None),
        (Mount::Unread, Some(ListEvidence::Unread)),
        (Mount::Hiding, Some(ListEvidence::Unavailable)),
        (Mount::Absent, Some(ListEvidence::Inconsistent)),
        (Mount::Untold, Some(ListEvidence::Inconsistent)),
    ] {
        assert_eq!(find_gap(Ok(APP), APP, || mount), gap, "{mount:?}");
    }
}

#[test]
fn an_entry_that_cannot_be_read_needs_a_mount_that_accounts_for_it() {
    // What accounts for it, and what was itself not read and might have.
    for (kind, accounting, unread) in [
        (
            NotFound,
            &[Mount::Hiding, Mount::Absent][..],
            &[Mount::Unread][..],
        ),
        (
            PermissionDenied,
            &[Mount::Refusing, Mount::Hiding],
            &[Mount::Unread, Mount::MaybeRefusing],
        ),
        // It was read, and is no text.
        (InvalidData, &[], &[]),
    ] {
        for mount in MOUNTS {
            let evidence = if accounting.contains(&mount) {
                ListEvidence::Unavailable
            } else if unread.contains(&mount) {
                ListEvidence::Unread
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
fn an_entry_that_was_not_read_this_time_says_nothing_under_any_mount() {
    for mount in MOUNTS {
        for error in create_passing_failures() {
            let evidence = explain_unread_entry(&error, mount);
            assert_eq!(evidence, ListEvidence::Unread, "{error} {mount:?}");
            let gap = find_gap(Err(&error), APP, || mount);
            assert_eq!(gap, Some(ListEvidence::Unread), "{error} {mount:?}");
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
        let mount = read_mount(Ok(mounts.as_bytes()), APP, Some(groups), Ok(ALL_GROUPS));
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
            let mount = read_mount(Ok(mounts.as_bytes()), APP, groups, group_map);
            assert_eq!(mount, expected, "{options} {groups:?} {group_map:?}");
        }
    }
}

#[test]
fn an_exempt_effective_group_needs_no_other_group_where_its_number_counts() {
    let missing = io::Error::from(NotFound);
    let refused = io::Error::from(PermissionDenied);
    let [passing, _] = create_passing_failures();
    for (group_map, expected) in [
        (Ok(ALL_GROUPS), Mount::Open),
        (Err(&missing), Mount::Open),
        // The number may stand for another group, or is not known to count.
        (Ok("0 100000 65536\n"), Mount::Untold),
        (Err(&refused), Mount::Untold),
        (Err(&passing), Mount::Untold),
    ] {
        let mounts = build_mounts(",gid=1500,hidepid=invisible");
        let mount = read_mount(Ok(mounts.as_bytes()), APP, None, group_map);
        assert_eq!(mount, expected, "{group_map:?}");
    }
}

#[test]
fn a_group_map_that_was_not_read_this_time_leaves_open_what_depends_on_it() {
    for (options, expected) in [
        ("", Mount::Open),
        (",hidepid=noaccess", Mount::MaybeRefusing),
        (",hidepid=1", Mount::MaybeRefusing),
        (",hidepid=invisible", Mount::Unread),
        (",hidepid=2", Mount::Unread),
        (",hidepid=ptraceable", Mount::Hiding),
        (",hidepid=everything", Mount::Untold),
    ] {
        let mounts = build_mounts(options);
        for error in create_passing_failures() {
            let mount = read_mount(Ok(mounts.as_bytes()), APP, Some(&[APP]), Err(&error));
            assert_eq!(mount, expected, "{options} {error}");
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
        let mount = read_mount(Ok(mounts.as_bytes()), APP, Some(groups), Err(&missing));
        assert_eq!(mount, expected, "{options} for {groups:?}");
    }
}

#[test]
fn mounts_that_cannot_be_read_are_not_a_restriction() {
    let read = |kind: io::ErrorKind| {
        let error = io::Error::from(kind);
        read_mount(Err(&error), APP, Some(&[APP]), Ok(ALL_GROUPS))
    };

    assert_eq!(read(NotFound), Mount::Absent);
    assert_eq!(read(PermissionDenied), Mount::Untold);
    for error in create_passing_failures() {
        let mount = read_mount(Err(&error), APP, Some(&[APP]), Ok(ALL_GROUPS));
        assert_eq!(mount, Mount::Unread, "{error}");
    }
    let empty = read_mount(Ok(b""), APP, Some(&[APP]), Ok(ALL_GROUPS));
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
            let mount = read_mount(Ok(mounts.as_bytes()), APP, Some(&[0]), Ok(group_map));
            assert_eq!(mount, expected, "{options} with {group_map}");
        }
    }
}
