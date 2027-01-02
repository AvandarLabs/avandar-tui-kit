//! The laboratory's command line.

mod input;

use std::path::PathBuf;

use avandar_tui_term::guard::TerminalStep;
use avandar_tui_term::screen::ScreenChoice;

use super::steps::{list_step_names, parse_step};
pub use input::InputOptions;

/// The `--help` text.
pub const HELP: &str = "\
Borrow the terminal, fail in a chosen way, and log what happened.

Usage: term_lab [--log <path>] [options]

Options:
  -h, --help                  Show this help and exit
  --log <path>                JSON lines output (default: term_lab.jsonl)
  --profile full|inline       Steps to take. full adds focus, keyboard flags and
                              the mouse to a full screen (default: full)
  --screen stdout|stderr|tty  Where to draw (default: stdout)
  --without <step>            Leave a step out. Repeatable
  --app-step[=fail|=fail-leave]
                              Set up the mouse as the app's own step. Its enter
                              fails with =fail, its first leave with =fail-leave
  --fail-after <step>         The guard's writer fails once after that step
  --ui-thread same|other|other-claimed
                              The thread the interface runs on: the one with the
                              guard, another, or another that claims the terminal
  --log-output                Log every byte that is written to the terminal
  --supervise                 Run the same command as a child, then log what it
                              left on and one line of input
  --redirect-stdout           With --supervise, send the child's standard output
                              to a file and log what is in it
  --environment <name>=<value>
                              With --supervise, set a variable for the child.
                              Repeatable
  --stub-tools                With --supervise, give the child clipboard tools
                              that only log what they get. Not on Windows, whose
                              own tool is always found first

Input options:
  --ask-background            Ask for the background color before the first frame
  --background-wait <ms>      How long to wait for the answer (default: 200)
  --paste-gap <ms>            Join keys that arrive together into a paste, which
                              may pause this long (default: only on Windows, 10)
  --drain-after <number>      How many keys have to be typed before d goes on
                              (default: 0)
  --clipboard-preference local-tool|tmux-route
                              What c tries first inside tmux (default: local-tool)
  --clipboard-text lines|accent|letter|blank
                              What c copies (default: lines)

Steps: raw-mode, alternate-screen, hidden-cursor, paste, focus, keyboard-flags,
mouse, app

Keys:
  q   Restore and exit             e   Return an error through main
  !   Panic on this thread         t   Panic on another thread in a frame
  s   Run a child program          p   Turn whole pastes on or off
  F2  Write a fence to the log     b   Ask for the background again
  c   Copy a text                  C   Copy one that is too long for OSC 52
  d   Discard what was typed ahead. Ctrl+Q in it quits

Examples:
  term_lab --log term.jsonl
  term_lab --supervise --app-step=fail-leave --log-output
  term_lab --supervise --environment SSH_TTY=lab --ask-background
";

/// Which settings the guard starts from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    Full,
    Inline,
}

/// How the app's own step behaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppStep {
    Works,
    EnterFails,
    FirstLeaveFails,
}

/// The thread that runs the interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterfaceThread {
    Same,
    Other,
    OtherClaimed,
}

/// One run of the laboratory.
#[derive(Debug, Clone)]
pub struct LabOptions {
    pub log_path: PathBuf,
    pub profile: Profile,
    pub screen: ScreenChoice,
    pub left_out_steps: Vec<TerminalStep>,
    pub app_step: Option<AppStep>,
    pub failing_after: Option<TerminalStep>,
    pub interface_thread: InterfaceThread,
    pub should_log_output: bool,
    pub should_redirect_stdout: bool,
    /// Variables for the child of a supervisor.
    pub environment: Vec<(String, String)>,
    pub should_stub_tools: bool,
    pub input: InputOptions,
    /// What a supervisor passes on to its child.
    pub child_arguments: Vec<String>,
}

