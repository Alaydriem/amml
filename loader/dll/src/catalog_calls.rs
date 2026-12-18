use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};

use amml_runtime::{CapOutcome, CatalogItems, RefreshCap, ServerListRoute};
use windows_sys::Win32::Foundation::{E_FAIL, S_OK};
use windows_sys::core::HRESULT;

use crate::{CatalogCall, XAsyncBlock, XAsyncCompletionFn};

/// The game's response body writer.
pub type BodyWriteFn = unsafe extern "C" fn(*mut c_void, *const u8, usize, *mut c_void) -> HRESULT;

// The catalog items a mod adds; `None` leaves every catalog answer as it is.
static ITEMS: RwLock<Option<Arc<CatalogItems>>> = RwLock::new(None);
// Every call whose body writer was set, by call handle.
static CALLS: Mutex<Option<HashMap<usize, CatalogCall>>> = Mutex::new(None);
// The catalog calls in flight whose completion routine was swapped: block address to (call handle, game's routine).
static BLOCKS: Mutex<Option<HashMap<usize, (usize, usize)>>> = Mutex::new(None);
// The layout log lines already written, each once per kind and path.
static LOGGED: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// Adds a mod's catalog items to the game's own discovery catalog answer, and while items are held shortens how long
/// the game keeps the Servers tab layout answers it gets from Microsoft (`RefreshCap`). The answer of such a call is held
/// back from the game's writer while it arrives; when the call completes, the edited answer goes to the writer in one
/// piece, before the game's completion routine runs. An answer that cannot be edited, or one past `MAX_HELD`, passes
/// unchanged.
pub struct CatalogCalls;

impl CatalogCalls {
    // A held answer above this passes unchanged.
    const MAX_HELD: usize = 8 * 1024 * 1024;

    pub fn set_items(items: Option<CatalogItems>) {
        *ITEMS.write().unwrap_or_else(PoisonError::into_inner) = items.map(Arc::new);
    }

    pub fn holds_items() -> bool {
        ITEMS.read().unwrap_or_else(PoisonError::into_inner).is_some()
    }

