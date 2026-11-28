//! Windows adapter.
//!
//! Status: compiles by design but is **not yet verified on Windows**.
//! Volume serial / file index and allocated size need handle-based APIs
//! (`GetFileInformationByHandle`, `GetCompressedFileSizeW`) and are reported as
//! unknown until that adapter is implemented and tested.

use std::fs::Metadata;
use std::os::windows::fs::MetadataExt;

use crate::FileId;

const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;

pub const ALLOCATED_SIZE_SUPPORTED: bool = false;

pub fn allocated_size(_md: &Metadata) -> Option<u64> {
    None
}

pub fn device_id(_md: &Metadata) -> Option<u64> {
    None
}

pub fn file_id(_md: &Metadata) -> Option<FileId> {
    None
}

pub fn link_count(_md: &Metadata) -> Option<u64> {
    None
}

pub fn is_reparse_point(md: &Metadata) -> bool {
    md.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}
