use std::path::Path;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, HWND_BOTTOM, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SW_SHOW,
    SW_SHOWDEFAULT, SW_SHOWMINIMIZED, SW_SHOWMINNOACTIVE, SW_SHOWNA, SW_SHOWNOACTIVATE, SW_SHOWNORMAL, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
};
use windows::core::BOOL;

use crate::{ForegroundHandback, HookError, ImportHook};

type ShowWindowFn = unsafe extern "system" fn(HWND, i32) -> BOOL;
type SetWindowPosFn = unsafe extern "system" fn(HWND, HWND, i32, i32, i32, i32, u32) -> BOOL;
type WindowFn = unsafe extern "system" fn(HWND) -> HWND;
type ClipCursorFn = unsafe extern "system" fn(*const RECT) -> BOOL;

// The Windows functions behind the replacements. Each is stored before its import entries are rewritten.
static SHOW_WINDOW: AtomicUsize = AtomicUsize::new(0);
static SET_WINDOW_POS: AtomicUsize = AtomicUsize::new(0);
static SET_FOCUS: AtomicUsize = AtomicUsize::new(0);
static SET_CAPTURE: AtomicUsize = AtomicUsize::new(0);
static CLIP_CURSOR: AtomicUsize = AtomicUsize::new(0);
static HELD_BACK: AtomicU32 = AtomicU32::new(0);

/// Keeps a test game from taking the person's keyboard and mouse, by rewriting the game's imports of the window
/// functions that take them.
///
/// While another process has the foreground, the game's window is shown behind the other windows with no activation,
/// and its focus, mouse capture and cursor clip calls do nothing. The cursor clip is one for the whole desktop, so a
/// background game would otherwise clip the mouse, or release the clip of the game the person plays. Once the person
/// puts the game in front (a click, Alt+Tab), every call passes through.
pub struct BackgroundGuard;

impl BackgroundGuard {
    /// The folder of the test instances' data, beside the play data folder.
    pub const TEST_DATA_FOLDER: &'static str = "test-data";

    /// Whether the game runs in the background: `variable` (`AMML_TEST_BACKGROUND`) is `1`, or it is not `0` and
    /// `data_dir` is in `<amml_root>\test-data`, so a test instance is covered whoever starts it.
    pub fn wanted(variable: Option<&str>, data_dir: Option<&Path>, amml_root: Option<&Path>) -> bool {
        match variable {
            Some("1") => return true,
            Some("0") => return false,
            _ => {}
        }
        let (Some(data_dir), Some(root)) = (data_dir, amml_root) else {
            return false;
        };
        let text = |path: &Path| path.to_string_lossy().replace('/', "\\").to_lowercase();
        text(data_dir).starts_with(&format!("{}\\", text(&root.join(Self::TEST_DATA_FOLDER))))
    }

    /// Installs the guard on the game module when [`BackgroundGuard::wanted`] says so, and logs the result.
    pub fn start(module_base: usize, data_dir: Option<&Path>, amml_root: Option<&Path>) {
        let variable = std::env::var(ForegroundHandback::VARIABLE).ok();
        if !Self::wanted(variable.as_deref(), data_dir, amml_root) {
            return;
        }
        // SAFETY: the base is the running exe's own module, which stays mapped for the life of the process.
        match unsafe { Self::install(module_base) } {
            Ok(imports) => curia::info!("background guard on: the game leaves the focus and the mouse", {
                imports: imports
            }),
            Err(error) => curia::error!("background guard not installed, the game can take the focus", {
                error: error.to_string()
            }),
        }
    }

