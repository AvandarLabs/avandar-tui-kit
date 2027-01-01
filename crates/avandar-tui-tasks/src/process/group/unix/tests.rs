//! What the lister makes of a Linux that keeps something from the app.

use std::{collections::BTreeMap, io};

use rustix::io::Errno;

use super::{
    super::{
        Left, ListEvidence,
        mount::tests::{ALL_GROUPS, build_mounts},
        table::{self, tests::build_stat},
    },
    fake_proc::FakeProc,
    list_processes,
};

const CHILD: i32 = 4242;
const UNAVAILABLE: Left = Left::Unclear(ListEvidence::Unavailable);
const UNREAD: Left = Left::Unclear(ListEvidence::Unread);
const INCONSISTENT: Left = Left::Unclear(ListEvidence::Inconsistent);

/// Options of a mount that lists everybody, and of one that hides others.
const REFUSING: &str = ",hidepid=noaccess";
const HIDING: &str = ",hidepid=invisible";

/// An app whose user also owns the first process, with `/proc` mounted with
/// these options and showing these processes.
fn create_proc(mount_options: &str, stats: &[String]) -> FakeProc {
    let mut files = BTreeMap::from([
        ("/proc/self/mounts".into(), Ok(build_mounts(mount_options))),
        ("/proc/self/gid_map".into(), Ok(ALL_GROUPS.to_owned())),
    ]);
    for stat in stats {
        let (id, _) = stat.split_once(' ').unwrap();
        files.insert(format!("/proc/{id}/stat").into(), Ok(stat.clone()));
    }
    FakeProc {
        user: 1500,
        groups: Ok(Vec::new()),
        files,
    }
}

/// The entry of the first process.
fn create_first() -> String {
    build_stat(1, "init", 'S', 1, 1)
}

/// The entry of the child, which has ended.
fn create_child() -> String {
    build_stat(CHILD, "fixture", 'Z', CHILD, 1)
}

/// The entry of something the child started, which lives on in its group.
fn create_survivor() -> String {
    build_stat(4243, "fixture", 'S', CHILD, 1)
}

/// How a read fails while too many files are open.
fn create_passing_kind() -> io::ErrorKind {
    io::Error::from(Errno::MFILE).kind()
}

/// Who the lister says is left of the child's group.
fn find_left(proc: FakeProc) -> Left {
    table::who_is_left(&proc.answer(list_processes), CHILD)
}

#[test]
fn lister_rejects_hidden_users_with_same_owner_init() {
    // The survivor belongs to another user.
    let everybody = [create_first(), create_child(), create_survivor()];
    let listed = create_proc("", &everybody).answer(list_processes);
    let entries = everybody
        .iter()
        .map(|stat| table::read_entry_from_stat(stat));
    let entries: Option<Vec<_>> = entries.collect();
    assert_eq!(listed.entries, entries.unwrap());
    assert_eq!(listed.gap, None);

    for options in [",hidepid=2", ",hidepid=invisible", ",hidepid=ptraceable"] {
        let visible = [create_first(), create_child()];
        let listed = create_proc(options, &visible).answer(list_processes);
        assert_eq!(listed.gap, Some(ListEvidence::Unavailable), "{options}");
        assert_eq!(table::who_is_left(&listed, CHILD), UNAVAILABLE, "{options}");
    }
}

#[test]
fn a_hidden_first_process_is_a_lack_of_access_only_when_the_mount_hides_it() {
    for (options, expected) in [
        (HIDING, UNAVAILABLE),
        (",hidepid=2", UNAVAILABLE),
        (",hidepid=ptraceable", UNAVAILABLE),
        (REFUSING, INCONSISTENT),
        ("", INCONSISTENT),
    ] {
        let proc = create_proc(options, &[create_child()]);
        assert_eq!(find_left(proc), expected, "{options}");
    }
}

