use std::cell::Cell;
use std::ffi::c_void;
use std::sync::atomic::AtomicPtr;

use crate::adapters::running_view::RunningView;
use crate::{Boundary, ScreenAdapter, ScreenDetours, SessionHook, UiFlags};

/// `void MinecraftUIRenderContext::beginSharedMeshBatch(ComponentRenderBatch&)`: rcx the render context, rdx the
/// batch; no result.
type BeginFn = unsafe extern "C" fn(usize, usize);

static BEGIN: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

thread_local! {
    // The view the game draws on this thread now.
    static RUNNING: Cell<Option<RunningView>> = const { Cell::new(None) };
}

/// The loader's detour on the start of a mesh batch of the UI. The game draws the item on the cursor in a batch of its
/// own. Before the first batch of a view that holds it, the detour has the screen adapter raise
/// `ScreenRenderUnderCursor`: no batch is open there, so what the listeners draw goes out before the item. Inside a
/// batch a draw would join the mesh of the game and damage it.
///
/// With no listener the detour does one relaxed load (`UiFlags`) and calls the original.
pub struct UnderCursorDetours;

impl UnderCursorDetours {
    pub const BEGIN: &'static str = "MinecraftUIRenderContext.beginSharedMeshBatch";

    pub fn begin_hook() -> SessionHook {
        SessionHook {
            entry: Self::BEGIN,
            vtable: Some("MinecraftUIRenderContext.vtable"),
            detour: Self::begin as BeginFn as *const c_void,
            original: &BEGIN,
        }
    }

    /// Sets whether a listener of `ScreenRenderUnderCursor` exists.
    pub(crate) fn set_wanted(wanted: bool) {
        UiFlags::put(UiFlags::UNDER_CURSOR, wanted);
    }

    /// Whether a listener of `ScreenRenderUnderCursor` exists.
    pub fn wanted() -> bool {
        UiFlags::load() & UiFlags::UNDER_CURSOR != 0
    }

    /// Runs `draw`, the game's draw of the view at `view` into the render context at `context`. Gives whether
    /// `ScreenRenderUnderCursor` was raised in it; when not, the caller raises it now.
    pub fn during(view: usize, context: usize, draw: impl FnOnce()) -> bool {
        let before = RUNNING.replace(Some(RunningView { view, context, raised: false }));
        draw();
        RUNNING.replace(before).is_some_and(|running| running.raised)
    }

    /// Before the game starts the batch at `batch` on the render context at `context`: raises
    /// `ScreenRenderUnderCursor` when the batch holds the item on the cursor and the running view had no such event yet.
    ///
    /// # Safety
    /// While a view is drawn on this thread and a listener exists, `batch` is the address of a live
    /// `ComponentRenderBatch`.
    #[allow(unsafe_code)]
    pub unsafe fn before_batch(context: usize, batch: usize) {
        if !Self::wanted() {
            return;
        }
        let Some(running) = RUNNING.get().filter(|running| running.context == context && !running.raised) else {
            return;
        };
        ScreenAdapter::with((), |adapter| {
            // SAFETY: the caller guarantees a live batch.
            if !unsafe { adapter.holds_held_item(batch) } {
                return;
            }
            // Noted first: a batch the listeners' own draws start raises nothing.
            RUNNING.set(Some(RunningView { raised: true, ..running }));
            adapter.under_cursor(running.view, running.context);
        });
    }

    unsafe extern "C" fn begin(context: usize, batch: usize) {
        if Self::wanted() {
            // SAFETY: the game passes the live batch it draws now.
            Boundary::run((), || unsafe { Self::before_batch(context, batch) });
        }
        // SAFETY: the hook on the batch start is installed, so its slot holds a `BeginFn`.
        let original = unsafe { ScreenDetours::original::<BeginFn>(&BEGIN) };
        // SAFETY: the game's own arguments, passed on unchanged.
        unsafe { original(context, batch) };
    }
}
