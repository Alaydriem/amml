<<<<<<< HEAD
use std::collections::HashSet;
=======
use std::collections::{HashMap, HashSet};
>>>>>>> 5ec16ba (chore: 26.70-fixes)
use std::ffi::{CStr, CString, c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError, RwLock};

<<<<<<< HEAD
use amml_runtime::ServerListRoute;
use windows_sys::Win32::Foundation::{E_FAIL, S_OK};
use windows_sys::core::HRESULT;

use crate::{HookError, ImportHook, ImportSlot};
=======
use amml_runtime::{JoinSchemeBook, PingTarget, ServerListRoute};
use windows_sys::Win32::Foundation::{E_FAIL, S_OK};
use windows_sys::core::HRESULT;

use crate::{HookError, HttpTrace, ImportHook, ImportSlot};
>>>>>>> 5ec16ba (chore: 26.70-fixes)

type SetUrlFn = unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> HRESULT;
type SetHeaderFn = unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char, bool) -> HRESULT;
type CloseFn = unsafe extern "C" fn(*mut c_void) -> HRESULT;
<<<<<<< HEAD

// The functions the replacements fall back to, in the order of `ServerListRedirect::FUNCTIONS`. Each is stored before
// its import entries are rewritten and read after, so a replacement never sees a zero.
static ORIGINALS: [AtomicUsize; 3] = [const { AtomicUsize::new(0) }; 3];
=======
type SetWriterFn = unsafe extern "C" fn(*mut c_void, usize, *mut c_void) -> HRESULT;
type SetReaderFn = unsafe extern "C" fn(*mut c_void, usize, usize, *mut c_void) -> HRESULT;
type StatusFn = unsafe extern "C" fn(*mut c_void, *mut u32) -> HRESULT;
type NetworkErrorFn = unsafe extern "C" fn(*mut c_void, *mut HRESULT, *mut u32) -> HRESULT;
type WebSocketConnectFn = unsafe extern "C" fn(*const c_char, *const c_char, *mut c_void, *mut c_void) -> HRESULT;

// The functions the replacements fall back to, in the order of `ServerListRedirect::FUNCTIONS`. Each is stored before
// its import entries are rewritten and read after, so a replacement never sees a zero.
static ORIGINALS: [AtomicUsize; 8] = [const { AtomicUsize::new(0) }; 8];
>>>>>>> 5ec16ba (chore: 26.70-fixes)
// Whether a redirect is installed in this process.
static INSTALLED: AtomicBool = AtomicBool::new(false);
// The base the Servers tab calls go to; `None` passes every call unchanged.
static BASE: RwLock<Option<String>> = RwLock::new(None);
// The call handles whose URL was sent to the base and that have not been closed or given another URL.
static MARKED: Mutex<Option<HashSet<usize>>> = Mutex::new(None);
<<<<<<< HEAD
=======
// The status pings in flight, by call handle.
static PINGS: Mutex<Option<HashMap<usize, PingTarget>>> = Mutex::new(None);
// What the answered status pings showed about each server address.
static SCHEMES: Mutex<Option<JoinSchemeBook>> = Mutex::new(None);
>>>>>>> 5ec16ba (chore: 26.70-fixes)
// The paths already logged.
static LOGGED: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// Sends the Servers tab's calls to a chosen base URL, by rewriting the game module's imports of three libHttpClient
/// functions, and keeps the account tokens off those calls.
///
/// `HCHttpCallRequestSetUrl` gets the rewritten URL when `ServerListRoute` accepts it; the handle is then marked, and
/// `HCHttpCallRequestSetHeader` on a marked handle never passes the `authorization` and `session-id` headers on. The
/// mark ends at the next `SetUrl` on the handle and at `HCHttpCallCloseHandle`, because the library reuses handles.
/// The state is process-global, so a process holds one redirect.
pub struct ServerListRedirect {
    slots: Vec<ImportSlot>,
}

impl ServerListRedirect {
    /// The functions whose imports are rewritten, with the replacement of each. The first two are required.
<<<<<<< HEAD
    pub const FUNCTIONS: &'static [&'static str] =
        &["HCHttpCallRequestSetUrl", "HCHttpCallRequestSetHeader", "HCHttpCallCloseHandle"];
=======
    pub const FUNCTIONS: &'static [&'static str] = &[
        "HCHttpCallRequestSetUrl",
        "HCHttpCallRequestSetHeader",
        "HCHttpCallCloseHandle",
        "HCHttpCallResponseSetResponseBodyWriteFunction",
        "HCHttpCallRequestSetRequestBodyReadFunction",
        "HCHttpCallResponseGetStatusCode",
        "HCHttpCallResponseGetNetworkErrorCode",
        "HCWebSocketConnectAsync",
    ];
