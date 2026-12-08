//! A stand-in for libHttpClient that records the three calls the Servers tab redirect watches, for the
//! server list redirect tests. The calls it records are what the game would hand to the real library.
#![allow(non_snake_case)]

use std::ffi::{CStr, c_char, c_void};
use std::sync::Mutex;

static LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());

struct Stub;

impl Stub {
    fn text(value: *const c_char) -> String {
        if value.is_null() {
            return "<null>".to_string();
        }
        // SAFETY: the callers pass NUL-terminated strings that live for the call.
        unsafe { CStr::from_ptr(value) }.to_string_lossy().into_owned()
    }

    fn push(line: String) {
        LOG.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(line);
    }
}

/// # Safety
/// `method` and `url` are NUL-terminated or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn HCHttpCallRequestSetUrl(call: *mut c_void, method: *const c_char, url: *const c_char) -> i32 {
    Stub::push(format!("url|{}|{}|{}", call as usize, Stub::text(method), Stub::text(url)));
    0
}

/// # Safety
/// `name` and `value` are NUL-terminated or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn HCHttpCallRequestSetHeader(
    call: *mut c_void,
    name: *const c_char,
    value: *const c_char,
    _allow_tracing: bool,
) -> i32 {
    Stub::push(format!("header|{}|{}|{}", call as usize, Stub::text(name), Stub::text(value)));
    0
}

/// # Safety
/// Any handle value.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn HCHttpCallCloseHandle(call: *mut c_void) -> i32 {
    Stub::push(format!("close|{}", call as usize));
    0
}

/// Copies the recorded lines, joined by newlines, into `out` (at most `cap` bytes) and clears the record.
/// Returns the number of bytes written.
///
/// # Safety
/// `out` is valid for `cap` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn stub_take(out: *mut u8, cap: usize) -> usize {
    let mut log = LOG.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let joined = log.join("\n");
    log.clear();
    let length = joined.len().min(cap);
    // SAFETY: `out` is valid for `cap` bytes and `length <= cap`.
    unsafe { std::ptr::copy_nonoverlapping(joined.as_ptr(), out, length) };
    length
}
