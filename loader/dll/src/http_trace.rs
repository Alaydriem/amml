use std::collections::HashMap;
use std::ffi::{CStr, c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use windows_sys::Win32::Foundation::E_FAIL;
use windows_sys::core::HRESULT;

pub(crate) type BodyWriteFn = unsafe extern "C" fn(*mut c_void, *const u8, usize, *mut c_void) -> HRESULT;
pub(crate) type BodyReadFn =
    unsafe extern "C" fn(*mut c_void, usize, usize, *mut c_void, *mut u8, *mut usize) -> HRESULT;

// One traced call: its URL, the game's body callbacks, and the bodies seen so far.
struct TracedCall {
    method: String,
    url: String,
    bodies: bool,
    write: usize,
    read: usize,
    request: Vec<u8>,
    response: Vec<u8>,
    logged: bool,
}

impl TracedCall {
    fn blank() -> Self {
        Self {
            method: String::new(),
            url: String::new(),
            bodies: false,
            write: 0,
            read: 0,
            request: Vec::new(),
            response: Vec::new(),
            logged: false,
        }
    }
}

static CALLS: Mutex<Option<HashMap<usize, TracedCall>>> = Mutex::new(None);
static SEQUENCE: AtomicUsize = AtomicUsize::new(0);

/// Diagnostic trace of the game's libHttpClient calls: every URL, and for the Servers tab hosts the request and
/// response bodies, status and network error. Header values are never read.
pub(crate) struct HttpTrace;

impl HttpTrace {
    const MAX_BODY: usize = 16 * 1024;
    const BODY_HOSTS: &'static [&'static str] = &["gatherings", "mktpl", "discovery", "127.0.0.1", "localhost"];

    fn calls() -> MutexGuard<'static, Option<HashMap<usize, TracedCall>>> {
        CALLS.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn host_of(url: &str) -> &str {
        let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
        rest.split(['/', '?', '#']).next().unwrap_or("")
    }

    fn bodies_for(url: &str) -> bool {
        let host = Self::host_of(url).to_ascii_lowercase();
        Self::BODY_HOSTS.iter().any(|wanted| host.contains(wanted))
    }

    // The URL for the log: whole for a body host, without its query otherwise.
    fn shown(url: &str) -> String {
        if Self::bodies_for(url) { url.to_string() } else { url.split(['?', '#']).next().unwrap_or("").to_string() }
    }

    fn text(pointer: *const c_char) -> String {
        if pointer.is_null() {
            return String::new();
        }
        // SAFETY: libHttpClient takes NUL-terminated strings that live for the call.
        unsafe { CStr::from_ptr(pointer) }.to_string_lossy().into_owned()
    }

    fn body_text(bytes: &[u8]) -> String {
        let cut = &bytes[..bytes.len().min(Self::MAX_BODY)];
        let mut text = String::from_utf8_lossy(cut).into_owned();
        if bytes.len() > Self::MAX_BODY {
            text.push_str("...[cut]");
        }
        text
    }

    /// Records the URL a call goes to; `sent` is the URL after any redirect.
    pub(crate) fn on_url(call: usize, method: *const c_char, url: *const c_char, sent: *const c_char) {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            let method = Self::text(method);
            let url = Self::text(url);
            let sent = Self::text(sent);
            let bodies = Self::bodies_for(&url) || Self::bodies_for(&sent);
            let seq = SEQUENCE.fetch_add(1, Ordering::Relaxed);
            curia::info!("http trace url", {
                seq: seq,
                call: call,
                method: method.clone(),
                url: Self::shown(&url),
                sent: if sent == url { String::new() } else { Self::shown(&sent) },
            });
            let mut guard = Self::calls();
            let traced = guard.get_or_insert_with(HashMap::new).entry(call).or_insert_with(TracedCall::blank);
            traced.method = method;
            traced.url = sent;
            traced.bodies = bodies;
            traced.request.clear();
            traced.response.clear();
            traced.logged = false;
        }));
    }

    /// Keeps the game's response writer for `call`; the caller installs `write` in its place.
    pub(crate) fn on_set_writer(call: usize, writer: usize) {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            Self::calls().get_or_insert_with(HashMap::new).entry(call).or_insert_with(TracedCall::blank).write = writer;
        }));
    }

    /// Keeps the game's request reader for `call`; the caller installs `read` in its place.
    pub(crate) fn on_set_reader(call: usize, reader: usize, size: usize) {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            let mut guard = Self::calls();
            let traced = guard.get_or_insert_with(HashMap::new).entry(call).or_insert_with(TracedCall::blank);
            traced.read = reader;
            if traced.bodies {
                curia::info!("http trace request body size", { call: call, size: size });
            }
        }));
    }

    fn writer_of(call: usize) -> usize {
        Self::calls().as_ref().and_then(|map| map.get(&call)).map_or(0, |traced| traced.write)
    }

    fn reader_of(call: usize) -> usize {
        Self::calls().as_ref().and_then(|map| map.get(&call)).map_or(0, |traced| traced.read)
    }

    pub(crate) extern "C" fn write(
        call: *mut c_void,
        source: *const u8,
        available: usize,
        context: *mut c_void,
    ) -> HRESULT {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            if source.is_null() || available == 0 {
                return;
            }
            if let Some(traced) = Self::calls().as_mut().and_then(|map| map.get_mut(&(call as usize)))
                && traced.bodies
                && traced.response.len() < Self::MAX_BODY + 1
            {
                // SAFETY: libHttpClient passes `available` readable bytes at `source` for the call.
                let bytes = unsafe { std::slice::from_raw_parts(source, available) };
                traced.response.extend_from_slice(bytes);
            }
        }));
        let original = catch_unwind(|| Self::writer_of(call as usize)).unwrap_or(0);
        if original == 0 {
            return E_FAIL;
        }
        // SAFETY: the address is the game's writer for this call, which has the `BodyWriteFn` signature.
        let original = unsafe { std::mem::transmute::<usize, BodyWriteFn>(original) };
        // SAFETY: the game's writer gets the arguments libHttpClient passed, with the game's own context.
        unsafe { original(call, source, available, context) }
    }

    pub(crate) extern "C" fn read(
        call: *mut c_void,
        offset: usize,
        available: usize,
        context: *mut c_void,
        destination: *mut u8,
        written: *mut usize,
    ) -> HRESULT {
        let original = catch_unwind(|| Self::reader_of(call as usize)).unwrap_or(0);
        if original == 0 {
            return E_FAIL;
        }
        // SAFETY: the address is the game's reader for this call, which has the `BodyReadFn` signature.
        let original = unsafe { std::mem::transmute::<usize, BodyReadFn>(original) };
        // SAFETY: the game's reader gets the arguments libHttpClient passed, with the game's own context.
        let result = unsafe { original(call, offset, available, context, destination, written) };
        let _ = catch_unwind(AssertUnwindSafe(|| {
            if destination.is_null() || written.is_null() {
                return;
            }
            // SAFETY: the reader just stored the number of bytes it wrote at `written`.
            let count = unsafe { *written }.min(available);
            if let Some(traced) = Self::calls().as_mut().and_then(|map| map.get_mut(&(call as usize)))
                && traced.bodies
                && traced.request.len() < Self::MAX_BODY + 1
            {
                // SAFETY: the reader wrote `count` bytes at `destination`.
                let bytes = unsafe { std::slice::from_raw_parts(destination, count) };
                traced.request.extend_from_slice(bytes);
            }
        }));
        result
    }

    /// Logs the call's status and bodies once.
    pub(crate) fn on_status(call: usize, status: u32) {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            let mut guard = Self::calls();
            let Some(traced) = guard.as_mut().and_then(|map| map.get_mut(&call)) else { return };
            if traced.logged {
                return;
            }
            traced.logged = true;
            let url = Self::shown(&traced.url);
            if traced.bodies {
                curia::info!("http trace response", {
                    call: call,
                    method: traced.method.clone(),
                    url: url,
                    status: status,
                    request: Self::body_text(&traced.request),
                    response: Self::body_text(&traced.response),
                });
            } else {
                curia::info!("http trace status", { call: call, url: url, status: status });
            }
        }));
    }

    pub(crate) fn on_network_error(call: usize, error: HRESULT, platform: u32) {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            if error == 0 && platform == 0 {
                return;
            }
            let url =
                Self::calls().as_ref().and_then(|map| map.get(&call)).map(|t| Self::shown(&t.url)).unwrap_or_default();
            curia::info!("http trace network error", { call: call, url: url, error: error, platform: platform });
        }));
    }

    pub(crate) fn on_close(call: usize) {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            let removed = Self::calls().as_mut().and_then(|map| map.remove(&call));
            if let Some(traced) = removed
                && !traced.logged
                && traced.bodies
            {
                curia::info!("http trace closed without status", {
                    call: call,
                    url: Self::shown(&traced.url),
                    request: Self::body_text(&traced.request),
                    response: Self::body_text(&traced.response),
                });
            }
        }));
    }

    pub(crate) fn on_websocket(uri: *const c_char, protocol: *const c_char) {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            let uri = Self::text(uri);
            curia::info!("http trace websocket", {
                uri: uri.split(['?', '#']).next().unwrap_or("").to_string(),
                protocol: Self::text(protocol),
            });
        }));
    }
}
