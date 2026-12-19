use super::FreeSpace;
use amml_gdk::DiskSpace;
use std::path::Path;

// `FreeSpace` from the Windows disk.
pub struct DiskFreeSpace {
    disk: DiskSpace,
}

impl Default for DiskFreeSpace {
    fn default() -> Self {
        Self::new()
    }
}

impl DiskFreeSpace {
    pub fn new() -> DiskFreeSpace {
        DiskFreeSpace { disk: DiskSpace::new() }
    }
}

impl FreeSpace for DiskFreeSpace {
    fn free_bytes(&self, path: &Path) -> Option<u64> {
        self.disk.free_bytes(path).ok()
    }
}
