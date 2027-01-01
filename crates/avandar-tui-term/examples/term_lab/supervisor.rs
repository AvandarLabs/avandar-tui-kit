//! Runs the laboratory as a child, and says what it left behind.

use std::fs::File;
use std::io;
use std::process::{Command, ExitCode, ExitStatus, Stdio};

use serde_json::json;

use super::LabResult;
use super::args::LabOptions;
use super::log::{self, Log};
use super::stub_tools::give_stub_tools;
use super::terminal_state::{record_line_settings, record_terminal_state};

/// Runs the same command without `--supervise` in this terminal, then logs what
/// is still on and the next line of input. Exits as the child did.
pub fn supervise(options: &LabOptions) -> LabResult<ExitCode> {
    let log = log::open(&options.log_path, "supervisor", true)?;
    record_line_settings(log, "before")?;
    let status = run_child(options, log)?;
    log.record(json!({"kind": "child_exit", "exit_code": status.code()}))?;
    record_line_settings(log, "after")?;
    record_terminal_state(log, "after")?;
    log.record(json!({"kind": "supervised"}))?;

    // With every mode off, the terminal adds nothing to what is typed here.
    let mut line = String::new();
    io::stdin().read_line(&mut line)?;
    log.record(json!({"kind": "line_after_exit", "text": line.trim_end_matches(['\r', '\n'])}))?;
    let exit_code = status.code().and_then(|code| u8::try_from(code).ok());
    Ok(exit_code.map_or(ExitCode::FAILURE, ExitCode::from))
}

fn run_child(options: &LabOptions, log: &Log) -> io::Result<ExitStatus> {
    let mut command = Command::new(std::env::current_exe()?);
    // The message of a panic has to stay on the screen.
    command
        .args(&options.child_arguments)
        .env("RUST_BACKTRACE", "0")
        .envs(options.environment.iter().cloned());
    if options.should_stub_tools {
        give_stub_tools(&mut command, log, &options.log_path)?;
    }
    if !options.should_redirect_stdout {
        return command.status();
    }
    let result_path = log.path_with(".stdout");
    let status = command
        .stdout(Stdio::from(File::create(&result_path)?))
        .status()?;
    let text = std::fs::read_to_string(&result_path)?;
    log.record(json!({"kind": "redirected_stdout", "text": text}))?;
    Ok(status)
}
