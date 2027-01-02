# avandar-tui-term

Borrowing the terminal for an app built with crossterm, and giving it back
after a clean exit, an error or a panic.

crossterm already has a command for every mode, and `ratatui::init` sets up a
simple full-screen app in one call. Use those if they are enough. This crate is
for the parts around them: a setup that can fail halfway, an app that starts
other programs, background threads that may panic, and drawing somewhere other
than standard output.

There are no default features. The only dependency is crossterm 0.29, plus its own
`crossterm_winapi` on Windows and `rustix` on Linux. Rust 1.88 is required. The `mouse` feature adds a step that turns on mouse reporting
through `ratatui-mouse`. macOS, Linux and Windows are supported.

## One guard

```rust,no_run
use avandar_tui_term::guard::{TerminalGuard, TerminalSettings, TerminalStep};
use avandar_tui_term::panic::install_panic_hook;
use avandar_tui_term::screen::{ScreenChoice, TerminalOutput};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    install_panic_hook();
    let settings = TerminalSettings::full_screen().with_step(TerminalStep::Focus);
    let mut guard = TerminalGuard::enter(ScreenChoice::Stderr, &settings)?;
    let screen = TerminalOutput::open(ScreenChoice::Stderr)?;
    // Draw on `screen`, for example through ratatui's CrosstermBackend, and
    // read events with crossterm.
    drop(screen);
    guard.restore()?;
    println!("the app's result");
    Ok(())
}
```

- Steps are taken in a fixed order and undone in its exact reverse. When one
  fails, those before it are undone, and the error says which.
- `restore` tries every step, returns what could not be undone, and can be
  called again. Dropping the guard does the same.
- `restore` and `resume` go around a program the app starts in the same
  terminal.
- An app adds a mode this crate does not have with `with_app_step`.

## Input on Linux

crossterm 0.29 can leave input unread on Linux when more than 1,024 bytes are
waiting. `input::InputReader` works around it. Code that calls crossterm's
`poll` and `read` itself still has the limit, so read through `InputReader`.

A read can still outlast the wait it was given when only part of a character or
escape sequence has arrived: it returns once the rest does.

## Panics

The hook gives the terminal back before the panic's message prints, so the
message is on the normal screen. It does that only for the thread that has the
terminal. A panic on another thread leaves the screen as it is, and
`take_background_panics` returns what happened:

```rust
use avandar_tui_term::panic::{install_panic_hook, take_background_panics};

install_panic_hook();
for background_panic in take_background_panics() {
    // The frame has foreign text in it now: repaint, and tell the user.
    eprintln!("{background_panic}");
}
```

What is not covered, and why each rule is there, is in the
[guide](https://github.com/AvandarLabs/avandar-tui-kit/blob/main/docs/term.md).

## License

MIT.
