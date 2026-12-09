//! A stand-in for libHttpClient that records the three calls the Servers tab redirect watches, for the
//! server list redirect tests. The calls it records are what the game would hand to the real library.
#![allow(non_snake_case)]

use std::ffi::{CStr, c_char, c_void};
use std::sync::Mutex;

static LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());
// The answer every performed call gets, and the body writer and its context set on the last call.
static BODY: Mutex<Vec<u8>> = Mutex::new(Vec::new());
static WRITER: Mutex<(usize, usize)> = Mutex::new((0, 0));

type Writer = unsafe extern "C" fn(*mut c_void, *const u8, usize, *mut c_void) -> i32;
type Completion = unsafe extern "C" fn(*mut AsyncBlock);

/// The layout of `XAsyncBlock`.
#[repr(C)]
pub struct AsyncBlock {
    pub queue: *mut c_void,
    pub context: *mut c_void,
    pub callback: Option<Completion>,
    pub internal: [usize; 4],
}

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

/// # Safety
/// `writer` is null or a body writer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn HCHttpCallResponseSetResponseBodyWriteFunction(
    call: *mut c_void,
    writer: usize,
    context: *mut c_void,
) -> i32 {
    *WRITER.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = (writer, context as usize);
    Stub::push(format!("writer|{}", call as usize));
    0
}

/// # Safety
/// `code` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn HCHttpCallResponseGetStatusCode(_call: *mut c_void, code: *mut u32) -> i32 {
    // SAFETY: the caller passes a writable code.
    unsafe { code.write(200) };
    0
}

/// Writes the set answer through the call's writer in two pieces, then runs the block's completion routine, as the
/// library does when a call ends.
///
/// # Safety
/// `block` is null or a live block.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn HCHttpCallPerformAsync(call: *mut c_void, block: *mut AsyncBlock) -> i32 {
    Stub::push(format!("perform|{}", call as usize));
    let body = BODY.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    let (writer, context) = *WRITER.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if writer != 0 {
        // SAFETY: the address is the writer set on the call.
        let writer = unsafe { std::mem::transmute::<usize, Writer>(writer) };
        let (first, second) = body.split_at(body.len() / 2);
        for piece in [first, second] {
            // SAFETY: the writer takes the piece and the context set with it.
            unsafe { writer(call, piece.as_ptr(), piece.len(), context as *mut c_void) };
        }
    }
    // SAFETY: the caller passes a live block or null.
    if let Some(callback) = unsafe { block.as_ref() }.and_then(|block| block.callback) {
        // SAFETY: the routine takes its own block.
        unsafe { callback(block) };
    }
    0
}

/// Sets the answer every later performed call gets.
///
/// # Safety
/// `body` is valid for `length` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn stub_set_body(body: *const u8, length: usize) {
    // SAFETY: the caller passes `length` readable bytes.
    let bytes = unsafe { std::slice::from_raw_parts(body, length) }.to_vec();
    *BODY.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = bytes;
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
