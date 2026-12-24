/// The `ScreenView.render` call that runs on a thread: the addresses of the view and of its render context, and
/// whether `ScreenRenderUnderCursor` was raised in it.
#[derive(Clone, Copy)]
pub(crate) struct RunningView {
    pub(crate) view: usize,
    pub(crate) context: usize,
    pub(crate) raised: bool,
}
