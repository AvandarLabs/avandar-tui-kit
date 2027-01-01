//! What the lister makes of a Linux that hides the processes of other users.

use std::collections::BTreeMap;

use super::{
    super::{
        mount::tests::{ALL_GROUPS, build_mounts},
        table::{self, tests::build_stat},
    },
    fake_proc::FakeProc,
    list_processes,
};

/// An app whose user also owns the first process, with `/proc` mounted with
/// these options and showing these processes.
fn create_proc(mount_options: &str, stats: &[&str]) -> FakeProc {
    let mut files = BTreeMap::from([
        ("/proc/self/mounts".into(), build_mounts(mount_options)),
        ("/proc/self/gid_map".into(), ALL_GROUPS.to_owned()),
    ]);
    for stat in stats {
        let (id, _) = stat.split_once(' ').unwrap();
        files.insert(format!("/proc/{id}/stat").into(), (*stat).to_owned());
    }
    FakeProc { user: 1500, files }
}

#[test]
fn lister_rejects_hidden_users_with_same_owner_init() {
    let first = build_stat(1, "init", 'S', 1, 1);
    let child = build_stat(4242, "fixture", 'Z', 4242, 1);
    // It belongs to another user, and is all that is left of the child's group.
    let survivor = build_stat(4243, "fixture", 'S', 4242, 1);

    let everybody = [first.as_str(), &child, &survivor];
    let entries = everybody.map(|stat| table::read_entry_from_stat(stat).unwrap());
    let listed = create_proc("", &everybody).answer(list_processes);
    assert_eq!(listed.as_deref(), Some(&entries[..]));

    for options in [",hidepid=2", ",hidepid=invisible", ",hidepid=ptraceable"] {
        let listed = create_proc(options, &[&first, &child]).answer(list_processes);
        assert_eq!(listed, None, "{options}");
    }
}