#[test]
fn mounts_that_cannot_be_read_are_not_a_restriction() {
    for visible in [vec![create_child()], vec![create_first(), create_child()]] {
        let proc = create_proc(HIDING, &visible);
        let proc = proc.with_failure("/proc/self/mounts", io::ErrorKind::PermissionDenied);
        assert_eq!(find_left(proc), INCONSISTENT, "{visible:?}");
    }
}

/// The same system twice: it does not tell the app's groups, and not how they
/// are numbered.
fn hide_exemption(create: impl Fn() -> FakeProc) -> [FakeProc; 2] {
    let without_groups = FakeProc {
        groups: Err(Errno::INVAL),
        ..create()
    };
    let map = "/proc/self/gid_map";
    let without_map = create().with_failure(map, io::ErrorKind::PermissionDenied);
    [without_groups, without_map]
}

#[test]
fn an_app_that_may_be_exempt_is_not_known_to_lack_access() {
    let visible = [create_first(), create_child()];
    for (options, expected) in [
        (HIDING, INCONSISTENT),
        (",hidepid=2", INCONSISTENT),
        // It exempts nobody.
        (",hidepid=ptraceable", UNAVAILABLE),
        // Everybody is listed, and every entry could be read.
        (REFUSING, Left::Nobody),
    ] {
        for proc in hide_exemption(|| create_proc(options, &visible)) {
            assert_eq!(find_left(proc), expected, "{options}");
        }
    }
    for proc in hide_exemption(|| create_proc(REFUSING, &visible)) {
        let proc = proc.with_failure("/proc/977/stat", io::ErrorKind::PermissionDenied);
        assert_eq!(find_left(proc), INCONSISTENT);
    }
}

#[test]
fn a_system_without_proc_or_that_refuses_to_list_it_gives_no_access() {
    let empty = FakeProc {
        user: 1500,
        groups: Ok(Vec::new()),
        files: BTreeMap::new(),
    };
    assert_eq!(find_left(empty), UNAVAILABLE);

    for (kind, expected) in [
        (io::ErrorKind::NotFound, UNAVAILABLE),
        (io::ErrorKind::PermissionDenied, UNAVAILABLE),
        (create_passing_kind(), UNREAD),
    ] {
        let proc = create_proc("", &[create_first(), create_child()]);
        let left = find_left(proc.with_failure("/proc", kind));
        assert_eq!(left, expected, "{kind}");
    }
}

#[test]
fn an_entry_that_cannot_be_read_needs_a_mount_that_refuses_it() {
    const EXEMPT: &str = ",gid=1500,hidepid=noaccess";

    for (options, kind, expected) in [
        (REFUSING, io::ErrorKind::PermissionDenied, UNAVAILABLE),
        (EXEMPT, io::ErrorKind::PermissionDenied, INCONSISTENT),
        ("", io::ErrorKind::PermissionDenied, INCONSISTENT),
        (REFUSING, create_passing_kind(), UNREAD),
        // It was collected while the list was read.
        (REFUSING, io::ErrorKind::NotFound, Left::Nobody),
    ] {
        let proc = create_proc(options, &[create_first(), create_child()]);
        let left = find_left(proc.with_failure("/proc/977/stat", kind));
        assert_eq!(left, expected, "{options} {kind}");
    }
}

#[test]
fn a_read_that_fails_this_time_is_no_doubt_and_no_lack_of_access() {
    let create = || create_proc(HIDING, &[create_first(), create_child()]);
    assert_eq!(find_left(create()), UNAVAILABLE);

    for file in [
        "/proc",
        "/proc/1/stat",
        "/proc/4242/stat",
        "/proc/977/stat",
        "/proc/self/mounts",
        "/proc/self/gid_map",
    ] {
        let proc = create().with_failure(file, create_passing_kind());
        assert_eq!(find_left(proc), UNREAD, "{file}");
    }

    let mut nothing_opens = create();
    for text in nothing_opens.files.values_mut() {
        *text = Err(create_passing_kind());
    }
    assert_eq!(find_left(nothing_opens), UNREAD);
}

