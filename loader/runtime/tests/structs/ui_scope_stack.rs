use amml_runtime::{UiScopeKind, UiScopeStack};

#[test]
fn the_innermost_scope_answers() {
    let mut stack = UiScopeStack::new();
    stack.push(UiScopeKind::ScreenRender { view: 1 });
    stack.push(UiScopeKind::ScreenRender { view: 2 });
    assert_eq!(stack.current(), Some(UiScopeKind::ScreenRender { view: 2 }));

    stack.pop();
    assert_eq!(stack.current(), Some(UiScopeKind::ScreenRender { view: 1 }));
    stack.pop();
    assert_eq!(stack.current(), None);
}

#[test]
fn a_scope_under_the_cursor_runs_its_view_and_refuses_moves() {
    let mut stack = UiScopeStack::new();
    stack.push(UiScopeKind::ScreenRender { view: 7 });
    assert!(!stack.refuses_moves());

    stack.push(UiScopeKind::ScreenRenderUnderCursor { view: 7 });
    assert!(stack.runs_view(7));
    assert!(!stack.runs_view(8));
    assert!(stack.refuses_moves());
    // A scope opened inside it does not open the moves again.
    stack.push(UiScopeKind::ScreenRender { view: 8 });
    assert!(stack.refuses_moves());

    stack.pop();
    stack.pop();
    assert!(!stack.refuses_moves());
}

#[test]
fn only_the_innermost_screen_render_view_is_open() {
    let mut stack = UiScopeStack::new();
    assert!(!stack.runs_view(7));

    stack.push(UiScopeKind::ScreenRender { view: 7 });
    assert!(stack.runs_view(7));
    assert!(!stack.runs_view(8));

    stack.push(UiScopeKind::ScreenRender { view: 8 });
    assert!(!stack.runs_view(7));
}
