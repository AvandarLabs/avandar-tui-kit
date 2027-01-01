//! A child that leads a process group of its own.

#[cfg(all(test, not(target_os = "macos")))]
mod fake_proc;

use std::{
    io, mem,
    os::unix::process::{CommandExt, ExitStatusExt},
    process::{Child, Command, ExitStatus},
    sync::{Mutex, PoisonError},
};

use rustix::{
    io::Errno,
    process::{Pid, Signal, WaitId, WaitIdOptions, WaitIdStatus, kill_process_group, waitid},
};

use super::{
    Group, Left, Look, SignalOutcome, Started, signal,
    table::{self, Listing},
};

// What the lister asks Linux with. A test can answer in its place.
#[cfg(all(test, not(target_os = "macos")))]
use fake_proc::{fs, getegid, geteuid, getgroups};
#[cfg(not(any(test, target_os = "macos")))]
use rustix::process::{getegid, geteuid, getgroups};
#[cfg(not(any(test, target_os = "macos")))]
use std::{fs, os::unix::fs::MetadataExt};

#[cfg(not(target_os = "macos"))]
use super::mount;
#[cfg(not(target_os = "macos"))]
use std::cell::LazyCell;

/// Starts `command` as the leader of a new process group.
pub fn start(mut command: Command) -> io::Result<Started> {
    let mut child = spawn_alone(command.process_group(0))?;
    let (stdin, stdout, stderr) = (child.stdin.take(), child.stdout.take(), child.stderr.take());
    let id = child.id();
    let group = UnixGroup {
        leader: Pid::from_child(&child),
        child,
        is_found: false,
        has_reached_somebody: false,
    };
    Ok(Started::new(Box::new(group), id, stdin, stdout, stderr))
}

/// Starts one child at a time.
///
/// On macOS a pipe exists for a moment before it is marked as not to be
/// inherited. A second child started in that moment would keep the first one's
/// stream open for as long as it lives.
fn spawn_alone(command: &mut Command) -> io::Result<Child> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    command.spawn()
}

struct UnixGroup {
    child: Child,
    /// The child's id, which is its group's id too.
    leader: Pid,
    /// Whether the last look found the child, and no signal followed it yet.
    is_found: bool,
    /// Whether the last signal reached a living process. Only macOS says.
    has_reached_somebody: bool,
}

impl Group for UnixGroup {
    fn look(&mut self) -> Look {
        let options = WaitIdOptions::EXITED | WaitIdOptions::NOWAIT | WaitIdOptions::NOHANG;
        let look = match waitid(WaitId::Pid(self.leader), options) {
            Ok(None) => Look::Alive,
            Ok(Some(status)) => to_exit_status(&status).map_or_else(
                || Look::Unknown(io::Error::other("the child changed, and did not end")),
                Look::Ended,
            ),
            Err(Errno::CHILD) => Look::Lost,
            Err(error) => Look::Unknown(error.into()),
        };
        self.is_found = matches!(look, Look::Alive | Look::Ended(_));
        look
    }

    fn end(&mut self) -> SignalOutcome {
        // To the system, group 1 is every process there is.
        if self.leader.is_init() {
            return SignalOutcome::Ineligible;
        }
        let result = kill_process_group(self.leader, Signal::KILL);
        self.has_reached_somebody = result.is_ok();
        signal::classify_signal(
            result.map_err(Errno::raw_os_error),
            Errno::PERM.raw_os_error(),
            cfg!(target_os = "macos"),
            mem::take(&mut self.is_found),
        )
    }

    fn has_reached_somebody(&self) -> bool {
        cfg!(target_os = "macos") && self.has_reached_somebody
    }

    fn who_is_left(&mut self) -> Left {
        let leader = self.leader.as_raw_nonzero().get();
        let left = table::who_is_left(&list_processes(), leader);
        table::discount_early_list(left, cfg!(target_os = "macos"), self.has_reached_somebody)
    }

    /// The list is not read in one instant. A process can start another one
    /// behind the reader's back and end.
    fn num_looks_needed(&self) -> u32 {
        2
    }

    fn collect(&mut self) -> Option<ExitStatus> {
        self.child.try_wait().ok().flatten()
    }
}

