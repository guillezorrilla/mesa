//! What tells that a file changed without reading it.

use std::fs::Metadata;
use std::os::unix::fs::MetadataExt;

/// Changes when the file is written, by its size and the time of its last write.
pub(super) fn stamp(file: &Metadata) -> String {
    format!("{}-{}.{}", file.len(), file.mtime(), file.mtime_nsec())
}