impl Default for LabOptions {
    fn default() -> Self {
        Self {
            log_path: "term_lab.jsonl".into(),
            profile: Profile::Full,
            screen: ScreenChoice::Stdout,
            left_out_steps: Vec::new(),
            app_step: None,
            failing_after: None,
            interface_thread: InterfaceThread::Same,
            should_log_output: false,
            should_redirect_stdout: false,
            environment: Vec::new(),
            should_stub_tools: false,
            input: InputOptions::default(),
            child_arguments: Vec::new(),
        }
    }
}

/// What a command line asks for.
#[derive(Debug)]
pub enum Invocation {
    Help,
    /// Print one line and exit, as the program the lab starts with `s`.
    PrintLine(String),
    Supervise(LabOptions),
    Run(LabOptions),
}

/// Reads a command line.
///
/// # Errors
///
/// A sentence for a flag or a value that does not exist.
pub fn parse_args(arguments: impl Iterator<Item = String>) -> Result<Invocation, String> {
    let mut arguments = arguments;
    let mut options = LabOptions::default();
    let mut is_supervised = false;
    while let Some(flag) = arguments.next() {
        let mut read_value = || {
            arguments
                .next()
                .ok_or_else(|| format!("{flag} needs a value"))
        };
        match flag.as_str() {
            "-h" | "--help" => return Ok(Invocation::Help),
            "--print-line" => return Ok(Invocation::PrintLine(read_value()?)),
            "--supervise" => is_supervised = true,
            "--redirect-stdout" => options.should_redirect_stdout = true,
            "--environment" => options.environment.push(read_variable(&read_value()?)?),
            "--stub-tools" if cfg!(windows) => return Err(format!("{flag} is not for Windows")),
            "--stub-tools" => options.should_stub_tools = true,
            _ => {
                let value = takes_value(&flag).then(&mut read_value).transpose()?;
                apply_flag(&mut options, &flag, value.as_deref().unwrap_or_default())?;
                options.child_arguments.push(flag);
                options.child_arguments.extend(value);
            }
        }
    }
    Ok(if is_supervised {
        Invocation::Supervise(options)
    } else {
        Invocation::Run(options)
    })
}

fn takes_value(flag: &str) -> bool {
    let flags = [
        "--log",
        "--profile",
        "--screen",
        "--without",
        "--fail-after",
        "--ui-thread",
    ];
    flags.contains(&flag) || InputOptions::takes_value(flag)
}

fn apply_flag(options: &mut LabOptions, flag: &str, value: &str) -> Result<(), String> {
    match flag {
        "--log" => options.log_path = value.into(),
        "--log-output" => options.should_log_output = true,
        "--app-step" => options.app_step = Some(AppStep::Works),
        "--app-step=fail" => options.app_step = Some(AppStep::EnterFails),
        "--app-step=fail-leave" => options.app_step = Some(AppStep::FirstLeaveFails),
        "--without" => options.left_out_steps.push(read_step(value)?),
        "--fail-after" => options.failing_after = Some(read_step(value)?),
        "--profile" => {
            options.profile = match value {
                "full" => Profile::Full,
                "inline" => Profile::Inline,
                _ => return Err(format!("unknown profile '{value}'")),
            }
        }
        "--screen" => {
            options.screen = match value {
                "stdout" => ScreenChoice::Stdout,
                "stderr" => ScreenChoice::Stderr,
                "tty" => ScreenChoice::ControllingTerminal,
                _ => return Err(format!("unknown screen '{value}'")),
            }
        }
        "--ui-thread" => {
            options.interface_thread = match value {
                "same" => InterfaceThread::Same,
                "other" => InterfaceThread::Other,
                "other-claimed" => InterfaceThread::OtherClaimed,
                _ => return Err(format!("unknown thread '{value}'")),
            }
        }
        _ if options.input.apply_flag(flag, value)? => {}
        _ => return Err(format!("unknown argument '{flag}', see --help")),
    }
    Ok(())
}

fn read_variable(assignment: &str) -> Result<(String, String), String> {
    assignment
        .split_once('=')
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .ok_or_else(|| format!("'{assignment}' is not <name>=<value>"))
}

fn read_step(name: &str) -> Result<TerminalStep, String> {
    parse_step(name).ok_or_else(|| {
        format!(
            "unknown step '{name}', expected one of {}",
            list_step_names()
        )
    })
}
