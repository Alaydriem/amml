use std::ffi::{CString, c_char};
use std::path::PathBuf;
use std::process::Command;

use amml::Library;

type SetUrl = unsafe extern "C" fn(usize, *const c_char, *const c_char) -> i32;
type SetHeader = unsafe extern "C" fn(usize, *const c_char, *const c_char) -> i32;
type Close = unsafe extern "C" fn(usize) -> i32;
type Take = unsafe extern "C" fn(*mut u8, usize) -> usize;

/// The server-list-probe fixture: a DLL that imports the three libHttpClient calls, whose imports resolve to a stub
/// that records what reaches it.
pub struct ServerListProbe {
    library: Library,
}

impl ServerListProbe {
    /// Builds the probe and the stub beside it and maps the probe into this process.
    pub fn load() -> Self {
        let target = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("server-list-probe");
        let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
        let status = Command::new(cargo)
            .args(["build", "-p", "server-list-probe", "-p", "http-stub", "--target-dir"])
            .arg(&target)
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .status()
            .unwrap();
        assert!(status.success(), "building the server-list-probe fixture failed");
        let library = Library::open(&target.join("debug").join("server_list_probe.dll")).unwrap();
        Self { library }
    }

    pub fn base(&self) -> usize {
        self.library.base()
    }

    pub fn set_url(&self, call: usize, url: &str) -> i32 {
        let url = CString::new(url).unwrap();
        // SAFETY: the export has this signature; both strings are NUL-terminated.
        let function = unsafe { self.library.symbol::<SetUrl>("probe_set_url") }.unwrap();
        // SAFETY: as above.
        unsafe { function(call, c"GET".as_ptr(), url.as_ptr()) }
    }

    pub fn set_header(&self, call: usize, name: &str, value: &str) -> i32 {
        let (name, value) = (CString::new(name).unwrap(), CString::new(value).unwrap());
        // SAFETY: the export has this signature; both strings are NUL-terminated.
        let function = unsafe { self.library.symbol::<SetHeader>("probe_set_header") }.unwrap();
        // SAFETY: as above.
        unsafe { function(call, name.as_ptr(), value.as_ptr()) }
    }

    pub fn close(&self, call: usize) -> i32 {
        // SAFETY: the export has this signature.
        let function = unsafe { self.library.symbol::<Close>("probe_close") }.unwrap();
        // SAFETY: as above.
        unsafe { function(call) }
    }

    /// The calls that reached the stub since the last take, one line each, oldest first.
    pub fn take(&self) -> Vec<String> {
        let mut buffer = vec![0u8; 65536];
        // SAFETY: the export has this signature and `buffer` holds the stated bytes.
        let function = unsafe { self.library.symbol::<Take>("probe_take") }.unwrap();
        // SAFETY: as above.
        let length = unsafe { function(buffer.as_mut_ptr(), buffer.len()) };
        let text = String::from_utf8_lossy(&buffer[..length]).into_owned();
        if text.is_empty() { Vec::new() } else { text.split('\n').map(str::to_string).collect() }
    }
}