    /// Rewrites the window imports of the module at `module_base` and gives the number of changed entries. A module
    /// that does not import `ShowWindow` is refused.
    ///
    /// # Safety
    /// `module_base` is the base of a PE image mapped in this process that stays mapped for the life of the process.
    pub unsafe fn install(module_base: usize) -> Result<usize, HookError> {
        let replacements: [(&'static str, &AtomicUsize, usize); 5] = [
            ("ShowWindow", &SHOW_WINDOW, Self::show_window as *const () as usize),
            ("SetWindowPos", &SET_WINDOW_POS, Self::set_window_pos as *const () as usize),
            ("SetFocus", &SET_FOCUS, Self::set_focus as *const () as usize),
            ("SetCapture", &SET_CAPTURE, Self::set_capture as *const () as usize),
            ("ClipCursor", &CLIP_CURSOR, Self::clip_cursor as *const () as usize),
        ];
        let mut imports = 0;
        for (function, original, replacement) in replacements {
            // SAFETY: forwarded from the caller.
            let found = unsafe { ImportHook::find(module_base, function) }?;
            let Some(first) = found.first() else {
                if function == "ShowWindow" {
                    return Err(HookError::ImportTable("the module does not import ShowWindow"));
                }
                continue;
            };
            original.store(first.original(), Ordering::SeqCst);
            // SAFETY: the slots were just found in the module the caller vouches for, and the replacement has the
            // signature of the function it replaces.
            unsafe { ImportHook::apply(&found, replacement) }?;
            imports += found.len();
        }
        Ok(imports)
    }

    /// How many calls were changed or dropped because the game was in the background.
    pub fn held_back() -> u32 {
        HELD_BACK.load(Ordering::Relaxed)
    }

    // Whether another process has the foreground; counts the call when it does.
    fn holds_back() -> bool {
        let mut process = 0u32;
        // SAFETY: reads the foreground window and its owner; no foreground window leaves `process` at 0.
        let background = unsafe {
            GetWindowThreadProcessId(GetForegroundWindow(), Some(&raw mut process));
            process != GetCurrentProcessId()
        };
        if background {
            HELD_BACK.fetch_add(1, Ordering::Relaxed);
        }
        background
    }

    fn original<F: Copy>(slot: &AtomicUsize) -> Option<F> {
        let address = slot.load(Ordering::SeqCst);
        if address == 0 || size_of::<F>() != size_of::<usize>() {
            return None;
        }
        // SAFETY: `F` is a function pointer type of pointer size, and the address is the import entry's value before
        // it was rewritten: the Windows function `slot` stands for.
        Some(unsafe { std::mem::transmute_copy::<usize, F>(&address) })
    }

    // The show command with the same result and no activation. Windows has none for a maximised window, so that one is
    // shown at its normal size.
    fn quiet_show(command: i32) -> i32 {
        let quiet = [
            (SW_SHOWNORMAL, SW_SHOWNOACTIVATE),
            (SW_RESTORE, SW_SHOWNOACTIVATE),
            (SW_SHOWDEFAULT, SW_SHOWNOACTIVATE),
            (SW_MAXIMIZE, SW_SHOWNOACTIVATE),
            (SW_SHOW, SW_SHOWNA),
            (SW_MINIMIZE, SW_SHOWMINNOACTIVE),
            (SW_SHOWMINIMIZED, SW_SHOWMINNOACTIVE),
        ];
        quiet.iter().find(|(loud, _)| loud.0 == command).map_or(command, |(_, quiet)| quiet.0)
    }

    unsafe extern "system" fn show_window(hwnd: HWND, command: i32) -> BOOL {
        let Some(show) = Self::original::<ShowWindowFn>(&SHOW_WINDOW) else {
            return BOOL(0);
        };
        if !Self::holds_back() {
            // SAFETY: the arguments of the caller.
            return unsafe { show(hwnd, command) };
        }
        // SAFETY: the window of the caller, with a command that differs only in the activation.
        let was_visible = unsafe { show(hwnd, Self::quiet_show(command)) };
        if !was_visible.as_bool()
            && let Some(place) = Self::original::<SetWindowPosFn>(&SET_WINDOW_POS)
        {
            let flags = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE;
            // SAFETY: the window of the caller; the flags change only its place behind the other windows.
            let _ = unsafe { place(hwnd, HWND_BOTTOM, 0, 0, 0, 0, flags.0) };
        }
        was_visible
    }

    unsafe extern "system" fn set_window_pos(
        hwnd: HWND,
        after: HWND,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        flags: u32,
    ) -> BOOL {
        let Some(place) = Self::original::<SetWindowPosFn>(&SET_WINDOW_POS) else {
            return BOOL(0);
        };
        let flags = if Self::holds_back() { flags | (SWP_NOACTIVATE | SWP_NOZORDER).0 } else { flags };
        // SAFETY: the arguments of the caller, with at most the activation and the raise taken out.
        unsafe { place(hwnd, after, x, y, width, height, flags) }
    }

    unsafe extern "system" fn set_focus(hwnd: HWND) -> HWND {
        // SAFETY: forwarded from the caller.
        unsafe { Self::window_call(&SET_FOCUS, hwnd) }
    }

    unsafe extern "system" fn set_capture(hwnd: HWND) -> HWND {
        // SAFETY: forwarded from the caller.
        unsafe { Self::window_call(&SET_CAPTURE, hwnd) }
    }

    // Calls the original in the foreground. In the background it answers "no window had it before".
    unsafe fn window_call(slot: &AtomicUsize, hwnd: HWND) -> HWND {
        match Self::original::<WindowFn>(slot) {
            // SAFETY: the argument of the caller.
            Some(call) if !Self::holds_back() => unsafe { call(hwnd) },
            _ => HWND::default(),
        }
    }

    unsafe extern "system" fn clip_cursor(rect: *const RECT) -> BOOL {
        match Self::original::<ClipCursorFn>(&CLIP_CURSOR) {
            // SAFETY: the argument of the caller.
            Some(clip) if !Self::holds_back() => unsafe { clip(rect) },
            _ => BOOL(1),
        }
    }
}
