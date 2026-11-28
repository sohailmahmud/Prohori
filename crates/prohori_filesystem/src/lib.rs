//! Read-only filesystem primitives for Prohori.
//!
//! Everything here inspects metadata only. No function in this crate opens a
//! file for writing, renames, moves or deletes anything.

mod meta;
mod platform;
mod root;

pub use meta::{EntryMeta, FileId, entry_meta, issue_kind_for};
pub use platform::ALLOCATED_SIZE_SUPPORTED;
pub use root::{ScanRoot, validate_scan_root};
