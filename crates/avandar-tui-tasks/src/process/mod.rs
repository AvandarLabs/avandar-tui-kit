//! A child that belongs to the app: its output is read as it comes, it is
//! ended when it runs too long, and whatever it started is ended with it.

#[cfg(test)]
#[allow(
    dead_code,
    reason = "only tests use it so far, and Windows never loses a child"
)]
mod group;

#[cfg(test)]
#[path = "../../tests/common/mod.rs"]
mod common;
