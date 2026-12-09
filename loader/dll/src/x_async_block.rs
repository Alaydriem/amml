use std::ffi::c_void;

/// The completion routine of an `XAsyncBlock`.
pub type XAsyncCompletionFn = unsafe extern "C" fn(*mut XAsyncBlock);

/// The game's `XAsyncBlock` (XAsync.h): the caller-owned block of one asynchronous call, whose `callback` runs when the
/// call completes.
#[repr(C)]
pub struct XAsyncBlock {
    pub queue: *mut c_void,                   // 0x00 XTaskQueueHandle
    pub context: *mut c_void,                 // 0x08
    pub callback: Option<XAsyncCompletionFn>, // 0x10
    pub internal: [usize; 4],                 // 0x18
}

const _: () = assert!(size_of::<XAsyncBlock>() == 0x38);
