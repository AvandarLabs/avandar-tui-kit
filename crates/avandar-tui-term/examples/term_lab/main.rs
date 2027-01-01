//! Laboratory for borrowing the terminal and giving it back.
//!
//! It draws a frame that fills the screen, writes what happens to a log of JSON
//! lines, and can fail or panic at every point where the guard has to clean up.
//! With `--supervise` it runs itself as a child in the same terminal, and then
//! asks the terminal what was left on.

mod app_step;
mod args;
mod canvas;
mod copying;
mod hook;
mod interface;
mod log;
mod record;
mod session;
mod steps;
mod stub_tools;
mod supervisor;
mod terminal_state;
mod writers;

use std::error::Error;
use std::io::{self, Write};
use std::process::ExitCode;

use args::Invocation;

/// What can fail on any thread of the laboratory.
type LabResult<T> = Result<T, Box<dyn Error + Send + Sync>>;

fn main() -> ExitCode {
    match run() {
        Ok(exit_code) => exit_code,
        Err(error) => {
            log::record_if_open(&record::create_error_record(error.as_ref()));
            eprintln!("❌ term_lab: {}", record::error_to_sentence(error.as_ref()));
            ExitCode::FAILURE
        }
    }
}

fn run() -> LabResult<ExitCode> {
    if let Some(name) = stub_tools::find_own_tool_name() {
        stub_tools::run_as_tool(&name)?;
        return Ok(ExitCode::SUCCESS);
    }
    match args::parse_args(std::env::args().skip(1))? {
        Invocation::Help => print!("{}", args::HELP),
        Invocation::PrintLine(line) => println!("{line}"),
        Invocation::Supervise(options) => return supervisor::supervise(&options),
        Invocation::Run(options) => {
            session::run_session(&options)?;
            // The terminal is the shell's again, so this is the app's result.
            println!("{}", interface::RESULT_LINE);
        }
    }
    io::stdout().flush()?;
    Ok(ExitCode::SUCCESS)
}
