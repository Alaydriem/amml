use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use amml_abi::AmmlStatus;

use crate::{KeyFeed, LoaderState, RealKeyPath, WindowProcDepth};

/// `void KeyboardEventProcessor::onKeyDown(int key)` / `onKeyUp(int key)` of 1.26.70.3: rcx is never read, edx
/// the key (up to `FFh`); passed as the whole register.
type KeyStateFn = unsafe extern "C" fn(*mut c_void, u64);

static FEED: OnceLock<Arc<FilterKeyFeed>> = OnceLock::new();

/// The key feed of the builds whose window key-message handler asks the game's key interceptor and then writes
/// the key table inline (shape `key_filter`): one detour on the interceptor, and the key down and key up
/// functions, which no real key reaches, called to inject.
///
/// The interceptor runs in the window key-message handler, so the key feed thread is the window thread:
/// injection is ready once the loader's window procedure ran on the game thread (`window_on_game_thread`), or
/// after a real key down on the game thread, whichever comes first; it is `NOT_READY` before both, and
/// `NOT_AVAILABLE` for good when a real key down runs off the game thread. Until the hook is installed (`bind`),
/// the detour passes every key to the game untouched.
pub struct FilterKeyFeed {
    path: RealKeyPath,
    key_down: u64,
    key_up: u64,
    bound: AtomicBool,
    first_down_logged: AtomicBool,
}

impl FilterKeyFeed {
    const SHAPE: &'static str = "key_filter";
    // The key table of the key functions has 256 entries.
    const LAST_KEY: u16 = 0xFF;

    /// Creates the feed once per process with the addresses of the key down and key up functions, and gives it;
    /// `None` when it already exists.
    pub fn create(state: &'static LoaderState, key_down: u64, key_up: u64) -> Option<Arc<FilterKeyFeed>> {
        let feed = Arc::new(Self {
            path: RealKeyPath::new(state),
            key_down,
            key_up,
            bound: AtomicBool::new(false),
            first_down_logged: AtomicBool::new(false),
        });
        FEED.set(feed.clone()).ok().map(|()| feed)
    }

    /// Runs `body` on the feed; `fallback` before `create`.
    pub(crate) fn with<R>(fallback: R, body: impl FnOnce(&FilterKeyFeed) -> R) -> R {
        match FEED.get() {
            Some(feed) => body(feed),
            None => fallback,
        }
    }

    /// Marks the hook installed: from now on real keys run through the key path.
    pub fn bind(&self) {
        self.bound.store(true, Ordering::Release);
    }

    /// One real key the game's interceptor did not take. Gives whether the game gets it.
    pub(crate) fn real(&self, key: u16, down: bool) -> bool {
        if !self.bound.load(Ordering::Acquire) {
            return true;
        }
        if down && !self.first_down_logged.swap(true, Ordering::AcqRel) {
            curia::info!("first real key down", {
                in_window_proc: WindowProcDepth::inside(),
                game_thread: self.path.on_game_thread()
            });
        }
        self.path.feed(key, down)
    }

    /// The loader's window procedure ran on the game thread: the key feed is the game thread.
    pub(crate) fn window_on_game_thread(&self) {
        if self.bound.load(Ordering::Acquire) {
            self.path.decide_from_window();
        }
    }
}

impl KeyFeed for FilterKeyFeed {
    fn shape(&self) -> &'static str {
        Self::SHAPE
    }

    fn ready(&self) -> Result<(), AmmlStatus> {
        self.path.thread_allows()?;
        if !self.path.decided() {
            return Err(AmmlStatus::NOT_READY);
        }
        Ok(())
    }

    fn send(&self, key: u16, down: bool) {
        if key > Self::LAST_KEY {
            curia::debug!("an injected key was dropped: the key functions take keys up to FFh", { key: key });
            return;
        }
        let address = if down { self.key_down } else { self.key_up };
        // SAFETY: `address` is the resolved `KeyboardEventProcessor.onKeyDown` or `.onKeyUp` of this process, a
        // `KeyStateFn`; the derive refuses rather than guesses either address.
        let function = unsafe { std::mem::transmute::<usize, KeyStateFn>(address as usize) };
        // SAFETY: the function does not read rcx, and a key up to FFh indexes its own 256-entry table.
        unsafe { function(std::ptr::null_mut(), u64::from(key)) };
    }

    // The game's reset that follows writes the table itself and raises nothing.
    fn release_real(&self) {
        if self.bound.load(Ordering::Acquire) {
            self.path.release_held();
        }
    }
}
