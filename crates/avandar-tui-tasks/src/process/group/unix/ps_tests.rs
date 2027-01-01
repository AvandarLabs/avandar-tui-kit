//! What the lister makes of a `ps` that does not do its work.

use super::{
    super::{Left, ListEvidence, table},
    list_with,
};

const UNAVAILABLE: Left = Left::Unclear(ListEvidence::Unavailable);
const UNREAD: Left = Left::Unclear(ListEvidence::Unread);
const INCONSISTENT: Left = Left::Unclear(ListEvidence::Inconsistent);

#[test]
fn only_a_ps_that_may_not_start_or_does_not_exist_is_a_lack_of_access() {
    for (ps, expected) in [
        // The system refuses to start a file that is no program.
        ("/etc/hosts", UNAVAILABLE),
        ("/var/empty/ps", UNAVAILABLE),
        // Starts, and fails before it writes a list.
        ("/usr/bin/false", UNREAD),
        // Starts, and writes its arguments in place of a list.
        ("/bin/echo", INCONSISTENT),
    ] {
        assert_eq!(table::who_is_left(&list_with(ps), 4242), expected, "{ps}");
    }
}

#[test]
fn the_real_ps_shows_everybody() {
    let listing = list_with("/bin/ps");

    assert_eq!(listing.gap, None);
    assert!(!listing.entries.is_empty());
}
