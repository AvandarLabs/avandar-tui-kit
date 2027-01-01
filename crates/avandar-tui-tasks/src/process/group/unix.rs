//! A child that leads a process group of its own.

use std::{
    io,
    os::unix::process::{CommandExt, ExitStatusExt},
    process::{Child, Command, ExitStatus},
    sync::{Mutex, PoisonError},
};

use rustix::{
    io::Errno,
    process::{Pid, Signal, WaitId, WaitIdOptions, WaitIdStatus, kill_process_group, waitid},
};

use super::{Group, Left, Look, Started, table};

/// Starts `command` as the leader of a new process group.
pub fn start(mut command: Command) -> io::Result<Started> {
    let mut child = spawn_alone(command.process_group(0))?;
    let (stdin, stdout, stderr) = (child.stdin.take(), child.stdout.take(), child.stderr.take());
    let id = child.id();
    let group = UnixGroup {
        leader: Pid::from_child(&child),
        child,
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
    /// Whether the last signal reached a living process. Only macOS says.
    has_reached_somebody: bool,
}

impl Group for UnixGroup {
    fn look(&mut self) -> Look {
        let options = WaitIdOptions::EXITED | WaitIdOptions::NOWAIT | WaitIdOptions::NOHANG;
        match waitid(WaitId::Pid(self.leader), options) {
            Ok(None) => Look::Alive,
            Ok(Some(status)) => to_exit_status(&status).map_or_else(
                || Look::Unknown(io::Error::other("the child changed, and did not end")),
                Look::Ended,
            ),
            Err(Errno::CHILD) => Look::Lost,
            Err(error) => Look::Unknown(error.into()),
        }
    }

    fn end(&mut self) {
        // To the system, group 1 is every process there is.
        if self.leader.is_init() {
            return;
        }
        self.has_reached_somebody = kill_process_group(self.leader, Signal::KILL).is_ok();
    }

    fn who_is_left(&mut self) -> Left {
        let left = list_processes().map_or(Left::Unclear, |entries| {
            table::who_is_left(&entries, self.leader.as_raw_nonzero().get())
        });
        // macOS reports success only for a signal that reached a living
        // process, so the list was read before that one was gone.
        if cfg!(target_os = "macos") && left == Left::Nobody && self.has_reached_somebody {
            return Left::Unclear;
        }
        left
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

/// Every process of every user, or `None` when the system would not say.
///
/// The list counts however long `ps` took, which is seconds on a busy machine.
/// Only members of a group start new ones, so a group that was empty once stays
/// empty. The app does not wait for this, only the keeper does.
#[cfg(target_os = "macos")]
fn list_processes() -> Option<Vec<table::Entry>> {
    use std::process::Stdio;

    let ps = spawn_alone(
        Command::new("/bin/ps")
            .args(["-A", "-o", "pid=,pgid=,stat="])
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null()),
    )
    .ok()?;
    let output = ps.wait_with_output().ok()?;
    if !output.status.success() {
        return None;
    }
    table::read_ps(std::str::from_utf8(&output.stdout).ok()?)
}

/// Every process of every user, or `None` when the system would not say.
#[cfg(not(target_os = "macos"))]
fn list_processes() -> Option<Vec<table::Entry>> {
    use std::fs;

    // This assumes that the first process belongs to another user, root on a
    // normal system. When its entry is hidden, those of other users are too,
    // and a survivor could be one of them. In a container run as one other
    // user the first process may be that user's own, and reading it shows
    // nothing about the rest.
    fs::read_to_string("/proc/1/stat").ok()?;
    let mut entries = Vec::new();
    for directory in fs::read_dir("/proc").ok()? {
        let directory = directory.ok()?;
        let name = directory.file_name();
        if !name.as_encoded_bytes().iter().all(u8::is_ascii_digit) {
            continue;
        }
        match fs::read(directory.path().join("stat")) {
            Ok(stat) => entries.push(table::read_stat(&String::from_utf8_lossy(&stat))?),
            // It was collected while the list was being read.
            Err(error)
                if error.kind() == io::ErrorKind::NotFound
                    || error.raw_os_error() == Some(Errno::SRCH.raw_os_error()) => {}
            Err(_) => return None,
        }
    }
    Some(entries)
}
