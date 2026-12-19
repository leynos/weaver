//! Unit tests for the command-tree projection.
//!
//! The test files live under `command_ir/tests/` alongside the production
//! module. They are declared from the crate root instead of from
//! `command_ir/mod.rs`, so including that production module by `#[path]` in an
//! integration target does not pull the unit tests into that target twice.

pub(crate) use crate::command_ir::*;

#[path = "command_ir/tests/mod.rs"]
mod tests;
