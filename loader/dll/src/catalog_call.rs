use std::ffi::c_void;

/// What `CatalogCalls` keeps of one libHttpClient call: the game's response body writer and, for a catalog call or a
/// Servers tab layout call to Microsoft, the answer held back until the call completes.
pub struct CatalogCall {
    pub writer: usize,
    pub context: usize,
    pub catalog: bool,
    pub layout: bool,
    // The URL path of a layout call, without its query, for the log.
    pub path: String,
    pub body: Vec<u8>,
    pub flushed: bool,
}

impl CatalogCall {
    pub fn new() -> Self {
        Self {
            writer: 0,
            context: 0,
            catalog: false,
            layout: false,
            path: String::new(),
            body: Vec::new(),
            flushed: false,
        }
    }

    /// Whether the answer of the call is held back from the game's writer.
    pub fn held(&self) -> bool {
        self.catalog || self.layout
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