>>>>>>> 5ec16ba (chore: 26.70-fixes)

    const SET_URL: usize = 0;
    const SET_HEADER: usize = 1;
    const CLOSE: usize = 2;
<<<<<<< HEAD
=======
    const SET_WRITER: usize = 3;
    const SET_READER: usize = 4;
    const STATUS: usize = 5;
    const NETWORK_ERROR: usize = 6;
    const WS_CONNECT: usize = 7;
>>>>>>> 5ec16ba (chore: 26.70-fixes)
    const MAX_LOGGED: usize = 32;

    /// Rewrites the imports of the module at `module_base`.
    ///
    /// A module that does not import `HCHttpCallRequestSetUrl` and `HCHttpCallRequestSetHeader` is refused: a redirect
    /// without the header replacement would send the tokens to the base. A second install in the process is refused.
    ///
    /// # Safety
    /// `module_base` is the base of a PE image mapped in this process that stays mapped for the life of the process.
    pub unsafe fn install(module_base: usize) -> Result<Self, HookError> {
        if INSTALLED.swap(true, Ordering::AcqRel) {
            return Err(HookError::InvalidArgument("a server list redirect is already installed"));
        }
        // SAFETY: forwarded from the caller.
        let result = unsafe { Self::apply_all(module_base) };
        if result.is_err() {
            INSTALLED.store(false, Ordering::Release);
        }
        result
    }

    /// # Safety
    /// As `install`.
    unsafe fn apply_all(module_base: usize) -> Result<Self, HookError> {
        let mut redirect = Self { slots: Vec::new() };
        for (index, function) in Self::FUNCTIONS.iter().enumerate() {
            // SAFETY: forwarded from the caller.
            let found = match unsafe { ImportHook::find(module_base, function) } {
                Ok(found) => found,
                Err(error) => {
                    redirect.restore();
                    return Err(error);
                }
            };
            let Some(first) = found.first() else {
<<<<<<< HEAD
                if index == Self::CLOSE {
=======
                if index >= Self::CLOSE {
>>>>>>> 5ec16ba (chore: 26.70-fixes)
                    continue;
                }
                redirect.restore();
                return Err(HookError::ImportTable("the module does not import a Servers tab call"));
            };
            // Every entry of one function resolves to one implementation, so the first entry's original serves the
            // replacement; each slot restores its own value.
            ORIGINALS[index].store(first.original(), Ordering::SeqCst);
            // SAFETY: the slots were just found in the module the caller vouches for, and the replacement has the
            // signature of the function it replaces.
            if let Err(error) = unsafe { ImportHook::apply(&found, Self::replacement(index)) } {
                redirect.restore();
                return Err(error);
            }
            redirect.slots.extend(found);
        }
        Ok(redirect)
    }

    /// The import entries that were rewritten.
    pub fn slots(&self) -> &[ImportSlot] {
        &self.slots
    }

    /// Sets the base the Servers tab calls go to, or `None` to pass every call unchanged. Calls already marked stay
    /// marked, so their tokens stay out.
    pub fn set_base(base: Option<String>) {
        *BASE.write().unwrap_or_else(PoisonError::into_inner) = base;
    }

    /// Puts the original imports back. The replacements stay valid for calls already in flight.
    pub fn restore(&self) {
        for slot in &self.slots {
            // A failed restore leaves the replacement in place, which still answers correctly.
            let _ = slot.restore();
        }
    }

    fn replacement(index: usize) -> usize {
        match index {
            Self::SET_URL => Self::set_url as *const () as usize,
            Self::SET_HEADER => Self::set_header as *const () as usize,
<<<<<<< HEAD
            _ => Self::close as *const () as usize,
=======
            Self::CLOSE => Self::close as *const () as usize,
            Self::SET_WRITER => Self::set_writer as *const () as usize,
            Self::SET_READER => Self::set_reader as *const () as usize,
            Self::STATUS => Self::status as *const () as usize,
            Self::NETWORK_ERROR => Self::network_error as *const () as usize,
            _ => Self::ws_connect as *const () as usize,
>>>>>>> 5ec16ba (chore: 26.70-fixes)
        }
    }

    fn original<F: Copy>(index: usize) -> Option<F> {
        let address = ORIGINALS[index].load(Ordering::SeqCst);
        if address == 0 || size_of::<F>() != size_of::<usize>() {
            return None;
        }
        // SAFETY: `F` is a function pointer type of pointer size, and the address is the import entry's value before
        // it was rewritten: the libHttpClient function `index` stands for.
        Some(unsafe { std::mem::transmute_copy::<usize, F>(&address) })
    }

    fn marked() -> MutexGuard<'static, Option<HashSet<usize>>> {
        MARKED.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn is_marked(call: usize) -> bool {
        Self::marked().as_ref().is_some_and(|set| set.contains(&call))
    }

    fn unmark(call: usize) {
        if let Some(set) = Self::marked().as_mut() {
            set.remove(&call);
        }
    }

    fn mark(call: usize) {
        Self::marked().get_or_insert_with(HashSet::new).insert(call);
    }

    // The path of `url` without its query, for the log.
    fn path_of(url: &str) -> &str {
        let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
        let path = rest.find('/').map_or("", |at| &rest[at..]);
        path.split(['?', '#']).next().unwrap_or("")
    }

    fn log_once(url: &str) {
        let path = Self::path_of(url);
        let mut logged = LOGGED.lock().unwrap_or_else(PoisonError::into_inner);
        let seen = logged.get_or_insert_with(HashSet::new);
        if seen.len() >= Self::MAX_LOGGED || !seen.insert(path.to_string()) {
            return;
        }
        drop(logged);
        curia::info!("servers tab call redirected", { path: path });
    }

    // The URL `call` goes to: the handle's mark ends, and when the URL is a Servers tab URL and a base is set, the
    // handle is marked and the rewritten URL is returned.
<<<<<<< HEAD
=======
    // Notes a success status of a status ping.
    fn note_answer(call: usize, status: u32) {
        if !(200..300).contains(&status) {
            return;
        }
        let Some(target) = Self::pings().as_ref().and_then(|map| map.get(&call).cloned()) else { return };
        Self::schemes().get_or_insert_with(JoinSchemeBook::new).record_answer(&target);
    }

    fn pings() -> MutexGuard<'static, Option<HashMap<usize, PingTarget>>> {
        PINGS.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn schemes() -> MutexGuard<'static, Option<JoinSchemeBook>> {
        SCHEMES.lock().unwrap_or_else(PoisonError::into_inner)
    }

    // Keeps `call` as a status ping when `url` is one, so its answer can be noted.
    fn note_ping(call: usize, url: &str) {
        let mut pings = Self::pings();
        let map = pings.get_or_insert_with(HashMap::new);
        match JoinSchemeBook::ping_of(url) {
            Some(target) => map.insert(call, target),
            None => map.remove(&call),
        };
    }

    // The http URL of a featured join to a server that answered its status ping only over http, while a source is
    // set. The call keeps its headers: it goes to the server the person chose, as a join from the saved list does.
    fn join_scheme(url: &str) -> Option<CString> {
        BASE.read().unwrap_or_else(PoisonError::into_inner).as_ref()?;
        let target = Self::schemes().as_ref()?.join_url(url)?;
        curia::info!("featured join sent over http", { path: Self::path_of(url) });
        CString::new(target).ok()
    }

