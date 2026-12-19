use std::path::Path;

// The free bytes on the drive that holds a folder (or its nearest existing parent); `None` when it cannot be read.
pub trait FreeSpace: Send + Sync {
    fn free_bytes(&self, path: &Path) -> Option<u64>;
}
