use crate::structs::UiScopeKind;

/// The UI scopes that run, innermost last. A table call checks the innermost one. The value holds no thread
/// state: the loader keeps one stack for each thread.
#[derive(Debug, Default)]
pub struct UiScopeStack {
    scopes: Vec<UiScopeKind>,
}

impl UiScopeStack {
    pub const fn new() -> Self {
        Self { scopes: Vec::new() }
    }

    /// Opens a scope of `kind`.
    pub fn push(&mut self, kind: UiScopeKind) {
        self.scopes.push(kind);
    }

    /// Closes the innermost scope.
    pub fn pop(&mut self) {
        self.scopes.pop();
    }

    /// The innermost scope.
    pub fn current(&self) -> Option<UiScopeKind> {
        self.scopes.last().copied()
    }

    /// Whether the innermost scope is a dispatch of a draw event of `view`.
    pub fn runs_view(&self, view: u64) -> bool {
        match self.current() {
            Some(
                UiScopeKind::ScreenRender { view: running } | UiScopeKind::ScreenRenderUnderCursor { view: running },
            ) => running == view,
            None => false,
        }
    }

    /// Whether a running scope refuses the calls that move items: a `ScreenRenderUnderCursor` dispatch, also when
    /// another scope runs inside it.
    pub fn refuses_moves(&self) -> bool {
        self.scopes.iter().any(|scope| matches!(scope, UiScopeKind::ScreenRenderUnderCursor { .. }))
    }
}
