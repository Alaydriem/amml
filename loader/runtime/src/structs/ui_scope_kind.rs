/// What a running UI scope lends the table calls: the view whose dispatch runs now. `ScreenRenderUnderCursor` comes in
/// the middle of the game's draw, so that scope refuses the calls that move items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiScopeKind {
    ScreenRender { view: u64 },
    ScreenRenderUnderCursor { view: u64 },
}
