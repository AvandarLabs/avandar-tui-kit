//! The child the tests start, and the connections that show who is alive.
//!
//! The child and its grandchild each hold a connection of their own to the
//! test. When a process is gone its connection closes, so no test needs a
//! process id or a clock to know.

#![allow(dead_code, reason = "each test program uses a part of this")]

use std::{
    env,
    io::{ErrorKind, Read, Write},
    net::{TcpListener, TcpStream},
    process::Command,
    sync::mpsc,
    thread,
    time::Duration,
};

/// Running into this only ever means that a test has failed. A machine that is
/// busy enough takes minutes to start a process.
pub const LONG: Duration = Duration::from_secs(600);

/// The program in `examples/process_fixture.rs`, with these arguments.
///
/// Cargo puts it into `examples` in the directory of the profile. How far below
/// that directory a test program is depends on the version of cargo, so this
/// looks upward from the test program.
pub fn create_fixture_command(arguments: &[&str]) -> Command {
    let name = format!("process_fixture{}", env::consts::EXE_SUFFIX);
    let test = env::current_exe().unwrap();
    let Some(program) = test
        .ancestors()
        .map(|directory| directory.join("examples").join(&name))
        .find(|program| program.is_file())
    else {
        panic!(
            "build the fixture first: cargo build -p avandar-tui-tasks --features process --example process_fixture"
        );
    };
    let mut command = Command::new(program);
    command.args(arguments);
    command
}

/// Where the processes of one test connect to.
pub struct Listener(TcpListener);

impl Listener {
    /// Listens on a free local port.
    pub fn new() -> Self {
        Self(TcpListener::bind("127.0.0.1:0").unwrap())
    }

    /// What a fixture process connects to.
    pub fn address(&self) -> String {
        self.0.local_addr().unwrap().to_string()
    }

    /// The next process to connect.
    pub fn accept(&self) -> Connection {
        let (send, receive) = mpsc::channel();
        let listener = self.0.try_clone().unwrap();
        thread::spawn(move || send.send(listener.accept()));
        let (stream, _) = receive
            .recv_timeout(LONG)
            .expect("no process connected")
            .unwrap();
        stream.set_read_timeout(Some(LONG)).unwrap();
        let mut connection = Connection {
            name: String::new(),
            stream,
        };
        while let Some(byte) = connection.read().filter(|byte| *byte != b'\n') {
            connection.name.push(byte.into());
        }
        connection
    }
}

/// A process that holds. Dropping this ends it.
pub struct Connection {
    name: String,
    stream: TcpStream,
}

impl Connection {
    /// Whether the process still answers.
    pub fn is_alive(&mut self) -> bool {
        self.ask(b'?')
    }

    /// Tells the process to write a line. Returns once it has.
    pub fn write_line(&mut self) {
        assert!(self.ask(b'w'), "{} is gone", self.name);
    }

    /// Tells the process to end normally.
    pub fn end_normally(&mut self) {
        self.stream.write_all(b"q").unwrap();
    }

    /// Returns when the process is gone, however it ended.
    pub fn wait_until_closed(&mut self) {
        while self.read().is_some() {}
    }

    fn ask(&mut self, order: u8) -> bool {
        self.stream.write_all(&[order]).is_ok() && self.read() == Some(order)
    }

    /// The next byte, or `None` at the end of the connection.
    fn read(&mut self) -> Option<u8> {
        let mut byte = [0];
        match self.stream.read(&mut byte) {
            Ok(0) => None,
            Ok(_) => Some(byte[0]),
            Err(error)
                if matches!(
                    error.kind(),
                    ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted
                ) =>
            {
                None
            }
            Err(error) => panic!("{} neither answered nor ended: {error}", self.name),
        }
    }
}

/// A child and the grandchild it started.
pub struct Family {
    pub child: Connection,
    pub grandchild: Connection,
}

impl Family {
    /// Waits for both to connect, in either order.
    pub fn accept(listener: &Listener) -> Self {
        let (first, second) = (listener.accept(), listener.accept());
        let (child, grandchild) = if first.name == "child" {
            (first, second)
        } else {
            (second, first)
        };
        assert_eq!(
            (child.name.as_str(), grandchild.name.as_str()),
            ("child", "grandchild")
        );
        Self { child, grandchild }
    }

    /// Returns when both are gone.
    pub fn wait_until_gone(&mut self) {
        self.child.wait_until_closed();
        self.grandchild.wait_until_closed();
    }
}

/// Whether a test may start a process of another user.
///
/// Only in CI, and only where the user can become root without a password. The
/// hosted macOS machines allow it. The Linux container does not, and there the
/// same tests run by hand in a container that does.
#[cfg(unix)]
pub fn can_start_as_another_user() -> bool {
    if env::var_os("CI").is_none() {
        return false;
    }
    let is_allowed = Command::new("sudo")
        .args(["-n", "true"])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    assert!(
        is_allowed || !cfg!(target_os = "macos"),
        "the macOS machines in CI allow this"
    );
    is_allowed
}