>>>>>>> 5ec16ba (chore: 26.70-fixes)
    fn route(call: usize, url: *const c_char) -> Option<CString> {
        Self::unmark(call);
        if url.is_null() {
            return None;
        }
        // SAFETY: `HCHttpCallRequestSetUrl` takes a NUL-terminated URL that lives for the call.
        let text = unsafe { CStr::from_ptr(url) }.to_str().ok()?;
<<<<<<< HEAD
=======
        Self::note_ping(call, text);
        if let Some(target) = Self::join_scheme(text) {
            return Some(target);
        }
>>>>>>> 5ec16ba (chore: 26.70-fixes)
        let target = {
            let base = BASE.read().unwrap_or_else(PoisonError::into_inner);
            ServerListRoute::rewrite(text, base.as_deref()?)?
        };
        let target = CString::new(target).ok()?;
        Self::mark(call);
        Self::log_once(text);
        Some(target)
    }

    extern "C" fn set_url(call: *mut c_void, method: *const c_char, url: *const c_char) -> HRESULT {
        let routed = catch_unwind(AssertUnwindSafe(|| Self::route(call as usize, url)));
        // The rewritten URL lives until the original returns; the library copies it.
        let target = routed.ok().flatten();
        let pointer = target.as_ref().map_or(url, |target| target.as_ptr());
<<<<<<< HEAD
=======
        HttpTrace::on_url(call as usize, method, url, pointer);
>>>>>>> 5ec16ba (chore: 26.70-fixes)
        match Self::original::<SetUrlFn>(Self::SET_URL) {
            // SAFETY: the original takes the arguments the caller passed to this replacement, with the URL either
            // the caller's or a NUL-terminated copy that lives past the call.
            Some(original) => unsafe { original(call, method, pointer) },
            None => E_FAIL,
        }
    }

    fn drops(call: usize, name: *const c_char) -> bool {
        if name.is_null() || !Self::is_marked(call) {
            return false;
        }
        // SAFETY: `HCHttpCallRequestSetHeader` takes a NUL-terminated name that lives for the call.
        let name = unsafe { CStr::from_ptr(name) }.to_string_lossy();
        ServerListRoute::drops_header(&name)
    }

    extern "C" fn set_header(call: *mut c_void, name: *const c_char, value: *const c_char, tracing: bool) -> HRESULT {
        // When the check itself fails, a marked call loses every header and an unmarked one keeps them.
        let dropped = catch_unwind(AssertUnwindSafe(|| Self::drops(call as usize, name)))
            .unwrap_or_else(|_| catch_unwind(|| Self::is_marked(call as usize)).unwrap_or(true));
        if dropped {
            return S_OK;
        }
        match Self::original::<SetHeaderFn>(Self::SET_HEADER) {
            // SAFETY: the original takes the arguments the caller passed to this replacement.
            Some(original) => unsafe { original(call, name, value, tracing) },
            None => E_FAIL,
        }
    }

    extern "C" fn close(call: *mut c_void) -> HRESULT {
        // A failed unmark leaves the mark, which the next `SetUrl` on the handle clears.
        let _ = catch_unwind(|| Self::unmark(call as usize));
<<<<<<< HEAD
=======
        let _ = catch_unwind(|| Self::pings().as_mut().map(|map| map.remove(&(call as usize))));
        HttpTrace::on_close(call as usize);
>>>>>>> 5ec16ba (chore: 26.70-fixes)
        match Self::original::<CloseFn>(Self::CLOSE) {
            // SAFETY: the original takes the argument the caller passed to this replacement.
            Some(original) => unsafe { original(call) },
            None => E_FAIL,
        }
    }
