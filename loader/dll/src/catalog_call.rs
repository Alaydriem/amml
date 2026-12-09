use std::ffi::c_void;

/// What `CatalogCalls` keeps of one libHttpClient call: the game's response body writer and, for a catalog call, the
/// answer held back until the call completes.
pub struct CatalogCall {
    pub writer: usize,
    pub context: usize,
    pub catalog: bool,
    pub body: Vec<u8>,
    pub flushed: bool,
}

impl CatalogCall {
    pub fn new() -> Self {
        Self { writer: 0, context: 0, catalog: false, body: Vec::new(), flushed: false }
    }

    pub fn context_ptr(&self) -> *mut c_void {
        std::ptr::with_exposed_provenance_mut(self.context)
    }
}

impl Default for CatalogCall {
    fn default() -> Self {
        Self::new()
    }
}
