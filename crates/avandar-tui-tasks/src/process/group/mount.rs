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
pub mod tests;
