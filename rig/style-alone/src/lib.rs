//! `src/style` of the widgets crate on its own, so the compiler refuses
//! whatever would keep it from moving out whole.

#![allow(
    dead_code,
    unused_imports,
    reason = "what only the crate's other families use is unused here"
)]

#[path = "../../../crates/avandar-tui-widgets/src/style/mod.rs"]
pub mod style;
