//! A DLL that imports the three libHttpClient calls of the Servers tab by name, as the game does, for the
//! server list redirect tests. The imports resolve to the `http-stub` DLL built beside it.
#![allow(non_snake_case)]

use std::ffi::{c_char, c_void};
use std::sync::Mutex;

type Completion = unsafe extern "C" fn(*mut AsyncBlock);

/// The layout of `XAsyncBlock`.
#[repr(C)]
pub struct AsyncBlock {
    pub queue: *mut c_void,
    pub context: *mut c_void,
    pub callback: Option<Completion>,
    pub internal: [usize; 4],
}

// What the probe's writer received, and its length when the completion routine ran.
static RECEIVED: Mutex<Vec<u8>> = Mutex::new(Vec::new());
static AT_COMPLETION: Mutex<Option<usize>> = Mutex::new(None);

#[link(name = "http_stub", kind = "raw-dylib")]
unsafe extern "C" {
    fn HCHttpCallRequestSetUrl(call: *mut c_void, method: *const c_char, url: *const c_char) -> i32;
    fn HCHttpCallRequestSetHeader(call: *mut c_void, name: *const c_char, value: *const c_char, tracing: bool) -> i32;
    fn HCHttpCallCloseHandle(call: *mut c_void) -> i32;
    fn stub_take(out: *mut u8, cap: usize) -> usize;
    fn stub_set_body(body: *const u8, length: usize);
    fn HCHttpCallResponseSetResponseBodyWriteFunction(call: *mut c_void, writer: usize, context: *mut c_void) -> i32;
    fn HCHttpCallResponseGetStatusCode(call: *mut c_void, code: *mut u32) -> i32;
    fn HCHttpCallPerformAsync(call: *mut c_void, block: *mut AsyncBlock) -> i32;
}

unsafe extern "C" fn probe_writer(_call: *mut c_void, source: *const u8, length: usize, _context: *mut c_void) -> i32 {
    // SAFETY: the library passes `length` readable bytes.
    let bytes = unsafe { std::slice::from_raw_parts(source, length) };
    RECEIVED.lock().unwrap_or_else(std::sync::PoisonError::into_inner).extend_from_slice(bytes);
    0
}

unsafe extern "C" fn probe_done(_block: *mut AsyncBlock) {
    let length = RECEIVED.lock().unwrap_or_else(std::sync::PoisonError::into_inner).len();
    *AT_COMPLETION.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(length);
}

/// Sets the answer of later calls.
///
/// # Safety
/// `body` is valid for `length` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn probe_set_body(body: *const u8, length: usize) {
    // SAFETY: forwarded from the caller.
    unsafe { stub_set_body(body, length) }
}

/// Makes a call as the game does: URL, body writer, perform with a completion routine, then the status. Copies what the
/// writer received into `out` (at most `cap` bytes) and gives its length; `at_completion` gets the length the writer had
/// received when the completion routine ran, or `usize::MAX` when it did not run.
///
/// # Safety
/// `url` is NUL-terminated, `out` is valid for `cap` bytes and `at_completion` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn probe_fetch(
    call: usize,
    url: *const c_char,
    with_routine: bool,
    out: *mut u8,
    cap: usize,
    at_completion: *mut usize,
) -> usize {
    RECEIVED.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clear();
    *AT_COMPLETION.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    let handle = call as *mut c_void;
    let mut block = AsyncBlock {
        queue: std::ptr::null_mut(),
        context: std::ptr::null_mut(),
        callback: if with_routine { Some(probe_done) } else { None },
        internal: [0; 4],
    };
    let mut code = 0u32;
    // SAFETY: the stubs take these arguments; the block lives until the calls return.
    unsafe {
        HCHttpCallRequestSetUrl(handle, c"POST".as_ptr(), url);
        HCHttpCallResponseSetResponseBodyWriteFunction(
            handle,
            probe_writer as *const () as usize,
            std::ptr::null_mut(),
        );
        HCHttpCallPerformAsync(handle, &raw mut block);
        HCHttpCallResponseGetStatusCode(handle, &raw mut code);
    }
    let received = RECEIVED.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    let completion = AT_COMPLETION.lock().unwrap_or_else(std::sync::PoisonError::into_inner).unwrap_or(usize::MAX);
    let length = received.len().min(cap);
    // SAFETY: the caller passes `cap` writable bytes at `out` and a writable `at_completion`.
    unsafe {
        std::ptr::copy_nonoverlapping(received.as_ptr(), out, length);
        at_completion.write(completion);
    }
    length
}

/// # Safety
/// `method` and `url` are NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn probe_set_url(call: usize, method: *const c_char, url: *const c_char) -> i32 {
    // SAFETY: forwarded from the caller.
    unsafe { HCHttpCallRequestSetUrl(call as *mut c_void, method, url) }
}

/// # Safety
/// `name` and `value` are NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn probe_set_header(call: usize, name: *const c_char, value: *const c_char) -> i32 {
    // SAFETY: forwarded from the caller.
    unsafe { HCHttpCallRequestSetHeader(call as *mut c_void, name, value, false) }
}

/// # Safety
/// Any handle value.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn probe_close(call: usize) -> i32 {
    // SAFETY: the stub takes any handle value.
    unsafe { HCHttpCallCloseHandle(call as *mut c_void) }
}

/// # Safety
/// `out` is valid for `cap` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn probe_take(out: *mut u8, cap: usize) -> usize {
    // SAFETY: forwarded from the caller.
    unsafe { stub_take(out, cap) }
}
