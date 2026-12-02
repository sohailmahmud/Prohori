//! Read-only adapters for official tool CLIs.
//!
//! The product brief allows invoking a tool's official CLI for inspection only
//! "through a narrowly scoped, documented adapter with timeouts, argument
//! validation, and no shell interpolation". Each adapter here:
//! - runs one fixed, read-only command (no user-supplied arguments, no shell);
//! - resolves the executable to an absolute path from `PATH` itself;
//! - passes only an allowlisted environment;
//! - caps output size and kills the process after a timeout.
//!
//! Prohori never changes Docker storage, and never touches Docker's internal
//! directories directly.

pub mod docker;
mod run;
