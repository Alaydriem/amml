use amml_launcher_core::FreeSpace;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

// Free space that a test sets, and may change later. Clones share the value.
#[derive(Clone)]
pub struct FixedSpace {
    bytes: Arc<AtomicU64>,
}

impl FixedSpace {
    pub fn new(bytes: u64) -> FixedSpace {
        FixedSpace { bytes: Arc::new(AtomicU64::new(bytes)) }
    }

    pub fn set(&self, bytes: u64) {
        self.bytes.store(bytes, Ordering::SeqCst);
    }
}

impl FreeSpace for FixedSpace {
    fn free_bytes(&self, _path: &Path) -> Option<u64> {
        Some(self.bytes.load(Ordering::SeqCst))
    }
}
