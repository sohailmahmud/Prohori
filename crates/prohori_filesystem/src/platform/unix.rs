use std::fs::Metadata;
use std::os::unix::fs::MetadataExt;

use crate::FileId;

/// `st_blocks` is always reported in 512-byte units on Linux and macOS.
pub const ALLOCATED_SIZE_SUPPORTED: bool = true;

pub fn allocated_size(md: &Metadata) -> Option<u64> {
    Some(md.blocks().saturating_mul(512))
}

pub fn device_id(md: &Metadata) -> Option<u64> {
    Some(md.dev())
}

pub fn file_id(md: &Metadata) -> Option<FileId> {
    Some(FileId {
        device: md.dev(),
        inode: md.ino(),
    })
}

pub fn link_count(md: &Metadata) -> Option<u64> {
    Some(md.nlink())
}

pub fn is_reparse_point(_md: &Metadata) -> bool {
    false
}
