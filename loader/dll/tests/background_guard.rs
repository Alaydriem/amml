use std::path::Path;

use amml::{BackgroundGuard, HostProcess};
use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetActiveWindow, GetCapture, GetFocus, SetCapture, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    ClipCursor, GWL_EXSTYLE, GetClipCursor, GetWindowLongPtrW, HWND_TOPMOST, IsIconic, IsWindowVisible, LWA_ALPHA,
    SET_WINDOW_POS_FLAGS, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SW_SHOW, SW_SHOWNORMAL, SWP_SHOWWINDOW,
    SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos, ShowWindow, WS_EX_LAYERED, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT,
};

use crate::support::TestWindow;

/// A window of the test process with the guard on its imports. It is transparent, passes clicks through and has no
/// taskbar button, so a test never shows on the screen of the person who runs it.
struct GuardedWindow {
    window: TestWindow,
}

impl GuardedWindow {
    fn new() -> Self {
        let window = TestWindow::new(8, 8);
        let style = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW;
        // SAFETY: the window is live and belongs to this thread.
        unsafe {
            SetWindowLongPtrW(window.hwnd, GWL_EXSTYLE, style.0 as isize);
            SetLayeredWindowAttributes(window.hwnd, COLORREF(0), 0, LWA_ALPHA).unwrap();
        }
        // SAFETY: the test executable stays mapped for the life of the process.
        unsafe { BackgroundGuard::install(HostProcess::module_base() as usize) }.unwrap();
        Self { window }
    }

    fn visible(&self) -> bool {
        // SAFETY: reads the state of a live window.
        unsafe { IsWindowVisible(self.window.hwnd) }.as_bool()
    }

    fn active() -> bool {
        // SAFETY: reads the state of this thread.
        !unsafe { GetActiveWindow() }.is_invalid()
    }
}

#[test]
fn every_show_command_shows_the_window_and_activates_nothing() {
    let guarded = GuardedWindow::new();

    for command in [SW_SHOWNORMAL, SW_SHOW, SW_RESTORE, SW_MAXIMIZE] {
        // SAFETY: the window is live and belongs to this thread.
        let _ = unsafe { ShowWindow(guarded.window.hwnd, command) };

        assert!(guarded.visible(), "{command:?}");
        assert!(!GuardedWindow::active(), "{command:?}");
    }
}

#[test]
fn a_minimised_window_comes_back_without_activation() {
    let guarded = GuardedWindow::new();
    let hwnd = guarded.window.hwnd;

    // SAFETY: the window is live and belongs to this thread.
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
        let _ = ShowWindow(hwnd, SW_MINIMIZE);
        assert!(IsIconic(hwnd).as_bool());
        let _ = ShowWindow(hwnd, SW_RESTORE);
        assert!(!IsIconic(hwnd).as_bool());
    }

    assert!(!GuardedWindow::active());
}

#[test]
fn a_position_change_neither_activates_nor_raises_the_window() {
    let guarded = GuardedWindow::new();
    let hwnd = guarded.window.hwnd;

    // SAFETY: the window is live and belongs to this thread.
    let style = unsafe {
        SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 9, 9, SET_WINDOW_POS_FLAGS(0) | SWP_SHOWWINDOW).unwrap();
        GetWindowLongPtrW(hwnd, GWL_EXSTYLE)
    };

    assert!(guarded.visible());
    assert!(!GuardedWindow::active());
    assert_eq!(style as u32 & WS_EX_TOPMOST.0, 0);
}

#[test]
fn focus_and_capture_are_not_taken_in_the_background() {
    let guarded = GuardedWindow::new();

    // SAFETY: the window is live and belongs to this thread.
    unsafe {
        let _ = SetFocus(Some(guarded.window.hwnd));
        SetCapture(guarded.window.hwnd);

        assert!(GetFocus().is_invalid());
        assert!(GetCapture().is_invalid());
    }
    assert!(!GuardedWindow::active());
}

#[test]
fn the_cursor_clip_of_the_person_stays_in_the_background() {
    let _guarded = GuardedWindow::new();
    let (mut before, mut after) = (RECT::default(), RECT::default());

    // The clip asked for is the one that is set, so a failure of the guard changes nothing for the person.
    // SAFETY: the rectangles are live locals.
    unsafe {
        GetClipCursor(&mut before).unwrap();
        ClipCursor(Some(&raw const before)).unwrap();
        GetClipCursor(&mut after).unwrap();
    }

    assert_eq!(before, after);
    assert!(BackgroundGuard::held_back() > 0);
}

#[test]
fn a_test_instance_is_guarded_whoever_starts_it() {
    let root = Path::new(r"C:\Local\amml");
    let on = |variable, data_dir: Option<&str>| BackgroundGuard::wanted(variable, data_dir.map(Path::new), Some(root));

    assert!(on(None, Some(r"C:\Local\amml\test-data\1.26.71.01-test")));
    assert!(on(None, Some("c:/local/AMML/Test-Data/one/")));
    assert!(on(Some("1"), None));
    assert!(on(Some("1"), Some(r"C:\Local\amml\data")));
}

#[test]
fn a_play_instance_is_not_guarded() {
    let root = Path::new(r"C:\Local\amml");
    let on = |variable, data_dir: Option<&str>| BackgroundGuard::wanted(variable, data_dir.map(Path::new), Some(root));

    assert!(!on(None, None));
    assert!(!on(None, Some(r"C:\Local\amml\data")));
    assert!(!on(None, Some(r"C:\Local\amml\instances\mine\.")));
    assert!(!on(None, Some(r"C:\Local\amml\test-data-old\mine")));
    assert!(!on(Some("0"), Some(r"C:\Local\amml\test-data\1.26.71.01-test")));
}
