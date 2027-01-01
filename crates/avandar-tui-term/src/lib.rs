//! Borrowing the terminal for an app, and giving it back.
//!
//! [`TerminalGuard`](guard::TerminalGuard) takes raw mode, the alternate screen
//! and every other mode an app wants in one call, and undoes them in reverse
//! after a clean exit, an error or a panic.
//! [`install_panic_hook`](panic::install_panic_hook) gives the terminal back
//! before a panic's message prints, and leaves it alone when the panic was on
//! another thread. [`screen`] chooses where the app draws, and [`environment`]
//! says what the environment knows about the terminal.
//!
//! Each part is something an app calls. None of them owns the event loop, draws
//! or starts a thread. crossterm is the only supported backend.

#![cfg_attr(docsrs, feature(doc_cfg))]

/// Compiles the README's examples.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;

mod char_boundary;
pub mod clipboard;
pub mod colors;
pub mod environment;
pub mod error;
pub mod guard;
pub mod input;
pub mod keyboard;
pub mod panic;
pub mod screen;
