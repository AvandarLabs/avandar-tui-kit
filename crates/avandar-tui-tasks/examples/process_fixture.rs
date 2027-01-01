//! The child that the tests of child processes start, on every platform.
//!
//! Its first argument picks what it does:
//!
//! | Arguments | It |
//! | --- | --- |
//! | `write TEXT TEXT` | Writes the first text to its output and the second to its error output |
//! | `fill COUNT` | Writes that many bytes to both streams at the same time |
//! | `echo` | Copies its input to both streams |
//! | `exit CODE` | Ends at once, without reading its input |
//! | `hold ADDRESS NAME` | Connects, says its name, and then does what it is told |
//! | `parent ADDRESS KIND` | Starts itself as a grandchild that holds, writes "child" to its output, then holds as "child" |
//!
//! One that holds answers every byte with the same byte, which shows that it is
//! alive. A `q` ends it normally and so does the end of the connection. A `w`
//! makes it write a line first.

use std::{
    env,
    error::Error,
    io::{self, Read, Write},
    net::TcpStream,
    process::{Command, Stdio, exit},
    thread,
};

type Outcome = Result<(), Box<dyn Error + Send + Sync>>;

fn main() -> Outcome {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match arguments[..] {
        ["write", output, error_output] => write(output, error_output),
        ["fill", count] => fill(count.parse()?),
        ["echo"] => echo(),
        ["exit", code] => exit(code.parse()?),
        ["hold", address, name] => hold(address, name),
        ["parent", address, kind] => {
            start_grandchild(address, kind)?;
            println!("child");
            hold(address, "child")
        }
        _ => Err("unknown arguments".into()),
    }
}

fn write(output: &str, error_output: &str) -> Outcome {
    print!("{output}");
    eprint!("{error_output}");
    Ok(io::stdout().flush()?)
}

/// Writes both streams at the same time, so a reader that takes one after the
/// other would hang.
fn fill(count: usize) -> Outcome {
    let writer = thread::spawn(move || io::stderr().write_all(&vec![b'e'; count]));
    io::stdout().write_all(&vec![b'o'; count])?;
    io::stdout().flush()?;
    writer.join().map_err(|_| "the writer died")??;
    Ok(())
}

fn echo() -> Outcome {
    let mut input = Vec::new();
    io::stdin().read_to_end(&mut input)?;
    io::stdout().write_all(&input)?;
    io::stderr().write_all(&input)?;
    Ok(io::stdout().flush()?)
}

/// Stays until it is told to go, or until it is killed.
fn hold(address: &str, name: &str) -> Outcome {
    let mut connection = TcpStream::connect(address)?;
    writeln!(connection, "{name}")?;
    let mut order = [0];
    while connection.read(&mut order)? == 1 && order != *b"q" {
        if order == *b"w" {
            println!("{name} was told to write");
        }
        connection.write_all(&order)?;
    }
    Ok(())
}

/// Starts this program again. It outlives this one unless something ends it.
///
/// | Kind | The grandchild |
/// | --- | --- |
/// | `quiet` | Has no streams of its own. On Windows it still inherits the handles of its parent's output streams, so they stay open |
/// | `loud` | Shares its parent's streams |
/// | `apart` | Shares them too, and makes a process group of its own (Unix) |
/// | `other-user` | Has no streams and belongs to another user (Unix) |
fn start_grandchild(address: &str, kind: &str) -> Outcome {
    let program = env::current_exe()?;
    let mut command = if kind == "other-user" {
        let mut command = Command::new("sudo");
        command.arg("-n").arg(program);
        command
    } else {
        Command::new(program)
    };
    command.args(["hold", address, "grandchild"]);
    if matches!(kind, "quiet" | "other-user") {
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
    }
    #[cfg(unix)]
    if kind == "apart" {
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
    }
    command.spawn()?;
    Ok(())
}