#[test]
fn a_read_that_fails_this_time_hides_nothing_that_was_read() {
    let fail = |proc: FakeProc| proc.with_failure("/proc/977/stat", create_passing_kind());

    let with_survivor = [create_first(), create_child(), create_survivor()];
    assert_eq!(
        find_left(fail(create_proc("", &with_survivor))),
        Left::Somebody
    );
    let without_child = [create_first()];
    assert_eq!(
        find_left(fail(create_proc("", &without_child))),
        INCONSISTENT
    );
    let malformed = [create_first(), create_child(), "978 (fixture) S".to_owned()];
    assert_eq!(find_left(fail(create_proc("", &malformed))), INCONSISTENT);
}

#[test]
fn a_first_process_that_is_no_text_is_inconsistent() {
    let proc = create_proc(HIDING, &[create_first(), create_child()]);
    let proc = proc.with_failure("/proc/1/stat", io::ErrorKind::InvalidData);

    assert_eq!(find_left(proc), INCONSISTENT);
}

#[test]
fn a_group_map_that_was_not_read_this_time_matters_only_for_what_is_refused() {
    let create = || {
        let proc = create_proc(REFUSING, &[create_first(), create_child()]);
        proc.with_failure("/proc/self/gid_map", create_passing_kind())
    };
    assert_eq!(find_left(create()), Left::Nobody);

    let refused = create().with_failure("/proc/977/stat", io::ErrorKind::PermissionDenied);
    assert_eq!(find_left(refused), UNREAD);
}

#[test]
fn what_a_restricted_list_shows_still_counts() {
    let child_and_survivor = [create_child(), create_survivor()];
    assert_eq!(
        find_left(create_proc(HIDING, &child_and_survivor)),
        Left::Somebody
    );
    let proc = create_proc("", &[create_first(), create_child(), create_survivor()]);
    let proc = proc.with_failure("/proc/977/stat", io::ErrorKind::PermissionDenied);
    assert_eq!(find_left(proc), Left::Somebody);

    let without_child = create_proc(HIDING, &[create_first()]);
    assert_eq!(find_left(without_child), INCONSISTENT);
    let malformed = [create_first(), create_child(), "977 (fixture) S".to_owned()];
    assert_eq!(find_left(create_proc(HIDING, &malformed)), INCONSISTENT);
}

#[test]
fn without_a_group_map_the_exemption_is_known() {
    let visible = [create_first(), create_child()];
    for (options, expected) in [
        (HIDING, UNAVAILABLE),
        (",gid=1500,hidepid=invisible", Left::Nobody),
    ] {
        let proc = create_proc(options, &visible);
        let proc = proc.with_failure("/proc/self/gid_map", io::ErrorKind::NotFound);
        assert_eq!(find_left(proc), expected, "{options}");
    }
}

#[test]
fn an_exempt_app_sees_everybody() {
    let visible = [create_first(), create_child()];
    let proc = create_proc(",gid=1500,hidepid=invisible", &visible);

    assert_eq!(find_left(proc), Left::Nobody);
}

#[test]
fn the_effective_group_of_an_app_is_known_when_its_other_groups_are_not() {
    let visible = [create_first(), create_child()];
    for (options, groups, expected) in [
        (
            ",hidepid=invisible,gid=1500",
            Err(Errno::PERM),
            Left::Nobody,
        ),
        (",gid=1500,hidepid=2", Err(Errno::PERM), Left::Nobody),
        (",gid=1500,hidepid=2", Ok(Vec::new()), Left::Nobody),
        (",gid=1700,hidepid=2", Ok(Vec::new()), UNAVAILABLE),
        // One of the others may be the exempt one.
        (",gid=1700,hidepid=2", Err(Errno::PERM), INCONSISTENT),
        // It exempts nobody.
        (
            ",gid=1500,hidepid=ptraceable",
            Err(Errno::PERM),
            UNAVAILABLE,
        ),
        ("", Err(Errno::PERM), Left::Nobody),
    ] {
        let context = format!("{options} {groups:?}");
        let proc = FakeProc {
            groups,
            ..create_proc(options, &visible)
        };
        assert_eq!(find_left(proc), expected, "{context}");
    }
}
