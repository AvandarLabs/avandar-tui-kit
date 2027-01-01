//! The laboratory in the place of the system's clipboard tools, so that a run
//! with them touches no clipboard. The `clipboard-tools` runs on Windows have no
//! stand-ins and do write the real one.
//!
//! A supervisor puts copies of this program into a directory under the names of
//! the tools, and starts its child with nothing else on `PATH`. A copy knows by
//! its own name what it is, and logs the text it was given.

use std::env;
use std::ffi::OsStr;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::json;

use super::log::{self, Log};

const TOOL_NAMES: [&str; 4] = ["pbcopy", "wl-copy", "xclip", "xsel"];
const LOG_VARIABLE: &str = "TERM_LAB_STUB_TOOL_LOG";

/// The tool this process was started as, if any.
pub fn find_own_tool_name() -> Option<String> {
    let program = env::args_os().next()?;
    let name = Path::new(&program).file_stem().and_then(OsStr::to_str)?;
    TOOL_NAMES.contains(&name).then(|| name.to_owned())
}

/// Reads the whole input, as a tool does, and logs it.
pub fn run_as_tool(name: &str) -> io::Result<()> {
    let path = env::var_os(LOG_VARIABLE).ok_or_else(|| io::Error::other("no log for this tool"))?;
    let mut text = String::new();
    io::stdin().read_to_string(&mut text)?;
    let arguments: Vec<String> = env::args().skip(1).collect();
    log::open(Path::new(&path), "tool", false)?.record(json!({
        "kind": "stub_tool", "name": name, "arguments": arguments, "text": text,
    }))
}

/// Puts the stubs into a new directory beside the log, and makes them the only
/// programs `command` finds.
pub fn give_stub_tools(command: &mut Command, log: &Log, log_path: &Path) -> io::Result<()> {
    let directory: PathBuf = log.path_with(".tools");
    fs::create_dir_all(&directory)?;
    let program = env::current_exe()?;
    for name in TOOL_NAMES {
        fs::copy(&program, directory.join(name))?;
    }
    command
        .env("PATH", &directory)
        .env(LOG_VARIABLE, std::path::absolute(log_path)?);
    Ok(())
}
