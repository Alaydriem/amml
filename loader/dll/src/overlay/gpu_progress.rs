use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, ThreadId};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::ID3D12Fence;

use super::GpuWait;

struct State {
    // The fence of the latest frame ring; none before the first one.
    fence: Option<ID3D12Fence>,
    // The thread that has the open frame.
    open: Option<ThreadId>,
    submitted: u64,
    // The frames submitted or dropped so far.
    closed: u64,
}

/// What the GPU has been given and has finished, readable from any thread. The frame ring writes it; a thread that
/// must release objects waits on it.
pub struct GpuProgress {
    state: Mutex<State>,
    frame_end: Condvar,
}

// SAFETY: the only COM object held is an `ID3D12Fence`, which D3D12 lets any thread use; it is reached through the
// lock.
unsafe impl Send for GpuProgress {}
// SAFETY: as above.
unsafe impl Sync for GpuProgress {}

impl Default for GpuProgress {
    fn default() -> Self {
        Self::new()
    }
}

impl GpuProgress {
    // The pause between two looks at the fence in `wait_idle`.
    const POLL: Duration = Duration::from_millis(1);

    pub fn new() -> Self {
        Self {
            state: Mutex::new(State { fence: None, open: None, submitted: 0, closed: 0 }),
            frame_end: Condvar::new(),
        }
    }

    /// The last frame number the GPU has finished; `u64::MAX` when the device is removed.
    pub fn completed(&self) -> u64 {
        let state = self.lock();
        // SAFETY: the fence is live.
        state.fence.as_ref().map_or(0, |fence| unsafe { fence.GetCompletedValue() })
    }

    /// The number of the last frame given to the queue; 0 before the first.
    pub fn last_submitted(&self) -> u64 {
        self.lock().submitted
    }

    /// The thread `thread` has a frame open.
    pub fn frame_opened(&self, thread: ThreadId) {
        self.lock().open = Some(thread);
    }

    /// The open frame is over: `submitted` is its number, or `None` when it was dropped.
    pub fn frame_closed(&self, submitted: Option<u64>) {
        let mut state = self.lock();
        state.open = None;
        state.closed += 1;
        if let Some(number) = submitted {
            state.submitted = number;
        }
        drop(state);
        self.frame_end.notify_all();
    }

    pub fn open_on_this_thread(&self) -> bool {
        self.lock().open == Some(thread::current().id())
    }

    /// Waits until a frame that is open on another thread is over, then until the GPU has finished every submitted
    /// frame, at most `limit` in all. A frame open on this thread is not waited for. A removed device has finished.
    pub fn wait_idle(&self, limit: Duration) -> GpuWait {
        let start = Instant::now();
        let state = self.lock();
        let other = state.open.is_some_and(|open| open != thread::current().id());
        let closed = state.closed;
        let (state, _) = self
            .frame_end
            .wait_timeout_while(state, limit, |state| other && state.closed == closed)
            .unwrap_or_else(PoisonError::into_inner);
        if other && state.closed == closed {
            return GpuWait::TimedOut;
        }
        let target = state.submitted;
        drop(state);
        while self.completed() < target {
            if start.elapsed() >= limit {
                return GpuWait::TimedOut;
            }
            thread::sleep(Self::POLL);
        }
        GpuWait::Done
    }

    pub(crate) fn is_open(&self) -> bool {
        self.lock().open.is_some()
    }

    // The fence starts at `last_submitted`, so the frame numbers go on.
    pub(crate) fn attach(&self, fence: ID3D12Fence) {
        self.lock().fence = Some(fence);
    }

    // The state is plain values; a lock poisoned by a panic is still usable.
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
