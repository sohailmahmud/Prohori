use std::fs::Metadata;

use crate::FileId;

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
pub fn is_reparse_point(_md: &Metadata) -> bool {
    false
}
