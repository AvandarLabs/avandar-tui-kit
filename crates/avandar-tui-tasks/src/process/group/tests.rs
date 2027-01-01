//! What the system says about real children and grandchildren.
//!
//! Everything the crate claims about an ended run rests on these answers. A
//! wait here is a loop that asks again until the system says so, and gives up
//! after `LONG`.

use std::{
    io::{Read, Write},
    process::{ExitStatus, Stdio},
    thread,
    time::Instant,
};

use super::*;
#[cfg(unix)]
use crate::process::common::can_start_as_another_user;
use crate::process::common::{Family, LONG, Listener, create_fixture_command};

/// Asks until there is an answer.
fn wait_for<T>(what: &str, mut ask: impl FnMut() -> Option<T>) -> T {
    let started = Instant::now();
    loop {
        if let Some(answer) = ask() {
            return answer;
        }
        assert!(started.elapsed() < LONG, "gave up on {what}");
        thread::yield_now();
    }
}

fn wait_for_end(group: &mut dyn Group) -> ExitStatus {
    wait_for("the end of the child", || match group.look() {
        Look::Alive => None,
        Look::Ended(status) => Some(status),
        Look::Unknown(error) => panic!("no clear answer about the child: {error}"),
        Look::Lost => panic!("something else collected the child"),
    })
}

/// Asks who is left until the answer is conclusive. Right after a signal it may
/// not be, because what was signaled can still be ending.
fn find_left(group: &mut dyn Group) -> Left {
    wait_for("a conclusive answer", || match group.who_is_left() {
        Left::Unclear(_) => None,
        left => Some(left),
    })
}

/// Ends the group until nobody is left, as the keeper does, and collects.
fn end_and_collect(group: &mut dyn Group) -> ExitStatus {
    wait_for_end(group);
    let mut num_looks = 0;
    wait_for("the end of the group", || {
        if num_looks == 0 {
            group.end();
        }
        num_looks = match group.who_is_left() {
            Left::Nobody => num_looks + 1,
            Left::Somebody | Left::Unclear(_) => 0,
        };
        (num_looks == group.num_looks_needed()).then_some(())
    });
    group.collect().unwrap()
}

/// Starts a child with a grandchild of this kind.
fn start_family(kind: &str) -> (Started, Family) {
    let listener = Listener::new();
    let mut command = create_fixture_command(&["parent", &listener.address(), kind]);
    command.stdin(Stdio::null()).stdout(Stdio::piped());
    let started = start(command).unwrap();
    let family = Family::accept(&listener);
    (started, family)
}

#[test]
fn a_child_has_the_streams_it_was_given() {
    let mut command = create_fixture_command(&["echo"]);
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut started = start(command).unwrap();
    assert_ne!(started.id, 0);

    started.stdin.take().unwrap().write_all(b"text").unwrap();

    for stream in [started.stdout.take(), started.stderr.take()] {
        let mut text = String::new();
        stream.unwrap().read_to_string(&mut text).unwrap();
        assert_eq!(text, "text");
    }
    assert!(end_and_collect(&mut *started.group).success());
}

#[test]
fn the_status_is_the_same_before_and_after_the_collection() {
    let mut started = start(create_fixture_command(&["exit", "7"])).unwrap();

    let status = wait_for_end(&mut *started.group);

    assert_eq!(status.code(), Some(7));
    assert_eq!(end_and_collect(&mut *started.group), status);
}

#[test]
fn the_childs_own_end_is_seen_while_a_grandchild_holds_its_stream() {
    let (mut started, mut family) = start_family("loud");
    let group = &mut *started.group;

    family.child.end_normally();
    let status = wait_for_end(group);

    assert!(status.success());
    assert_eq!(find_left(group), Left::Somebody);
    family.grandchild.write_line();

    group.end();
    family.wait_until_gone();
    assert!(end_and_collect(group).success());
    let mut output = String::new();
    started.stdout.unwrap().read_to_string(&mut output).unwrap();
    let lines: Vec<_> = output.lines().collect();
    assert_eq!(lines, ["child", "grandchild was told to write"]);
}