    fn items() -> Option<Arc<CatalogItems>> {
        ITEMS.read().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn calls() -> MutexGuard<'static, Option<HashMap<usize, CatalogCall>>> {
        CALLS.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn blocks() -> MutexGuard<'static, Option<HashMap<usize, (usize, usize)>>> {
        BLOCKS.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `call` gets the URL `url`, which `rewritten` says was sent to a mod's base. While items are held, a catalog call
    /// (never rewritten then) and a layout call that was not rewritten are held.
    pub fn on_url(call: usize, url: &str, rewritten: bool) {
        let items = Self::holds_items();
        let catalog = items && ServerListRoute::is_catalog_call(url);
        let layout = items && !rewritten && ServerListRoute::is_layout_call(url);
        let mut calls = Self::calls();
        let entry = calls.get_or_insert_with(HashMap::new).entry(call).or_default();
        entry.catalog = catalog;
        entry.layout = layout;
        entry.path = if layout { Self::path_of(url).to_string() } else { String::new() };
        entry.body.clear();
        entry.flushed = false;
    }

    // The path of `url` without its scheme, host, query or fragment.
    fn path_of(url: &str) -> &str {
        let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
        let path = rest.find('/').map_or("", |at| &rest[at..]);
        path.split(['?', '#']).next().unwrap_or("")
    }

    /// The game sets `writer` with `context` on `call`; gives the writer to pass on: `write`, or 0 for none.
    pub fn on_set_writer(call: usize, writer: usize, context: *mut c_void) -> usize {
        let mut calls = Self::calls();
        let entry = calls.get_or_insert_with(HashMap::new).entry(call).or_default();
        entry.writer = writer;
        entry.context = context.expose_provenance();
        if writer == 0 { 0 } else { Self::write as *const () as usize }
    }

    /// The writer libHttpClient calls for every call whose writer was set: a catalog call's bytes are held, any other
    /// call's go to the game's writer.
    extern "C" fn write(call: *mut c_void, source: *const u8, available: usize, context: *mut c_void) -> HRESULT {
        // DIAG: temporary, remove after the 26.71 join investigation.
        let _ = catch_unwind(|| {
            if let Some(label) = crate::ServerListRedirect::diag_label(call as usize) {
                curia::info!("diag body bytes", { call: call as usize, url: label.as_str(), bytes: available });
            }
        });
        let held = catch_unwind(AssertUnwindSafe(|| Self::hold(call as usize, source, available))).unwrap_or(false);
        if held {
            return S_OK;
        }
        let writer =
            catch_unwind(|| Self::calls().as_ref().and_then(|map| map.get(&(call as usize))).map(|e| e.writer));
        match writer.ok().flatten() {
            // SAFETY: the address is the game's writer for this call, which has the `BodyWriteFn` signature; it gets
            // the arguments libHttpClient passed, with the game's own context.
            Some(writer) if writer != 0 => unsafe {
                std::mem::transmute::<usize, BodyWriteFn>(writer)(call, source, available, context)
            },
            _ => E_FAIL,
        }
    }

    // Keeps the bytes of a catalog call; false for any other call, and for one whose held answer would pass `MAX_HELD`
    // (its held bytes then go to the game first, and the call stops being held).
    fn hold(call: usize, source: *const u8, available: usize) -> bool {
        if source.is_null() || available == 0 {
            return false;
        }
        let mut calls = Self::calls();
        let Some(entry) = calls.as_mut().and_then(|map| map.get_mut(&call)) else { return false };
        if !entry.held() || entry.flushed {
            return false;
        }
        if entry.body.len() + available > Self::MAX_HELD {
            entry.catalog = false;
            entry.layout = false;
            drop(calls);
            Self::flush(call, false);
            return false;
        }
        // SAFETY: libHttpClient passes `available` readable bytes at `source` for the call.
        entry.body.extend_from_slice(unsafe { std::slice::from_raw_parts(source, available) });
        true
    }

    /// Before `HCHttpCallPerformAsync(call, block)`: the completion routine of a catalog call is swapped for
    /// `completed`, which hands the merged answer to the game first.
    ///
    /// # Safety
    /// A non-null `block` is the caller's live `XAsyncBlock` for this call.
    pub unsafe fn before_perform(call: usize, block: *mut XAsyncBlock) {
        let held = Self::calls().as_ref().and_then(|map| map.get(&call)).is_some_and(|e| e.held() && e.writer != 0);
        if !held || block.is_null() {
            return;
        }
        // SAFETY: the caller promises `block` is live; the call has not started, so nothing else reads it now.
        let Some(routine) = (unsafe { (*block).callback }) else { return };
        Self::blocks().get_or_insert_with(HashMap::new).insert(block as usize, (call, routine as usize));
        // SAFETY: as above; `completed` has the routine's signature.
        unsafe { (*block).callback = Some(Self::completed) };
    }

    /// `HCHttpCallPerformAsync` refused the call: its completion routine goes back.
    ///
    /// # Safety
    /// As `before_perform`.
    pub unsafe fn perform_failed(block: *mut XAsyncBlock) {
        if block.is_null() {
            return;
        }
        let Some((_, routine)) = Self::blocks().as_mut().and_then(|map| map.remove(&(block as usize))) else { return };
        // SAFETY: the caller promises `block` is live; the address is the routine stored by `before_perform`.
        unsafe { (*block).callback = Some(std::mem::transmute::<usize, XAsyncCompletionFn>(routine)) };
    }

    unsafe extern "C" fn completed(block: *mut XAsyncBlock) {
        let found =
            catch_unwind(|| Self::blocks().as_mut().and_then(|map| map.remove(&(block as usize)))).ok().flatten();
        let Some((call, routine)) = found else { return };
        // SAFETY: the address is the game's completion routine that `before_perform` stored for this block.
        let routine = unsafe { std::mem::transmute::<usize, XAsyncCompletionFn>(routine) };
        // SAFETY: the block is the game's, live until its routine returns; the routine goes back before it runs.
        unsafe { (*block).callback = Some(routine) };
        let _ = catch_unwind(|| Self::flush(call, true));
        // SAFETY: the game's routine gets its own block, as XAsync would have called it.
        unsafe { routine(block) };
    }

    /// The game reads the status of `call`: a catalog call whose answer is still held (no completion routine was
    /// swapped) hands it over now.
    pub fn on_status(call: usize) {
        let held = Self::calls().as_ref().and_then(|map| map.get(&call)).is_some_and(|e| e.held() && !e.flushed);
        let pending = Self::blocks().as_ref().is_some_and(|map| map.values().any(|(held_call, _)| *held_call == call));
        if held && !pending {
            Self::flush(call, true);
        }
    }

    pub fn on_close(call: usize) {
        if let Some(map) = Self::calls().as_mut() {
            map.remove(&call);
        }
    }

    // Gives the held answer of `call` to the game's writer once. When `merge` holds, a catalog answer gets the items and a
    // layout answer gets its time to live capped; otherwise, or when the edit does not apply, the answer goes as it came.
    fn flush(call: usize, merge: bool) {
        let (writer, context, body, layout, path) = {
            let mut calls = Self::calls();
            let Some(entry) = calls.as_mut().and_then(|map| map.get_mut(&call)) else { return };
            if entry.flushed {
                return;
            }
            entry.flushed = true;
            (
                entry.writer,
                entry.context_ptr(),
                std::mem::take(&mut entry.body),
                entry.layout,
                std::mem::take(&mut entry.path),
            )
        };
        if writer == 0 || body.is_empty() {
            return;
        }
        let edited = match (merge, layout) {
            (false, _) => None,
            (true, true) => Self::capped(&body, &path),
            (true, false) => Self::merged(&body),
        };
        let bytes = edited.as_deref().unwrap_or(&body);
        // SAFETY: the address is the game's writer for this call, which has the `BodyWriteFn` signature; `bytes` is
        // readable for its length, and the context is the game's own.
        let _ = unsafe {
            std::mem::transmute::<usize, BodyWriteFn>(writer)(
                std::ptr::with_exposed_provenance_mut(call),
                bytes.as_ptr(),
                bytes.len(),
                context,
            )
        };
    }

    // The catalog answer `body` with the items added; `None` when no items are held or it is not a catalog answer.
    fn merged(body: &[u8]) -> Option<Vec<u8>> {
        let items = Self::items()?;
        let merged = items.merge_into(body);
        match &merged {
            Some(_) => curia::info!("servers catalog items added", { items: items.len() }),
            None => curia::warn!("servers catalog answer passed unchanged", { bytes: body.len() }),
        }
        merged
    }

    // The layout answer `body` of `path` with its time to live capped; `None` when there is nothing to cap.
    fn capped(body: &[u8], path: &str) -> Option<Vec<u8>> {
        match RefreshCap::apply(body) {
            CapOutcome::Capped(bytes) => {
                if Self::first_log("capped", path) {
                    curia::info!("servers tab refresh capped", { path: path, ttl: RefreshCap::MAX_TTL_SECONDS });
                }
                Some(bytes)
            }
            CapOutcome::NotJson => {
                if Self::first_log("unchanged", path) {
                    curia::warn!("servers tab answer passed unchanged", { path: path, bytes: body.len() });
                }
                None
            }
            CapOutcome::Unchanged => None,
        }
    }

    // Whether the line `kind` of `path` has not been logged yet; it counts as logged from now on.
    fn first_log(kind: &str, path: &str) -> bool {
        let key = format!("{kind} {path}");
        LOGGED.lock().unwrap_or_else(PoisonError::into_inner).get_or_insert_with(HashSet::new).insert(key)
    }
}
