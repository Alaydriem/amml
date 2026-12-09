use std::collections::HashMap;
use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};

use amml_runtime::{CatalogItems, ServerListRoute};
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

/// Adds a mod's catalog items to the game's own discovery catalog answer. The answer of a catalog call is held back
/// from the game's writer while it arrives; when the call completes, the merged answer goes to the writer in one piece,
/// before the game's completion routine runs. An answer that is not a catalog, or one past `MAX_HELD`, passes unchanged.
pub struct CatalogCalls;

impl CatalogCalls {
    // A catalog answer above this passes unchanged.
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

    /// `call` gets the URL `url`, which is not rewritten: it is a catalog call while items are held.
    pub fn on_url(call: usize, url: &str) {
        let catalog = Self::holds_items() && ServerListRoute::is_catalog_call(url);
        let mut calls = Self::calls();
        let entry = calls.get_or_insert_with(HashMap::new).entry(call).or_default();
        entry.catalog = catalog;
        entry.body.clear();
        entry.flushed = false;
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
        if !entry.catalog || entry.flushed {
            return false;
        }
        if entry.body.len() + available > Self::MAX_HELD {
            entry.catalog = false;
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
        let catalog = Self::calls().as_ref().and_then(|map| map.get(&call)).is_some_and(|e| e.catalog && e.writer != 0);
        if !catalog || block.is_null() {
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
        let held = Self::calls().as_ref().and_then(|map| map.get(&call)).is_some_and(|e| e.catalog && !e.flushed);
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

    // Gives the held answer of `call` to the game's writer once: merged with the items when `merge` holds and the answer
    // is a catalog, else as it came.
    fn flush(call: usize, merge: bool) {
        let (writer, context, body) = {
            let mut calls = Self::calls();
            let Some(entry) = calls.as_mut().and_then(|map| map.get_mut(&call)) else { return };
            if entry.flushed {
                return;
            }
            entry.flushed = true;
            (entry.writer, entry.context_ptr(), std::mem::take(&mut entry.body))
        };
        if writer == 0 || body.is_empty() {
            return;
        }
        let items = Self::items().filter(|_| merge);
        let merged = items.as_ref().and_then(|items| items.merge_into(&body));
        match (&merged, &items) {
            (Some(_), Some(items)) => curia::info!("servers catalog items added", { items: items.len() }),
            (None, Some(_)) => curia::warn!("servers catalog answer passed unchanged", { bytes: body.len() }),
            _ => {}
        }
        let bytes = merged.as_deref().unwrap_or(&body);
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
}