#[test]
fn ending_the_group_ends_the_child_and_the_grandchild() {
    let (mut started, mut family) = start_family("quiet");
    assert!(family.child.is_alive() && family.grandchild.is_alive());

    started.group.end();

    family.wait_until_gone();
    assert!(!end_and_collect(&mut *started.group).success());
}

#[cfg(unix)]
#[test]
fn a_signal_counts_once_after_a_look_that_found_the_child() {
    let (mut parent, mut family) = start_family("quiet");
    let mut command = create_fixture_command(&["echo"]);
    command.stdin(Stdio::piped());
    let mut loner = start(command).unwrap();
    for started in [&mut parent, &mut loner] {
        let group = &mut *started.group;
        assert!(matches!(group.look(), Look::Alive));
        assert_eq!(group.end(), SignalOutcome::Sent);
        assert_eq!(group.has_reached_somebody(), cfg!(target_os = "macos"));
    }
    family.wait_until_gone();

    // Only the ended child is left. Nobody can say that of the one with a
    // grandchild yet: a connection closes before its process has ended, and
    // until then macOS takes a signal.
    let group = &mut *loner.group;
    wait_for_end(group);
    let expected = if cfg!(target_os = "macos") {
        SignalOutcome::MacPermissionDenied
    } else {
        SignalOutcome::Sent
    };
    assert_eq!(group.end(), expected);
    assert!(!group.has_reached_somebody());
    assert_eq!(group.end(), SignalOutcome::Ineligible);
    // A later look makes the next signal count, and not that one.
    wait_for_end(group);
    assert_eq!(group.end(), expected);
    end_and_collect(group);
    end_and_collect(&mut *parent.group);
}

#[cfg(windows)]
#[test]
fn the_end_of_a_job_counts_for_nothing_that_a_signal_does() {
    let mut started = start(create_fixture_command(&["exit", "7"])).unwrap();
    let group = &mut *started.group;

    wait_for_end(group);

    assert_eq!(group.end(), SignalOutcome::Ineligible);
    end_and_collect(group);
}

#[cfg(unix)]
#[test]
fn a_child_that_something_else_collected_is_lost() {
    use rustix::process::{Pid, WaitOptions, waitpid};

    let (mut started, mut family) = start_family("quiet");
    family.child.end_normally();
    wait_for_end(&mut *started.group);

    let child = Pid::from_raw(started.id.try_into().unwrap());
    assert!(waitpid(child, WaitOptions::empty()).unwrap().is_some());

    assert!(matches!(started.group.look(), Look::Lost));
    assert_eq!(started.group.collect(), None);
    assert!(family.grandchild.is_alive());
}

#[cfg(unix)]
#[test]
fn a_survivor_of_another_user_is_not_an_empty_group() {
    if !can_start_as_another_user() {
        return;
    }
    let (mut started, mut family) = start_family("other-user");
    family.child.end_normally();
    wait_for_end(&mut *started.group);

    started.group.end();

    assert_eq!(find_left(&mut *started.group), Left::Somebody);
    assert!(family.grandchild.is_alive());
    family.grandchild.end_normally();
    assert!(end_and_collect(&mut *started.group).success());
}

/// The variable that turns the next test into an app.
#[cfg(windows)]
const APP_ADDRESS: &str = "AVANDAR_TUI_TASKS_TEST_APP";

/// Does nothing, unless the test after it started this program again.
#[cfg(windows)]
#[test]
fn run_as_the_app() {
    let Ok(address) = std::env::var(APP_ADDRESS) else {
        return;
    };
    let _started = start(create_fixture_command(&["parent", &address, "quiet"])).unwrap();
    loop {
        thread::park();
    }
}

#[cfg(windows)]
#[test]
fn a_killed_app_takes_its_job_with_it() {
    let listener = Listener::new();
    let mut app = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "process::group::tests::run_as_the_app"])
        .env(APP_ADDRESS, listener.address())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let mut family = Family::accept(&listener);
    assert!(family.child.is_alive() && family.grandchild.is_alive());

    app.kill().unwrap();
    app.wait().unwrap();

    family.wait_until_gone();
}
