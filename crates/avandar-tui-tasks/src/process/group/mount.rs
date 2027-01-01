//! What the way `/proc` is mounted shows of other users' processes.

use std::io;

use super::{ListEvidence, table::may_pass};

/// What `/proc` shows the app of the processes of other users.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mount {
    /// All of them, as far as is known.
    Open,
    /// That they are there. Reading the entry of one fails.
    Refusing,
    /// That they are there. Whether reading the entry of one fails depends on
    /// something that was not read this time.
    MaybeRefusing,
    /// Nothing. They are not even listed.
    Hiding,
    /// `/proc` is not mounted.
    Absent,
    /// The system did not say, or said something that is not known here.
    Untold,
    /// What the system says was not read this time.
    Unread,
}

/// Whether the app is in the one group that a mount hides nothing from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Exemption {
    Exempt,
    Restricted,
    /// The system did not say.
    Untold,
    /// What the system says was not read this time.
    Unread,
}

/// Reads `/proc/self/mounts`, where the last entry for a place counts. The app
/// is in `effective_group` and in `groups`, which are `None` when they could not
/// be read. `group_map` is `/proc/self/gid_map`.
pub fn read_mount(
    mounts: Result<&[u8], &io::Error>,
    effective_group: u32,
    groups: Option<&[u32]>,
    group_map: Result<&str, &io::Error>,
) -> Mount {
    let mounts = match mounts {
        // Not every mount point has a name in UTF-8.
        Ok(mounts) => String::from_utf8_lossy(mounts),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Mount::Absent,
        Err(error) if may_pass(error) => return Mount::Unread,
        Err(_) => return Mount::Untold,
    };
    let mut lines = mounts.lines().rev();
    let Some((_, mount)) = lines.find_map(|line| line.split_once(" /proc ")) else {
        return Mount::Untold;
    };
    let find_exemption = || {
        let exempt = find_option(mount, "gid=").unwrap_or("0");
        find_exemption(exempt, effective_group, groups, group_map)
    };
    // Linux before 5.8 writes the numbers.
    match find_option(mount, "hidepid=") {
        None | Some("0" | "off") => Mount::Open,
        Some("1" | "noaccess") => match find_exemption() {
            Exemption::Restricted => Mount::Refusing,
            Exemption::Unread => Mount::MaybeRefusing,
            // Everybody is listed. To an app that may be exempt the mount does
            // not account for an entry that cannot be read.
            Exemption::Exempt | Exemption::Untold => Mount::Open,
        },
        Some("2" | "invisible") => match find_exemption() {
            Exemption::Exempt => Mount::Open,
            Exemption::Restricted => Mount::Hiding,
            Exemption::Untold => Mount::Untold,
            Exemption::Unread => Mount::Unread,
        },
        // It exempts no group.
        Some("ptraceable") => Mount::Hiding,
        Some(_) => Mount::Untold,
    }
}

/// The value of the option `name` among those of the mount.
fn find_option<'a>(mount: &'a str, name: &str) -> Option<&'a str> {
    let mut options = mount.split([' ', ',']);
    options.find_map(|option| option.strip_prefix(name))
}

/// Whether `effective_group` or one of `groups` is `exempt`, the group that a
/// mount hides nothing from.
///
/// The mount names the group by its number outside of every user namespace. In
/// one that renumbers groups the app's own numbers say nothing, and that never
/// changes. What the mount hides is then refused as evidence for good, which is
/// a restriction, and an abandoned run must not wait for it to end. So where
/// the app's groups were read, the answer is no there. Where they were not, it
/// is not told.
fn find_exemption(
    exempt: &str,
    effective_group: u32,
    groups: Option<&[u32]>,
    group_map: Result<&str, &io::Error>,
) -> Exemption {
    let is_renumbered = match group_map {
        Ok(group_map) => !group_map.split_whitespace().eq(["0", "0", "4294967295"]),
        // A kernel without user namespaces has no map, and renumbers nothing.
        Err(error) if error.kind() == io::ErrorKind::NotFound => false,
        Err(error) if groups.is_some() && may_pass(error) => return Exemption::Unread,
        Err(_) => return Exemption::Untold,
    };
    let other_groups = groups.unwrap_or_default();
    let mut known_groups = other_groups.iter().chain([&effective_group]);
    if !is_renumbered && known_groups.any(|group| group.to_string() == exempt) {
        Exemption::Exempt
    } else if groups.is_some() {
        Exemption::Restricted
    } else {
        // Without the other groups it is not said that the app is outside the
        // exempt one, even where no number could match.
        Exemption::Untold
    }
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
            Mount::Open | Mount::Refusing | Mount::MaybeRefusing => None,
            Mount::Hiding => Some(ListEvidence::Unavailable),
            Mount::Absent | Mount::Untold => Some(ListEvidence::Inconsistent),
            Mount::Unread => Some(ListEvidence::Unread),
        },
        Err(error) => Some(explain_unread_entry(error, mount())),
    }
}

/// Why the entry of a process that exists could not be read. That it is refused
/// or hidden does not alone show that the app lacks access: the mount has to
/// account for it.
pub fn explain_unread_entry(error: &io::Error, mount: Mount) -> ListEvidence {
    use io::ErrorKind::{NotFound, PermissionDenied};

    if may_pass(error) {
        return ListEvidence::Unread;
    }
    match (error.kind(), mount) {
        (NotFound, Mount::Hiding | Mount::Absent)
        | (PermissionDenied, Mount::Refusing | Mount::Hiding) => ListEvidence::Unavailable,
        // The mount might account for it, and was not read either.
        (NotFound, Mount::Unread) | (PermissionDenied, Mount::MaybeRefusing | Mount::Unread) => {
            ListEvidence::Unread
        }
        _ => ListEvidence::Inconsistent,
    }
}

#[cfg(test)]
pub mod tests;
