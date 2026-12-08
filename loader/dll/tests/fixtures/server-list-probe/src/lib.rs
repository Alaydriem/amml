//! A DLL that imports the three libHttpClient calls of the Servers tab by name, as the game does, for the
//! server list redirect tests. The imports resolve to the `http-stub` DLL built beside it.
#![allow(non_snake_case)]

use std::ffi::{c_char, c_void};

#[link(name = "http_stub", kind = "raw-dylib")]
unsafe extern "C" {
    fn HCHttpCallRequestSetUrl(call: *mut c_void, method: *const c_char, url: *const c_char) -> i32;
    fn HCHttpCallRequestSetHeader(call: *mut c_void, name: *const c_char, value: *const c_char, tracing: bool) -> i32;
    fn HCHttpCallCloseHandle(call: *mut c_void) -> i32;
    fn stub_take(out: *mut u8, cap: usize) -> usize;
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