<<<<<<< HEAD
=======
    extern "C" fn set_writer(call: *mut c_void, writer: usize, context: *mut c_void) -> HRESULT {
        HttpTrace::on_set_writer(call as usize, writer);
        let ours = if writer == 0 { 0 } else { HttpTrace::write as *const () as usize };
        match Self::original::<SetWriterFn>(Self::SET_WRITER) {
            // SAFETY: the original takes the caller's arguments, with the writer swapped for one of the same signature
            // that calls the caller's writer.
            Some(original) => unsafe { original(call, ours, context) },
            None => E_FAIL,
        }
    }

    extern "C" fn set_reader(call: *mut c_void, reader: usize, size: usize, context: *mut c_void) -> HRESULT {
        HttpTrace::on_set_reader(call as usize, reader, size);
        let ours = if reader == 0 { 0 } else { HttpTrace::read as *const () as usize };
        match Self::original::<SetReaderFn>(Self::SET_READER) {
            // SAFETY: the original takes the caller's arguments, with the reader swapped for one of the same signature
            // that calls the caller's reader.
            Some(original) => unsafe { original(call, ours, size, context) },
            None => E_FAIL,
        }
    }

    extern "C" fn status(call: *mut c_void, code: *mut u32) -> HRESULT {
        let result = match Self::original::<StatusFn>(Self::STATUS) {
            // SAFETY: the original takes the arguments the caller passed to this replacement.
            Some(original) => unsafe { original(call, code) },
            None => E_FAIL,
        };
        if result == S_OK && !code.is_null() {
            // SAFETY: the original stored the status at `code`.
            let status = unsafe { *code };
            let _ = catch_unwind(|| Self::note_answer(call as usize, status));
            HttpTrace::on_status(call as usize, status);
        }
        result
    }

    extern "C" fn network_error(call: *mut c_void, error: *mut HRESULT, platform: *mut u32) -> HRESULT {
        let result = match Self::original::<NetworkErrorFn>(Self::NETWORK_ERROR) {
            // SAFETY: the original takes the arguments the caller passed to this replacement.
            Some(original) => unsafe { original(call, error, platform) },
            None => E_FAIL,
        };
        if result == S_OK && !error.is_null() && !platform.is_null() {
            // SAFETY: the original stored both codes.
            HttpTrace::on_network_error(call as usize, unsafe { *error }, unsafe { *platform });
        }
        result
    }

    extern "C" fn ws_connect(
        uri: *const c_char,
        protocol: *const c_char,
        socket: *mut c_void,
        block: *mut c_void,
    ) -> HRESULT {
        HttpTrace::on_websocket(uri, protocol);
        match Self::original::<WebSocketConnectFn>(Self::WS_CONNECT) {
            // SAFETY: the original takes the arguments the caller passed to this replacement.
            Some(original) => unsafe { original(uri, protocol, socket, block) },
            None => E_FAIL,
        }
    }
>>>>>>> 5ec16ba (chore: 26.70-fixes)
}