/// The status as the standard library keeps it: the exit code in the second
/// byte, the signal and the mark for a memory dump in the first.
fn to_exit_status(status: &WaitIdStatus) -> Option<ExitStatus> {
    let code = status.exit_status().map(|code| (code & 0xff) << 8);
    let signal = status
        .terminating_signal()
        .map(|signal| signal | if status.dumped() { 0x80 } else { 0 });
    code.or(signal).map(ExitStatus::from_raw)
}

/// What `ps` shows of the processes of every user.
///
/// The list counts however long `ps` took, which is seconds on a busy machine.
/// Only members of a group start new ones, so a group that was empty once stays
/// empty. The app does not wait for this, only the keeper does.
#[cfg(target_os = "macos")]
fn list_processes() -> Listing {
    list_with("/bin/ps")
}

/// What the program `ps` shows.
#[cfg(target_os = "macos")]
fn list_with(ps: &str) -> Listing {
    use std::process::Stdio;

    use super::ListEvidence;

    let ps = spawn_alone(
        Command::new(ps)
            .args(["-A", "-o", "pid=,pgid=,stat="])
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null()),
    );
    let ps = match ps {
        Ok(ps) => ps,
        Err(error) => return Listing::without_entries(table::explain_missing_list(&error)),
    };
    // It ran, so what goes wrong from here on is no lack of access.
    let Ok(output) = ps.wait_with_output() else {
        return Listing::without_entries(ListEvidence::Unread);
    };
    let mut listing = Listing::default();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        listing.add(table::read_entry_from_ps(line));
    }
    // What it wrote is judged above, and its failure says only that there may be
    // more.
    if !output.status.success() {
        listing.add_gap(ListEvidence::Unread);
    }
    listing
}

/// What `/proc` shows of the processes of every user.
#[cfg(not(target_os = "macos"))]
fn list_processes() -> Listing {
    let directories = match fs::read_dir("/proc") {
        Ok(directories) => directories,
        Err(error) => return Listing::without_entries(table::explain_missing_list(&error)),
    };
    // The first process belongs to root on a normal system. When its entry is
    // hidden, those of other users are too, and a survivor could be one of
    // them. In a container it may be the app's own user's. Reading it shows
    // nothing about the rest then, and the way `/proc` is mounted decides.
    let first = fs::read_to_string("/proc/1/stat").and_then(|_| fs::metadata("/proc/1"));
    let first_owner = first.as_ref().map(fs::Metadata::uid);
    let mount = LazyCell::new(read_mount);
    let mut listing = Listing {
        gap: mount::find_gap(first_owner, geteuid().as_raw(), || *mount),
        ..Listing::default()
    };
    for directory in directories {
        let directory = match directory {
            Ok(directory) => directory,
            Err(error) => {
                listing.add_gap(table::explain_cut_list(&error));
                break;
            }
        };
        // Every other name in there is a word.
        let name = directory.file_name();
        let Some(process) = name.to_str().and_then(|name| name.parse().ok()) else {
            continue;
        };
        match fs::read(directory.path().join("stat")) {
            Ok(stat) => listing.add(table::read_entry_from_stat(&String::from_utf8_lossy(&stat))),
            Err(error) if table::is_already_collected(&error, Errno::SRCH.raw_os_error()) => {}
            Err(error) => {
                listing.add_unread(process, mount::explain_unread_entry(&error, *mount));
            }
        }
    }
    listing
}

/// How `/proc` is mounted for the app.
#[cfg(not(target_os = "macos"))]
fn read_mount() -> mount::Mount {
    use rustix::process::Gid;

    let mounts = fs::read("/proc/self/mounts");
    let group_map = fs::read_to_string("/proc/self/gid_map");
    let groups = getgroups().ok();
    let groups = groups.map(|groups| groups.into_iter().map(Gid::as_raw).collect::<Vec<_>>());
    mount::read_mount(
        mounts.as_deref(),
        getegid().as_raw(),
        groups.as_deref(),
        group_map.as_deref(),
    )
}

#[cfg(all(test, target_os = "macos"))]
mod ps_tests;
#[cfg(all(test, not(target_os = "macos")))]
mod tests;
