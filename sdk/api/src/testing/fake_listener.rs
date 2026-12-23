use amml_abi::EventCallbackFn;

/// One listener the fake loader holds: the callback, the `user` pointer, as an address, and the version it listens at.
#[derive(Clone, Copy)]
pub(crate) struct FakeListener {
    pub(crate) callback: EventCallbackFn,
    pub(crate) user: usize,
    pub(crate) version: u32,
}
